//! Application state. Screens live in `screens/`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Instant, SystemTime};

use eframe::egui;

use crossbeam_channel::Receiver;
use sweeploom_ai::AiOffer;
use sweeploom_core::{
    LiveSession, ObservationTracker, PendingTermination, ProcessKey, ProjectId, Receipt, SessionId,
};
use sweeploom_dev::ReviewRow;
use sweeploom_history::HistoryStore;
use sweeploom_platform::UserLocations;
use sweeploom_process::{ProcessSampler, ProcessSnapshotSet};
use sweeploom_storage::InventoryReport;

use crate::chrome;
use crate::live;
use crate::nav::Nav;
use crate::prefs::Prefs;
use crate::scan_job::{RebuildMsg, ScanMsg};
use crate::screens::{AiGroup, BrowserUi, ProjectCard, ProjectGroup};
use crate::sort::Sort;
use crate::theme;
use crate::tray::{self, TrayIconHandle};

#[path = "app_build.rs"]
mod build;
#[path = "app_live.rs"]
mod live_state;

/// Live UI application.
pub struct SweepLoomApp {
    pub(crate) nav: Nav,
    pub(crate) history_view: crate::screens::HistoryView,
    /// `None` while a sample is running on the background thread.
    pub(crate) sampler: Option<ProcessSampler>,
    /// In-flight process sample. Applied on a frame that is not scrolling.
    pub(crate) live_rx: Option<Receiver<live_state::LiveFetch>>,
    pub(crate) last_sample: Instant,
    pub(crate) last_quiet: Instant,
    pub(crate) snapshot: Option<ProcessSnapshotSet>,
    pub(crate) sessions: Vec<LiveSession>,
    pub(crate) session_board: crate::screens::SessionBoard,
    pub(crate) node_versions: crate::node_versions::NodeVersions,
    pub(crate) selected_session: Option<SessionId>,
    pub(crate) group_raw: bool,
    pub(crate) session_search: String,
    pub(crate) show_all_apps: bool,
    pub(crate) session_sort: Sort,
    pub(crate) review_sort: Sort,
    pub(crate) project_sort: Sort,
    pub(crate) project_group: ProjectGroup,
    pub(crate) collapsed_project_groups: HashSet<String>,
    pub(crate) project_cards: Vec<ProjectCard>,
    pub(crate) project_card_stamp: u64,
    pub(crate) project_sizes: crate::project_sizes::ProjectSizes,
    pub(crate) ai_sort: Sort,
    pub(crate) ai_group: AiGroup,
    pub(crate) collapsed_ai_groups: HashSet<String>,
    pub(crate) expanded_history: HashSet<String>,
    pub(crate) expanded_sessions: HashSet<String>,
    pub(crate) explorer_sort: Sort,
    pub(crate) selected_explorer: HashSet<PathBuf>,
    pub(crate) selected_projects: HashSet<PathBuf>,
    pub(crate) native_cleanup: crate::native_cleanup::NativeCleanup,
    pub(crate) disk_actions: crate::disk_actions::DiskActions,
    pub(crate) expanded_explorer: HashSet<String>,
    pub(crate) process_sort: Sort,
    pub(crate) history_sort: Sort,
    pub(crate) history: HistoryStore,
    pub(crate) history_board: crate::screens::HistoryBoard,
    pub(crate) inventory: Option<InventoryReport>,
    pub(crate) inventory_error: Option<String>,
    pub(crate) scan_history: crate::scan_history::ScanHistory,
    pub(crate) inventory_at: Option<u64>,
    pub(crate) inventory_cached: bool,
    pub(crate) disk_history_filter: String,
    pub(crate) disk_history_selected: Option<(crate::scan_history::Source, PathBuf)>,
    pub(crate) scan_root: String,
    pub(crate) locations: UserLocations,
    pub(crate) confirm_terminate: bool,
    pub(crate) pending_stop: Option<PendingTermination>,
    pub(crate) observation: ObservationTracker,
    pub(crate) confirm_force: bool,
    pub(crate) pending_force: Option<Vec<ProcessKey>>,
    pub(crate) action_message: Option<String>,
    pub(crate) review: Vec<ReviewRow>,
    pub(crate) last_receipt: Option<Receipt>,
    pub(crate) last_cleanup_summary: Option<String>,
    pub(crate) free_gb: String,
    pub(crate) free_ram_gb: String,
    pub(crate) reduce_cpu: String,
    pub(crate) planned_keys: HashSet<ProcessKey>,
    pub(crate) helper_keys: HashSet<ProcessKey>,
    pub(crate) confirm_planned: bool,
    pub(crate) confirm_helpers: bool,
    pub(crate) browser: BrowserUi,
    pub(crate) current_project: Option<ProjectId>,
    pub(crate) project_roots: Vec<PathBuf>,
    pub(crate) last_busy: HashMap<ProcessKey, SystemTime>,
    pub(crate) volumes: Vec<(PathBuf, u64, u64)>,
    pub(crate) scanning: bool,
    /// True after the first review walk. Launch stays idle until Cleanup.
    pub(crate) review_started: bool,
    pub(crate) scan_entries: u64,
    pub(crate) scan_bytes: u64,
    pub(crate) scan_hint: String,
    pub(crate) ai_offers: Option<Vec<AiOffer>>,
    pub(crate) ai_listing: bool,
    pub(crate) prefs: Prefs,
    pub(crate) folder_access: crate::folder_access::FolderAccess,
    pub(crate) hidden: bool,
    pub(crate) hid_at: Instant,
    pub(crate) tray: Option<TrayIconHandle>,
    pub(crate) force_quit: bool,
    start_hidden: bool,
    pub(crate) scan_rx: Option<Receiver<ScanMsg>>,
    pub(crate) rebuild_rx: Option<Receiver<RebuildMsg>>,
    pub(crate) review_after_scan: bool,
    pub(crate) apply_rx: Option<Receiver<(String, Receipt)>>,
    pub(crate) ai_rx: Option<Receiver<Result<Vec<AiOffer>, String>>>,
    pub(crate) advisories: Option<sweeploom_osv::Report>,
    pub(crate) advisory_error: Option<String>,
    pub(crate) advisory_rx: Option<Receiver<Result<sweeploom_osv::Report, String>>>,
    pub(crate) vault: crate::screens::VaultScreen,
}

impl SweepLoomApp {
    /// Construct and take the first process sample.
    pub fn new(cc: &eframe::CreationContext<'_>, start_hidden: bool) -> Self {
        let locations = crate::edition::locations();
        // Grants must be live before the first discovery below.
        let folder_access =
            crate::folder_access::FolderAccess::load(locations.app_data.join("folder-access.json"));
        let prefs = Prefs::load(&locations.app_config.join("prefs.json"));
        let scan_history =
            crate::scan_history::ScanHistory::load(locations.app_data.join("scan-history.json"));
        let saved = scan_history.scans().last().cloned();
        let cached_projects = scan_history.projects().to_vec();
        let cached_sizes = crate::project_sizes::ProjectSizes::restore(&scan_history);
        theme::apply(&cc.egui_ctx, prefs.theme, prefs.ui_scale);
        tray::install_wake(cc.egui_ctx.clone());
        crate::edition::prepare_sampler();
        let mut sampler = ProcessSampler::new();
        let (snapshot, sessions) = live::sample_with(&mut sampler, &locations);
        let mut app = build::build(build::Boot {
            sampler,
            snapshot,
            sessions,
            saved,
            cached_projects,
            scan_history,
            locations,
            prefs,
            folder_access,
            start_hidden,
        });
        live::stamp_first(&mut app);
        // A launch-time review walks every git tree and pegs the machine on
        // Sessions and Overview. Cleanup starts that walk the first time it opens.
        app.project_sizes = cached_sizes;
        app
    }
}

impl eframe::App for SweepLoomApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.poll_native();
        let _ = self.poll_disk(false);
        self.project_sizes
            .poll(&[], 0, &egui::Context::default(), &mut self.scan_history);
        self.scan_history.flush();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.scan_history.poll_save();
        self.ensure_tray();
        if self.start_hidden {
            self.start_hidden = false;
            self.enter_background(ctx);
        }
        self.handle_tray(ctx);
        if self.stay_background(ctx) {
            self.poll_live(ctx);
            self.poll_native();
            let _ = self.poll_disk(true);
            return;
        }
        apply_theme(ctx, self.prefs.theme, self.prefs.ui_scale);
        self.refresh_live(ctx);
        ctx.request_repaint_after(self.frame_interval());
        if self.nav == Nav::Projects {
            self.native_cleanup.show_projects();
            self.nav = Nav::Cleanup;
        }
        if self.nav == Nav::Cleanup && !self.review_started {
            self.rebuild_review();
        }
        if self.native_cleanup.shows_projects() && self.nav == Nav::Cleanup {
            crate::screens::refresh_cards(self);
        }
        let batch = self.prefs.power.measure_batch();
        let paths = self.measure_paths();
        self.project_sizes
            .poll(&paths, batch, ctx, &mut self.scan_history);
        chrome::draw(ctx, self);
        self.disk_dialog(ctx);
        self.native_dialog(ctx);
        self.poll_native();
        self.poll_trash();
        let _ = self.poll_disk(true);
        self.poll_folder_access();
    }
}

/// Fonts and the palette are installed once per theme. Replacing the style
/// every frame rebuilds text layout and makes a scrolling table hitch.
fn apply_theme(ctx: &egui::Context, mode: crate::prefs::ThemeMode, scale: f32) {
    let key = (mode, scale.to_bits(), ctx.system_theme());
    let id = egui::Id::new("sweeploom-theme-key");
    let same = ctx.data(|data| {
        data.get_temp::<(crate::prefs::ThemeMode, u32, Option<egui::Theme>)>(id) == Some(key)
    });
    if same {
        return;
    }
    ctx.data_mut(|data| data.insert_temp(id, key));
    theme::apply(ctx, mode, scale);
}
