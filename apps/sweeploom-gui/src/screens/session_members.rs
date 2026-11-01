//! Member processes of a logical session. Helpers can be stopped without the root.

use eframe::egui::{self, RichText};
use sweeploom_core::{LiveSession, ProcessKey, ProcessSafetyClass, ProcessSnapshot, SessionKind};
use sweeploom_session::classify_process;

use crate::app::SweepLoomApp;
use crate::format::format_bytes;
use crate::nav::Nav;
use crate::widgets::pointer;

pub fn draw(app: &mut SweepLoomApp, ui: &mut egui::Ui, session: &LiveSession) {
    let root = session.processes.first().copied();
    let mut selected = std::mem::take(&mut app.helper_keys);
    let mut open_browser = false;
    let stoppable = paint_members(app, ui, session, root, &mut selected, &mut open_browser);
    app.helper_keys = selected;
    if open_browser {
        app.nav = Nav::Browser;
    }
    if stoppable {
        draw_stop(app, ui, session);
    }
}

fn paint_members(
    app: &SweepLoomApp,
    ui: &mut egui::Ui,
    session: &LiveSession,
    root: Option<ProcessKey>,
    selected: &mut std::collections::HashSet<ProcessKey>,
    open_browser: &mut bool,
) -> bool {
    let Some(snapshot) = &app.snapshot else {
        return false;
    };
    let index = super::session_lookup::ProcessIndex::new(&snapshot.processes);
    let mut members: Vec<&ProcessSnapshot> = session
        .processes
        .iter()
        .filter_map(|key| index.get(*key))
        .collect();
    if members.is_empty() {
        return false;
    }
    members.sort_by_key(|process| std::cmp::Reverse(process.rss_bytes));
    ui.add_space(crate::theme::SM);
    crate::widgets::section_heading(ui, &format!("Member processes · {}", members.len()));
    if session.kind == SessionKind::Browser {
        ui.label("Tabs are not OS processes. Discard stale tabs on Browser; this tree stays Keep.");
        if pointer(ui.button("Open Browser")).clicked() {
            *open_browser = true;
        }
        for process in members.iter().take(16) {
            ui.label(format!(
                "{}  pid {}  {}  {}",
                process.name,
                process.pid,
                format_bytes(process.rss_bytes),
                crate::format::cpu_percent_label(
                    process.cpu_percent,
                    crate::widgets::logical_cores(ui.ctx()),
                )
            ))
            .on_hover_text(crate::format::cpu_hover(
                process.cpu_percent,
                crate::widgets::logical_cores(ui.ctx()),
            ));
        }
        return false;
    }
    crate::widgets::caption(
        ui,
        "Largest resident memory first. Shared pages are counted in each process. Check a helper to stop it without ending the session. Root is the session itself.",
    );
    ui.add_space(crate::theme::SM);
    paint_member_list(ui, session.id.0, &members, root, selected);
    true
}

fn paint_member_list(
    ui: &mut egui::Ui,
    session_id: u64,
    members: &[&ProcessSnapshot],
    root: Option<ProcessKey>,
    selected: &mut std::collections::HashSet<ProcessKey>,
) {
    const ROW: f32 = 72.0;
    let height = (members.len() as f32 * (ROW + ui.spacing().item_spacing.y)).min(320.0);
    egui::ScrollArea::vertical()
        .id_salt(("session-members", session_id))
        .max_height(height)
        .auto_shrink([false, true])
        .show_rows(ui, ROW, members.len(), |ui, range| {
            for index in range {
                draw_member_row(ui, members[index], root, selected);
            }
        });
}

fn draw_member_row(
    ui: &mut egui::Ui,
    process: &ProcessSnapshot,
    root: Option<ProcessKey>,
    selected: &mut std::collections::HashSet<ProcessKey>,
) {
    let blocked = process.safety_class == ProcessSafetyClass::SystemCritical;
    let mut on = selected.contains(&process.key);
    let role = member_role(process, root);
    let identity = sweeploom_session::node_identity(process);
    let title = identity
        .as_ref()
        .map(|id| format!("Node · {}", id.workload))
        .unwrap_or_else(|| process.name.clone());
    let cores = crate::widgets::logical_cores(ui.ctx());
    let response = crate::widgets::panel_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if crate::widgets::check_enabled(ui, &mut on, !blocked).changed() {
                if on {
                    selected.insert(process.key);
                } else {
                    selected.remove(&process.key);
                }
            }
            ui.label(RichText::new(title).strong());
            let tone = if role == "root" {
                crate::theme::Tone::Info
            } else {
                crate::theme::Tone::Muted
            };
            crate::widgets::pill(ui, role, tone);
            ui.label(
                RichText::new(format!(
                    "PID {} · {} · {}",
                    process.pid,
                    format_bytes(process.rss_bytes),
                    crate::format::cpu_percent_label(process.cpu_percent, cores),
                ))
                .size(12.5)
                .color(crate::theme::muted(ui)),
            );
        });
    });
    response
        .response
        .on_hover_text(member_tip(process, &identity, cores));
}

fn member_tip(
    process: &ProcessSnapshot,
    identity: &Option<sweeploom_session::NodeIdentity>,
    cores: usize,
) -> String {
    let mut lines = vec![
        format!(
            "PID {} · parent {} · up {}",
            process.pid,
            process
                .parent
                .map(|key| key.pid.to_string())
                .unwrap_or_else(|| "?".into()),
            super::session_label::duration(process.runtime)
        ),
        crate::format::cpu_hover(process.cpu_percent, cores),
    ];
    if let Some(script) = identity.as_ref().and_then(|id| id.entrypoint.as_ref()) {
        lines.push(format!("Script: {}", script.display()));
    }
    if let Some(exe) = &process.exe {
        lines.push(format!("Executable: {}", exe.display()));
    }
    if let Some(cwd) = &process.cwd {
        lines.push(format!("Working directory: {}", cwd.display()));
    }
    let command = process.command.join(" ");
    if !command.is_empty() {
        lines.push(format!("Command: {command}"));
    }
    lines.join("\n")
}

fn member_role(process: &ProcessSnapshot, root: Option<ProcessKey>) -> &'static str {
    if Some(process.key) == root {
        return "root";
    }
    classify_process(process)
        .map(|item| item.kind.label())
        .unwrap_or("helper")
}

fn draw_stop(app: &mut SweepLoomApp, ui: &mut egui::Ui, session: &LiveSession) {
    let keys: Vec<ProcessKey> = session
        .processes
        .iter()
        .copied()
        .filter(|key| app.helper_keys.contains(key))
        .collect();
    if keys.is_empty() {
        app.confirm_helpers = false;
        return;
    }
    if !app.confirm_helpers {
        if crate::widgets::danger_button(ui, "Stop selected processes…", true).clicked() {
            app.confirm_helpers = true;
            app.confirm_terminate = false;
        }
        return;
    }
    ui.label(format!(
        "Stop {} selected process(es) in {}? The rest of the session stays running.",
        keys.len(),
        session.label()
    ));
    ui.horizontal(|ui| {
        if pointer(ui.button("Cancel")).clicked() {
            app.confirm_helpers = false;
        }
        if crate::widgets::apply_button(ui, "Stop gracefully").clicked() {
            super::session_actions::apply_stop(app, &keys, false);
            app.helper_keys.clear();
            app.confirm_helpers = false;
        }
    });
}
