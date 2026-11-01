//! Logical session table. Details sit in reserved space under the table.

use super::session_detail;
use super::session_fills;
use super::session_plan;
use super::session_raw;
use crate::app::SweepLoomApp;
use crate::sort::{Col, header_cell, header_cell_with_tip};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, RichText};
use egui_extras::Column;

const HELP: &str = "Logical sessions sit on the OS process tree. Click a row for members. A forgotten shell under Claude can be stopped without ending the agent.";

const MEMORY_TIP: &str = "Sum of each process's resident memory. Shared pages are counted in every process, so several simulators can each show the same runtime and the column adds up past the RAM actually in use. The line under a number is the largest process, or how many processes share that sum.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Spotlight,
    All,
    Raw,
}

pub fn ui_sessions(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    if crate::edition::STORE {
        widgets::page_title(ui, "Sessions", HELP);
        crate::edition::full_only(
            ui,
            "Live sessions need the full open-source edition",
            "App Store apps run in the macOS App Sandbox, which hides other apps' processes. This edition shows host memory and CPU on Overview, but it cannot list, group or stop dev servers, agents and builds.",
        );
        return;
    }
    if let Some(snapshot) = &app.snapshot {
        app.node_versions
            .poll(&snapshot.processes, snapshot.captured_at, ui.ctx());
    }
    sync_board(app);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Sessions").size(22.0).strong());
        widgets::help_mark(ui, HELP);
    });
    ui.add_space(2.0);
    widgets::caption(ui, &app.session_board.caption);
    ui.add_space(theme::LG);
    widgets::toolbar(ui, |ui| {
        let hidden = app.session_board.hidden;
        let mut view = match (app.group_raw, app.show_all_apps) {
            (true, _) => View::Raw,
            (false, true) => View::All,
            (false, false) => View::Spotlight,
        };
        let all = format!("All apps +{hidden}");
        if widgets::segmented(
            ui,
            &mut view,
            &[
                (View::Spotlight, "Dev sessions"),
                (View::All, all.as_str()),
                (View::Raw, "Process tree"),
            ],
        ) {
            app.group_raw = view == View::Raw;
            app.show_all_apps = view == View::All;
        }
        if !app.group_raw {
            widgets::search_field(
                ui,
                &mut app.session_search,
                "Filter: tool, Node version, PID or folder",
                300.0,
            );
            if !app.session_search.is_empty() && widgets::button(ui, "Clear", true).clicked() {
                app.session_search.clear();
            }
        }
        ui.end_row();
        ui.add_space(theme::XS);
        session_plan::controls(app, ui);
    });
    session_plan::extras(app, ui);
    if app.group_raw {
        session_raw::draw(app, ui);
        return;
    }
    draw_session_table(app, ui);
}

fn sync_board(app: &mut SweepLoomApp) {
    let view = super::session_board::BoardView {
        sessions: &app.sessions,
        processes: app
            .snapshot
            .as_ref()
            .map(|item| item.processes.as_slice())
            .unwrap_or(&[]),
        captured_at: app.snapshot.as_ref().map(|item| item.captured_at),
        sampled: app.snapshot.is_some(),
        versions: &app.node_versions,
        search: &app.session_search,
        show_all: app.show_all_apps,
        sort: app.session_sort,
        expanded: &app.expanded_sessions,
    };
    app.session_board.ensure(&view);
}

fn draw_session_table(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    let mut sort = app.session_sort;
    let mut selected = app.selected_session;
    if selected.is_some_and(|id| {
        !app.session_board.rows.iter().any(|row| {
            app.sessions
                .get(row.index)
                .is_some_and(|session| session.id == id)
        })
    }) {
        selected = None;
    }
    let mut planned = std::mem::take(&mut app.planned_keys);
    let mut toggle = None;
    let reserve = if selected.is_some() {
        (ui.available_height() * 0.55).clamp(240.0, 520.0)
    } else {
        40.0
    };
    let header_height = 30.0 + ui.spacing().item_spacing.y;
    let height = (ui.available_height() - reserve - header_height).max(140.0);
    let row_count = app.session_board.lines.len();
    ui.allocate_ui(
        egui::vec2(ui.available_width(), height + header_height),
        |ui| {
            // TableBuilder paints resize guides using the containing UI's bottom.
            // Keep both their paint and hit area inside the reserved table region.
            ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
            let scrolled = crate::widgets::table(ui, "sessions-workloads-v3")
                .striped(true)
                .resizable(true)
                .sense(egui::Sense::click())
                .min_scrolled_height(height)
                .max_scroll_height(height)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(34.0).clip(true).resizable(false))
                .column(Column::remainder().at_least(220.0).clip(true))
                .column(Column::exact(104.0).clip(true))
                .column(Column::exact(132.0).clip(true))
                .column(Column::exact(72.0).clip(true))
                .column(Column::exact(168.0).clip(true))
                .column(Column::initial(240.0).at_least(120.0).clip(true))
                .header(30.0, |mut header| {
                    header.col(|ui| {
                        ui.strong("");
                    });
                    header.col(|ui| header_cell(ui, &mut sort, Col::Name, "Session"));
                    header.col(|ui| header_cell(ui, &mut sort, Col::Procs, "Processes"));
                    header.col(|ui| {
                        header_cell_with_tip(ui, &mut sort, Col::Size, "Memory", MEMORY_TIP);
                    });
                    header.col(|ui| header_cell(ui, &mut sort, Col::Cpu, "CPU"));
                    header.col(|ui| header_cell(ui, &mut sort, Col::Status, "Status"));
                    header.col(|ui| {
                        ui.strong("Project / cwd");
                    });
                })
                .body(|body| {
                    body.rows(widgets::TABLE_ROW_TALL, row_count, |mut row| {
                        session_fills::fill_line(
                            &app.session_board.lines,
                            &app.sessions,
                            &app.session_board.rows,
                            &mut planned,
                            &mut row,
                            &mut selected,
                            &mut toggle,
                        );
                    });
                });
            crate::file_icon::note_motion(ui, scrolled.state.offset, scrolled.state.velocity());
        },
    );
    app.planned_keys = planned;
    app.session_sort = sort;
    if let Some(key) = toggle
        && !app.expanded_sessions.remove(&key)
    {
        app.expanded_sessions.insert(key);
    }
    if app.selected_session != selected {
        app.helper_keys.clear();
        app.confirm_helpers = false;
    }
    app.selected_session = selected;
    session_detail::draw_details(app, ui);
}
