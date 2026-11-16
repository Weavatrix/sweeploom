//! Magnitude grid. A missing cell stays blank; it is never drawn as zero.

use eframe::egui::{self, Color32, Sense};

use crate::theme;

/// One row of a heatmap.
#[derive(Clone, Debug)]
pub struct HeatRow {
    /// Left label.
    pub label: String,
    /// Column values. `None` means that slice was not observed.
    pub cells: Vec<Option<f32>>,
    /// Hover text for each cell. Same length as `cells` when the caller has it.
    pub tips: Vec<String>,
}

/// Percent grid colored with the CPU load scale. Blank cells were not sampled.
pub fn heatmap(ui: &mut egui::Ui, rows: &[HeatRow], columns: &[String]) {
    if rows.is_empty() {
        return;
    }
    let cols = rows.iter().map(|row| row.cells.len()).max().unwrap_or(0);
    if cols == 0 {
        return;
    }
    let width = ui.available_width().max(120.0);
    let label_w = 124.0_f32.min(width * 0.34);
    let (cell_h, gap) = (14.0_f32, 3.0_f32);
    let header = if columns.iter().any(|label| !label.is_empty()) {
        16.0
    } else {
        0.0
    };
    let grid_h = rows.len() as f32 * cell_h + rows.len().saturating_sub(1) as f32 * gap;
    let height = header + grid_h + 4.0 + 16.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let mut tip = None;
    paint_grid(ui, rect, rows, columns, cols, label_w, cell_h, gap, header, &response, &mut tip);
    scale_row(ui, egui::Rect::from_min_max(
        egui::pos2(rect.left() + label_w, rect.bottom() - 16.0),
        rect.right_bottom(),
    ));
    if let Some(text) = tip {
        response.on_hover_text(text);
    }
}

fn paint_grid(
    ui: &egui::Ui,
    rect: egui::Rect,
    rows: &[HeatRow],
    columns: &[String],
    cols: usize,
    label_w: f32,
    cell_h: f32,
    gap: f32,
    header: f32,
    response: &egui::Response,
    tip: &mut Option<String>,
) {
    let plot = egui::Rect::from_min_max(
        egui::pos2(rect.left() + label_w, rect.top() + header),
        egui::pos2(rect.right(), rect.top() + header + rows.len() as f32 * (cell_h + gap)),
    );
    let cell_w = ((plot.width() - gap * cols.saturating_sub(1) as f32) / cols as f32).max(2.0);
    let font = egui::FontId::proportional(11.0);
    let ink = ui.visuals().text_color();
    let muted = theme::muted(ui);
    let hover = response.hover_pos();
    for (row_index, row) in rows.iter().enumerate() {
        let y = plot.top() + row_index as f32 * (cell_h + gap);
        let label_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left(), y),
            egui::vec2(label_w - 8.0, cell_h),
        );
        clipped(ui, label_rect, &row.label, &font, ink, false);
        for col in 0..cols {
            let x = plot.left() + col as f32 * (cell_w + gap);
            let cell = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(cell_w, cell_h));
            let value = row.cells.get(col).copied().flatten();
            let color = value.map_or_else(|| theme::inset(ui), |cpu| theme::load(ui, cpu));
            ui.painter().rect_filled(cell, 2.0, color);
            if hover.is_some_and(|pos| cell.contains(pos)) {
                *tip = row.tips.get(col).cloned().or_else(|| {
                    value.map(|cpu| format!("{} · {cpu:.0}%", row.label))
                });
            }
        }
    }
    for (col, label) in columns.iter().enumerate().take(cols) {
        if label.is_empty() {
            continue;
        }
        let x = plot.left() + col as f32 * (cell_w + gap);
        let head = egui::Rect::from_min_size(
            egui::pos2(x, rect.top()),
            egui::vec2(cell_w.max(36.0), header),
        );
        clipped(ui, head, label, &font, muted, true);
    }
}

fn scale_row(ui: &egui::Ui, rect: egui::Rect) {
    let steps = [0.0, 30.0, 60.0, 90.0];
    let labels = ["0%", "30%", "60%", "85%+"];
    let gap = 4.0;
    let swatch = 10.0;
    let font = egui::FontId::proportional(11.0);
    let muted = theme::muted(ui);
    let mut x = rect.left();
    for (index, value) in steps.iter().enumerate() {
        let chip = egui::Rect::from_min_size(egui::pos2(x, rect.center().y - 5.0), egui::vec2(swatch, swatch));
        ui.painter().rect_filled(chip, 2.0, theme::load(ui, *value));
        x += swatch + 4.0;
        let text = ui.painter().layout_no_wrap(labels[index].to_owned(), font.clone(), muted);
        ui.painter().galley(egui::pos2(x, rect.center().y - text.size().y / 2.0), text.clone(), muted);
        x += text.size().x + gap + 8.0;
    }
}

fn clipped(ui: &egui::Ui, rect: egui::Rect, text: &str, font: &egui::FontId, color: Color32, center: bool) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), color);
    let x = if center {
        rect.center().x - galley.size().x / 2.0
    } else {
        rect.left()
    };
    let pos = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
    ui.painter().with_clip_rect(rect).galley(pos, galley, color);
}
