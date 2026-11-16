//! Name, meter and value. Text stays in ink; color is only the bar.

use eframe::egui::{self, Color32, Sense};

use super::super::pointer;

/// One labeled magnitude.
pub struct Rank {
    /// Row name.
    pub label: String,
    /// Bar length, 0–1. Values outside that range are clamped by the meter.
    pub fill: f32,
    /// Value printed at the end of the row.
    pub detail: String,
    /// Hover text. Empty shows nothing.
    pub tip: String,
    /// Bar color. Not used for the label.
    pub color: Color32,
    /// When true, the row is a button and [`rank_bars`] can return its index.
    pub clickable: bool,
}

/// Stacked magnitude rows. Returns the clicked index when that row is `clickable`.
pub fn rank_bars(ui: &mut egui::Ui, rows: &[Rank]) -> Option<usize> {
    let mut hit = None;
    for (index, row) in rows.iter().enumerate() {
        let response = ui
            .horizontal(|ui| {
                let width = (ui.available_width() - 210.0).max(80.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(width, 20.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_width(width);
                        ui.add(
                            egui::Label::new(egui::RichText::new(&row.label).size(13.0)).truncate(),
                        );
                    },
                );
                super::meter(ui, row.fill, row.color, 88.0, 6.0);
                ui.label(egui::RichText::new(&row.detail).size(13.0));
            })
            .response;
        if !row.tip.is_empty() {
            response.clone().on_hover_text(&row.tip);
        }
        if row.clickable && pointer(response.interact(Sense::click())).clicked() {
            hit = Some(index);
        }
    }
    hit
}
