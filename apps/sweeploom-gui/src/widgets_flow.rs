//! Directed magnitudes as labeled rows. The charts module already exports this.

use eframe::egui::{self, Color32};

use super::meter;

/// One directed magnitude.
pub struct FlowLink {
    /// Source label.
    pub from: String,
    /// Destination label.
    pub to: String,
    /// Relative width. The largest value in the slice fills the bar.
    pub value: f32,
    /// Bar color.
    pub color: Color32,
}

/// Stack `from → to` rows. Nothing is drawn when `links` is empty.
pub fn sankey(ui: &mut egui::Ui, links: &[FlowLink]) {
    let max = links.iter().map(|link| link.value).fold(0.0_f32, f32::max);
    for link in links {
        ui.horizontal(|ui| {
            let label = format!("{} → {}", link.from, link.to);
            ui.add(egui::Label::new(egui::RichText::new(label).size(13.0)).truncate());
            let fill = if max > 0.0 { link.value / max } else { 0.0 };
            meter(ui, fill, link.color, 88.0, 6.0);
        });
    }
}
