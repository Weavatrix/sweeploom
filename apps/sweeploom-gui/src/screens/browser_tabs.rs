//! One row per browser process already in the task-manager sample.

use sweeploom_browser::process_caption;
use sweeploom_core::{ProcessKey, ProcessSnapshot, browser_identity};

use crate::format::{cpu_percent_label, format_bytes};
use crate::sort::{Col, Sort, header_cell};
use crate::widgets::table_scroll_height;
use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};

use super::browser_tab_info;

struct TaskRow {
    key: ProcessKey,
    family: &'static str,
    role: String,
    page: String,
    linked: bool,
    pid: u32,
    rss: u64,
    cpu: f32,
    remote: String,
}

pub fn draw(app: &mut crate::app::SweepLoomApp, ui: &mut egui::Ui) {
    ui.label(
        RichText::new(
            "Select a row for the page address, sockets, and close. The address is shown only when that process command line has one.",
        )
        .color(crate::theme::muted(ui)),
    );
    let Some(rows) = app
        .snapshot
        .as_ref()
        .map(|snapshot| collect(&snapshot.processes))
    else {
        ui.spinner();
        ui.label("Waiting for the first process sample…");
        return;
    };
    if rows.is_empty() {
        ui.label("No browser processes in the latest sample.");
        return;
    }
    let mut rows = rows;
    let mut sort = app.browser.tab_sort;
    sort_rows(&mut rows, sort);
    let mut picked = app.browser.selected_tab;
    draw_table(ui, &rows, &mut sort, &mut picked);
    if picked != app.browser.selected_tab {
        app.browser.confirm_tab = false;
    }
    app.browser.tab_sort = sort;
    app.browser.selected_tab = picked;
    browser_tab_info::draw(app, ui);
}

fn collect(processes: &[ProcessSnapshot]) -> Vec<TaskRow> {
    processes
        .iter()
        .filter_map(|process| {
            let identity = browser_identity(process)?;
            let page = browser_tab_info::page_url(&process.command);
            Some(TaskRow {
                key: process.key,
                family: identity.family,
                role: process_caption(&process.command),
                linked: page.is_some(),
                page: page.unwrap_or_else(|| "In the browser".to_owned()),
                pid: process.pid,
                rss: process.rss_bytes,
                cpu: process.cpu_percent,
                remote: if process.network.connections_available {
                    remotes(&process.network.remotes)
                } else {
                    "…".to_owned()
                },
            })
        })
        .collect()
}

fn remotes(values: &[String]) -> String {
    join_limited(values.iter().cloned())
}

fn join_limited(mut values: impl Iterator<Item = String>) -> String {
    let mut shown = Vec::new();
    for value in values.by_ref().take(3) {
        shown.push(value);
    }
    let extra = values.count();
    if shown.is_empty() {
        return "—".to_owned();
    }
    if extra > 0 {
        shown.push(format!("+{extra}"));
    }
    shown.join(", ")
}

fn sort_rows(rows: &mut [TaskRow], sort: Sort) {
    rows.sort_by(|left, right| {
        let order = match sort.col {
            Col::Name => left.role.cmp(&right.role),
            Col::Cpu => left.cpu.total_cmp(&right.cpu),
            Col::Status => left.family.cmp(right.family),
            _ => left.rss.cmp(&right.rss),
        };
        if sort.desc { order.reverse() } else { order }
    });
}

fn draw_table(
    ui: &mut egui::Ui,
    rows: &[TaskRow],
    sort: &mut Sort,
    picked: &mut Option<ProcessKey>,
) {
    let reserve = if picked.is_some() { 280.0 } else { 28.0 };
    let height = (table_scroll_height(ui) - reserve).max(140.0);
    TableBuilder::new(ui)
        .id_salt("browser-tasks")
        .max_scroll_height(height)
        .column(Column::exact(96.0).clip(true))
        .column(Column::exact(148.0).clip(true))
        .column(Column::remainder().at_least(160.0).clip(true))
        .column(Column::exact(68.0).clip(true))
        .column(Column::exact(80.0).clip(true))
        .column(Column::exact(64.0).clip(true))
        .column(Column::remainder().at_least(120.0).clip(true))
        .header(30.0, |mut header| {
            header.col(|ui| header_cell(ui, sort, Col::Status, "Browser"));
            header.col(|ui| header_cell(ui, sort, Col::Name, "Role"));
            header.col(|ui| {
                ui.strong("Page");
            });
            header.col(|ui| {
                ui.strong("PID");
            });
            header.col(|ui| header_cell(ui, sort, Col::Size, "Memory"));
            header.col(|ui| header_cell(ui, sort, Col::Cpu, "CPU"));
            header.col(|ui| {
                ui.strong("Remote");
            });
        })
        .body(|body| {
            body.rows(crate::widgets::TABLE_ROW, rows.len(), |mut row| {
                let Some(item) = rows.get(row.index()) else {
                    return;
                };
                fill_row(&mut row, item, picked);
            });
        });
}

fn fill_row(
    row: &mut egui_extras::TableRow<'_, '_>,
    item: &TaskRow,
    picked: &mut Option<ProcessKey>,
) {
    row.set_selected(*picked == Some(item.key));
    row.col(|ui| {
        ui.label(item.family);
    });
    row.col(|ui| {
        ui.add(egui::Label::new(&item.role).truncate());
    });
    row.col(|ui| {
        let color = if item.linked {
            link_color(ui)
        } else {
            crate::theme::muted(ui)
        };
        ui.add(egui::Label::new(RichText::new(&item.page).color(color)).truncate());
    });
    row.col(|ui| {
        ui.label(RichText::new(item.pid.to_string()).color(crate::theme::muted(ui)));
    });
    row.col(|ui| {
        ui.label(format_bytes(item.rss));
    });
    row.col(|ui| {
        let cores = crate::widgets::logical_cores(ui.ctx());
        ui.label(cpu_percent_label(item.cpu, cores))
            .on_hover_text(crate::format::cpu_hover(item.cpu, cores));
    });
    row.col(|ui| {
        ui.add(egui::Label::new(&item.remote).truncate());
    });
    if row.response().clicked() {
        *picked = Some(item.key);
    }
}

fn link_color(ui: &egui::Ui) -> egui::Color32 {
    if ui.visuals().dark_mode {
        crate::theme::accent_soft()
    } else {
        egui::Color32::from_rgb(133, 86, 15)
    }
}
