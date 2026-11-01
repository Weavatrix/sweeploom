//! Background/foreground transitions, live sampling and deep-link routing.

use std::collections::HashSet;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, ViewportCommand};
use sweeploom_core::{ProcessKey, SessionId};
use sweeploom_history::HistoryStore;
use sweeploom_network::enrich_network;
use sweeploom_process::{ProcessSampler, ProcessSnapshotSet};

use super::SweepLoomApp;
use crate::live;
use crate::nav::Dest;
use crate::tray;

impl SweepLoomApp {
    /// Open a screen, landing on the sub-view a deep link asks for.
    pub(crate) fn go(&mut self, dest: Dest) {
        self.nav = dest.nav();
        match dest {
            Dest::ProjectOutput => self.native_cleanup.show_project(),
            Dest::Projects => self.native_cleanup.show_projects(),
            Dest::DiskScans => self.history_view = crate::screens::HistoryView::DiskScans,
            Dest::Screen(_) => {}
        }
    }

    pub(crate) fn observation_gap(&self) -> bool {
        self.observation.has_gap()
    }

    pub(crate) fn persist_prefs(&self) {
        self.prefs
            .save(&self.locations.app_config.join("prefs.json"));
    }

    pub(crate) fn sync_tray(&mut self) {
        if self.prefs.tray_enabled && tray::is_supported() {
            if self.tray.is_none() {
                self.tray = tray::create();
            }
        } else {
            self.tray = None;
        }
    }

    pub(crate) fn leave_background(&mut self, ctx: &egui::Context) {
        self.hidden = false;
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(1360.0, 860.0)));
        // Visible(false) stops Windows redraws, so restore both flags.
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        ctx.request_repaint();
        self.refresh_now();
    }

    pub(crate) fn enter_background(&mut self, ctx: &egui::Context) {
        self.hidden = true;
        self.hid_at = Instant::now();
        self.history = HistoryStore::default();
        // Disk results (AI stores, Review, Projects, Explorer) survive the tray;
        // only live process state is dropped.
        self.snapshot = None;
        self.sessions.clear();
        self.planned_keys.clear();
        self.selected_session = None;
        self.pending_stop = None;
        self.observation.mark_gap();
        if let Some(sampler) = &mut self.sampler {
            sampler.enter_quiet();
        }
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        // Keep the window visible to winit so tray clicks still wake a frame.
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        ctx.request_repaint();
    }

    pub(crate) fn refresh_live(&mut self, ctx: &egui::Context) {
        // Cleanup, Explorer, AI, and Settings do not paint the process table.
        // Regrouping every sample there kept a core busy on the UI thread.
        if !self.nav.needs_live_sample() {
            self.poll_live(ctx);
            return;
        }
        if self.poll_live(ctx) {
            return;
        }
        if self.last_sample.elapsed() < self.prefs.power.sample_interval() {
            return;
        }
        self.spawn_live(ctx);
    }

    /// Take a finished sample. True while one is still running or waiting out a scroll.
    pub(crate) fn poll_live(&mut self, ctx: &egui::Context) -> bool {
        let Some(rx) = &self.live_rx else {
            return false;
        };
        // A scroll frame must not fold the process table. The gesture already repaints.
        let scrolling = !self.hidden && ctx.input(|input| input.time_since_last_scroll() < 0.35);
        if scrolling {
            ctx.request_repaint_after(Duration::from_millis(400));
            return true;
        }
        let Ok(fetch) = rx.try_recv() else {
            return true;
        };
        self.live_rx = None;
        self.finish_live(fetch);
        false
    }

    fn spawn_live(&mut self, ctx: &egui::Context) {
        let Some(sampler) = self.sampler.take() else {
            return;
        };
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.live_rx = Some(rx);
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("sweeploom-live".into())
            .spawn(move || {
                let fetch = sample_off_ui(sampler);
                let _ = tx.send(fetch);
                ctx.request_repaint();
            });
        if spawned.is_err() {
            self.live_rx = None;
            self.sampler = Some(ProcessSampler::new());
        }
    }

    fn finish_live(&mut self, fetch: LiveFetch) {
        self.sampler = Some(fetch.sampler);
        if self.hidden {
            if let Some(sampler) = &mut self.sampler {
                sampler.enter_quiet();
            }
            return;
        }
        let Some(snapshot) = fetch.snapshot else {
            self.last_sample = Instant::now();
            return;
        };
        self.install_snapshot(snapshot);
    }

    /// Redraw cadence. A running scan stays at 200 ms so progress moves;
    /// that does not shorten the process-sample interval above.
    pub(crate) fn frame_interval(&self) -> Duration {
        if self.scanning
            || self.ai_listing
            || self.scan_rx.is_some()
            || self.apply_rx.is_some()
            || self.scan_history.has_pending()
        {
            Duration::from_millis(200)
        } else {
            self.prefs.power.repaint_interval()
        }
    }

    /// Folders to measure this frame.
    ///
    /// On Projects, largest generated output goes first. Elsewhere only High
    /// keeps walking, and only the discovered roots.
    pub(crate) fn measure_paths(&self) -> Vec<PathBuf> {
        let on_projects =
            self.native_cleanup.shows_projects() && self.nav == crate::nav::Nav::Cleanup;
        if self.prefs.power.measures_on_projects_only() && !on_projects {
            return Vec::new();
        }
        if on_projects && !self.project_cards.is_empty() {
            let mut cards: Vec<_> = self.project_cards.iter().collect();
            cards.sort_by_key(|card| std::cmp::Reverse(card.artifact_bytes));
            return cards.into_iter().map(|card| card.path.clone()).collect();
        }
        self.project_roots.clone()
    }

    pub(crate) fn refresh_now(&mut self) {
        let Some(sampler) = &mut self.sampler else {
            return;
        };
        let mut snapshot = sampler.refresh(Duration::ZERO);
        snapshot.resolve_parents();
        let _ = enrich_network(&mut snapshot.processes);
        self.install_snapshot(snapshot);
    }

    fn install_snapshot(&mut self, mut snapshot: ProcessSnapshotSet) {
        self.history
            .record(&snapshot.processes, snapshot.captured_at);
        let roots = live::session_roots(self);
        live::rescore(
            &mut self.sessions,
            &mut self.last_busy,
            &mut snapshot,
            self.current_project.as_ref(),
            &roots,
            &mut self.observation,
        );
        let live_keys: HashSet<ProcessKey> = self
            .sessions
            .iter()
            .flat_map(|session| session.processes.iter().copied())
            .collect();
        self.planned_keys.retain(|key| live_keys.contains(key));
        self.helper_keys.retain(|key| live_keys.contains(key));
        let live_sessions: HashSet<SessionId> = self.sessions.iter().map(|item| item.id).collect();
        self.browser
            .tree_ids
            .retain(|id| live_sessions.contains(id));
        if let Some(handle) = &self.tray {
            tray::set_meter(
                handle,
                &crate::app_tray::meter_title(
                    snapshot.cpu.usage_percent,
                    snapshot.memory.used_bytes,
                ),
            );
        }
        self.snapshot = Some(snapshot);
        self.last_sample = Instant::now();
    }
}

/// Process sample finished away from the UI thread.
pub(crate) struct LiveFetch {
    sampler: ProcessSampler,
    snapshot: Option<ProcessSnapshotSet>,
}

/// `sysinfo` and the socket walk block for a noticeable slice of a second.
fn sample_off_ui(mut sampler: ProcessSampler) -> LiveFetch {
    let snapshot = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let mut snapshot = sampler.refresh(Duration::ZERO);
        snapshot.resolve_parents();
        let _ = enrich_network(&mut snapshot.processes);
        snapshot
    }));
    LiveFetch {
        sampler,
        snapshot: snapshot.ok(),
    }
}
