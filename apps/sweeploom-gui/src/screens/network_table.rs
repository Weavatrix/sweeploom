//! Network table: one flexible remote column, icons, and a pinned height.

use std::sync::Arc;
use std::time::SystemTime;

use sweeploom_core::ProcessKey;

use crate::format::{cpu_percent_label, format_bytes};
use crate::sort::{Col, Sort, header_cell};
use crate::widgets::{self, two_line};
use eframe::egui::{self, RichText};
use egui_extras::Column;

use super::Row;

#[derive(Clone)]
struct Cache {
    at: SystemTime,
    n: usize,
    bytes: bool,
    rows: Arc<Vec<Row>>,
}

pub(super) fn cached(ui: &egui::Ui, at: SystemTime, n: usize) -> Option<(bool, Arc<Vec<Row>>)> {
    let hit = ui.ctx().data(|data| data.get_temp::<Cache>(cache_id()))?;
    (hit.at == at && hit.n == n).then_some((hit.bytes, hit.rows))
}

pub(super) fn store(ui: &egui::Ui, at: SystemTime, n: usize, bytes: bool, rows: Arc<Vec<Row>>) {
    ui.ctx().data_mut(|data| {
        data.insert_temp(cache_id(), Cache { at, n, bytes, rows });
    });
}

fn cache_id() -> egui::Id {
    egui::Id::new("sweeploom-network-rows")
}

/// Draw the process table and leave the lower half of the page for the detail card.
pub(super) fn draw(
    ui: &mut egui::Ui,
    rows: &[Row],
    sort: &mut Sort,
    picked: &mut Option<ProcessKey>,
    bytes: bool,
) {
    let reserve = if picked.is_some() {
        (ui.available_height() * 0.5).clamp(240.0, 440.0)
    } else {
        28.0
    };
    let header_height = 30.0 + ui.spacing().item_spacing.y;
    let height = (ui.available_height() - reserve - header_height).max(160.0);
    ui.allocate_ui(
        egui::vec2(ui.available_width(), height + header_height),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
            let scrolled = columns(widgets::table(ui, "network-grid-v3"), bytes, height)
                .striped(true)
                .resizable(true)
                .sense(egui::Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .header(30.0, |mut header| headers(&mut header, sort, bytes))
                .body(|body| {
                    let order = order(rows, *sort);
                    body.rows(widgets::TABLE_ROW_TALL, rows.len(), |mut row| {
                        let Some(item) = order.get(row.index()).and_then(|&index| rows.get(index))
                        else {
                            return;
                        };
                        fill_row(&mut row, item, picked, bytes);
                    });
                });
            crate::file_icon::note_motion(ui, scrolled.state.offset, scrolled.state.velocity());
        },
    );
}

fn columns(
    table: egui_extras::TableBuilder<'_>,
    bytes: bool,
    height: f32,
) -> egui_extras::TableBuilder<'_> {
    let table = table
        .min_scrolled_height(height)
        .max_scroll_height(height)
        .column(Column::initial(220.0).at_least(170.0).clip(true))
        .column(Column::remainder().at_least(260.0).clip(true))
        .column(Column::initial(200.0).at_least(120.0).clip(true))
        .column(Column::initial(108.0).at_least(72.0).clip(true));
    let table = if bytes {
        table
            .column(Column::exact(92.0).clip(true))
            .column(Column::exact(92.0).clip(true))
    } else {
        table
    };
    table
        .column(Column::exact(72.0).clip(true))
        .column(Column::exact(132.0).clip(true))
}

fn order(rows: &[Row], sort: Sort) -> Vec<usize> {
    let mut index: Vec<usize> = (0..rows.len()).collect();
    index.sort_by(|&left, &right| {
        let order = match sort.col {
            Col::Name => rows[left].name.cmp(&rows[right].name),
            Col::Cpu => rows[left].cpu.total_cmp(&rows[right].cpu),
            Col::Size => rows[left].rss.cmp(&rows[right].rss),
            _ => rows[left].name.cmp(&rows[right].name),
        };
        if sort.desc { order.reverse() } else { order }
    });
    index
}

fn headers(header: &mut egui_extras::TableRow<'_, '_>, sort: &mut Sort, bytes: bool) {
    header.col(|ui| header_cell(ui, sort, Col::Name, "Process"));
    header.col(|ui| plain_header(ui, "To"));
    header.col(|ui| plain_header(ui, "From"));
    header.col(|ui| plain_header(ui, "Listen"));
    if bytes {
        header.col(|ui| plain_header(ui, "Down"));
        header.col(|ui| plain_header(ui, "Up"));
    }
    header.col(|ui| header_cell(ui, sort, Col::Cpu, "CPU"));
    header.col(|ui| header_cell(ui, sort, Col::Size, "Memory"));
}

fn plain_header(ui: &mut egui::Ui, name: &str) {
    ui.add(egui::Label::new(RichText::new(name).strong()).selectable(false));
}

fn fill_row(
    row: &mut egui_extras::TableRow<'_, '_>,
    item: &Row,
    picked: &mut Option<ProcessKey>,
    bytes: bool,
) {
    row.set_selected(*picked == Some(item.key));
    row.col(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        crate::brand::show_marked(ui, &item.name, None, item.icon.as_deref(), 18.0);
        two_line(
            ui,
            RichText::new(&item.name).strong(),
            &format!("pid {}", item.pid),
        );
    });
    row.col(|ui| clipped(ui, &item.to, &item.to_full));
    row.col(|ui| clipped(ui, &item.from, &item.from_full));
    row.col(|ui| clipped(ui, &item.listen, &item.listen_full));
    if bytes {
        row.col(|ui| {
            ui.label(super::traffic(item.bytes, item.down));
        });
        row.col(|ui| {
            ui.label(super::traffic(item.bytes, item.up));
        });
    }
    row.col(|ui| cpu_cell(ui, item.cpu));
    row.col(|ui| {
        ui.label(format_bytes(item.rss));
    });
    if row.response().clicked() {
        *picked = Some(item.key);
    }
}

fn clipped(ui: &mut egui::Ui, short: &str, full: &str) {
    ui.add(egui::Label::new(short).truncate().selectable(false))
        .on_hover_text(full);
}

fn cpu_cell(ui: &mut egui::Ui, cpu: f32) {
    let cores = widgets::logical_cores(ui.ctx());
    let text = cpu_percent_label(cpu, cores);
    let rich = if crate::format::cpu_is_hot(cpu, cores) {
        RichText::new(text).color(crate::theme::tone(ui, crate::theme::Tone::Warn))
    } else {
        RichText::new(text)
    };
    ui.add(egui::Label::new(rich).selectable(false))
        .on_hover_text(crate::format::cpu_hover(cpu, cores));
}
