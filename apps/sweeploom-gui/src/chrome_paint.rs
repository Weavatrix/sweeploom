//! Colors for the sidebar and header. Light follows the site's warm paper.

use eframe::egui::{Color32, Stroke};

use crate::theme;

pub(super) fn rail_stroke(dark: bool) -> Stroke {
    if dark {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(229, 225, 217))
    }
}

pub(super) fn title_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(244, 246, 248)
    } else {
        Color32::from_rgb(21, 23, 27)
    }
}

pub(super) fn status_color(dark: bool, day: [u8; 3], night: [u8; 3]) -> Color32 {
    let [r, g, b] = if dark { night } else { day };
    Color32::from_rgb(r, g, b)
}

pub(super) fn section_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(112, 118, 130)
    } else {
        Color32::from_rgb(108, 114, 124)
    }
}

pub(super) fn nav_paint(dark: bool, selected: bool) -> (Color32, Color32, Color32, Color32) {
    if dark {
        return (
            Color32::from_rgb(28, 31, 38),
            Color32::from_rgb(36, 40, 48),
            picked(selected, theme::accent_soft(), [152, 158, 168]),
            picked(selected, Color32::from_rgb(244, 246, 248), [188, 194, 204]),
        );
    }
    let wash = theme::lerp(theme::chrome(), theme::accent(), 0.16);
    let icon = if selected {
        theme::accent()
    } else {
        theme::lerp(Color32::from_rgb(108, 114, 124), theme::accent(), 0.62)
    };
    (
        Color32::from_rgb(241, 239, 234),
        wash,
        icon,
        picked(selected, Color32::from_rgb(21, 23, 27), [80, 86, 95]),
    )
}

pub(super) fn section_label(ui: &mut eframe::egui::Ui, text: &str) {
    use eframe::egui::RichText;
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            RichText::new(text)
                .size(10.0)
                .extra_letter_spacing(1.25)
                .color(section_color(ui.visuals().dark_mode)),
        );
    });
}

pub(super) fn nav_mark(ui: &eframe::egui::Ui, rect: eframe::egui::Rect, amount: f32) {
    use eframe::egui::{Stroke, StrokeKind};
    if amount < 0.04 {
        return;
    }
    let color = theme::accent().gamma_multiply(amount);
    let bar = eframe::egui::Rect::from_min_size(
        rect.left_top() + eframe::egui::vec2(0.0, 6.0),
        eframe::egui::vec2(3.0, (rect.height() - 12.0).max(8.0)),
    );
    ui.painter().rect_filled(bar, 1.5, color);
    if ui.visuals().dark_mode {
        return;
    }
    ui.painter().rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0_f32, theme::accent().gamma_multiply(0.38 * amount)),
        StrokeKind::Inside,
    );
}

fn picked(selected: bool, on: Color32, off: [u8; 3]) -> Color32 {
    if selected {
        on
    } else {
        Color32::from_rgb(off[0], off[1], off[2])
    }
}
