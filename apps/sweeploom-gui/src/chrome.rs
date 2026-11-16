//! Header and sidebar chrome.

use eframe::egui::{self, Color32, Margin, RichText, Stroke};

use crate::app::SweepLoomApp;
use crate::icons;
use crate::nav::Nav;
use crate::screens;
use crate::theme;
use crate::widgets;

#[cfg(debug_assertions)]
#[path = "shots.rs"]
pub(crate) mod shots;

#[path = "chrome_paint.rs"]
mod paint;

pub fn draw(ctx: &egui::Context, app: &mut SweepLoomApp) {
    #[cfg(debug_assertions)]
    shots::drive(ctx, app);
    if let Some(snapshot) = &app.snapshot {
        widgets::cpu_cores::record(ctx, snapshot);
    }
    restore_if_tiny(ctx);
    let dark = ctx.style().visuals.dark_mode;
    let hairline = paint::rail_stroke(dark);
    egui::TopBottomPanel::top("header")
        .exact_height(52.0)
        .frame(
            egui::Frame::new()
                .fill(theme::chrome())
                .inner_margin(Margin::symmetric(16, 8))
                .stroke(hairline),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                crate::mark::show(ui, 24.0);
                ui.add_space(4.0);
                ui.heading(
                    RichText::new("SweepLoom")
                        .size(17.0)
                        .strong()
                        .color(paint::title_color(dark)),
                );
                ui.add_space(4.0);
                if !crate::edition::STORE {
                    widgets::chip(
                        ui,
                        "preview",
                        Color32::from_rgb(36, 32, 24),
                        theme::accent_soft(),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    header_status(ui, app);
                });
            });
        });
    egui::SidePanel::left("nav")
        .resizable(false)
        .exact_width(212.0)
        .frame(
            egui::Frame::new()
                .fill(theme::chrome())
                .inner_margin(Margin::symmetric(12, 8))
                .stroke(hairline),
        )
        .show(ctx, |ui| {
            draw_nav(ui, app);
        });
    egui::CentralPanel::default()
        .frame(
            egui::Frame::central_panel(&ctx.style()).inner_margin(Margin {
                left: theme::XL as i8,
                right: theme::XL as i8,
                top: 20,
                bottom: theme::LG as i8,
            }),
        )
        .show(ctx, |ui| {
            ui.set_width(ui.available_width());
            if app.nav.owns_scroll() {
                draw_page(app, ui);
            } else {
                let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
                #[cfg(debug_assertions)]
                let area = match shots::page_scroll(ui.ctx()) {
                    Some(offset) => area.vertical_scroll_offset(offset),
                    None => area,
                };
                area.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    draw_page(app, ui);
                });
            }
        });
}

fn header_status(ui: &mut egui::Ui, app: &SweepLoomApp) {
    let dark = ui.visuals().dark_mode;
    let (text, color, busy) = if app.apply_rx.is_some() {
        (
            "Cleaning up",
            paint::status_color(dark, [133, 86, 15], [240, 196, 110]),
            true,
        )
    } else if app.scanning {
        (
            "Scanning",
            paint::status_color(dark, [29, 107, 71], [120, 220, 160]),
            true,
        )
    } else if app.observation_gap() {
        (
            "Observation gap",
            paint::status_color(dark, [166, 61, 39], [250, 150, 120]),
            false,
        )
    } else {
        (
            "Live",
            paint::status_color(dark, [29, 107, 71], [120, 220, 160]),
            false,
        )
    };
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), egui::FontId::proportional(12.5), color);
    let size = egui::vec2(galley.size().x + 34.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        13.0,
        theme::lerp(theme::chrome(), color, 0.14),
        Stroke::new(1.0_f32, theme::lerp(theme::chrome(), color, 0.4)),
        egui::StrokeKind::Inside,
    );
    let pulse = if busy {
        let t = ui.input(|input| input.time) as f32;
        0.55 + 0.45 * (t * 3.0).sin().abs()
    } else {
        1.0
    };
    painter.circle_filled(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        3.5,
        color.gamma_multiply(pulse),
    );
    painter.galley(
        egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    let tip = format!(
        "Theme: {} · Power: {}",
        app.prefs.theme.label(),
        app.prefs.power.label()
    );
    response.on_hover_text(tip);
    if busy {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(80));
    }
}

fn draw_nav(ui: &mut egui::Ui, app: &mut SweepLoomApp) {
    ui.spacing_mut().item_spacing.y = 2.0;
    let mut last_section = "";
    for nav in Nav::ALL.into_iter().filter(|nav| nav.visible()) {
        if nav.section() != last_section {
            let first = last_section.is_empty();
            last_section = nav.section();
            ui.add_space(if first { 6.0 } else { 14.0 });
            paint::section_label(ui, last_section);
            ui.add_space(4.0);
        }
        nav_button(ui, app, nav);
    }
}

fn nav_button(ui: &mut egui::Ui, app: &mut SweepLoomApp, nav: Nav) {
    let selected = app.nav == nav;
    let id = ui.id().with(("nav-item", nav.label()));
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let t = ui
        .ctx()
        .animate_bool_with_time(ui.id().with(nav.label()), selected, 0.14);
    let h = ui
        .ctx()
        .animate_bool_with_time(id.with("hover"), hovered, 0.1);
    let (hover_fill, selected_fill, icon, label) =
        paint::nav_paint(ui.visuals().dark_mode, selected);
    let fill = theme::lerp(
        theme::lerp(Color32::TRANSPARENT, hover_fill, h),
        selected_fill,
        t,
    );
    let inner = egui::Frame::new()
        .fill(fill)
        .corner_radius(6)
        .inner_margin(Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                icons::show(ui, nav.glyph(), 15.0, icon);
                let mut text = RichText::new(nav.label()).size(13.5).color(label);
                if selected {
                    text = text.strong();
                }
                ui.add(egui::Label::new(text).selectable(false));
            });
        });
    let response = widgets::pointer(ui.interact(inner.response.rect, id, egui::Sense::click()));
    paint::nav_mark(ui, response.rect, t);
    if response.clicked() {
        app.nav = nav;
    }
}

fn draw_page(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    match app.nav {
        Nav::Overview => screens::ui_overview(app, ui),
        Nav::Sessions => screens::ui_sessions(app, ui),
        Nav::History => screens::ui_history(app, ui),
        Nav::Cleanup | Nav::Projects => crate::native_cleanup::ui(app, ui),
        Nav::Explorer => screens::ui_storage(app, ui),
        Nav::Browser => screens::ui_browser(app, ui),
        Nav::Network => screens::ui_network(app, ui),
        Nav::Advisories => screens::ui_advisories(app, ui),
        Nav::Ai => screens::ui_ai(app, ui),
        Nav::Vault => screens::ui_vault(app, ui),
        Nav::Settings => screens::ui_settings(app, ui),
    }
}

const MIN_W: f32 = 880.0;
const MIN_H: f32 = 600.0;

fn restore_if_tiny(ctx: &egui::Context) {
    let size = ctx.input(|input| input.viewport_rect().size());
    if !too_small(size.x, size.y) {
        return;
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1360.0, 860.0)));
}

fn too_small(width: f32, height: f32) -> bool {
    width < MIN_W || height < MIN_H
}

#[cfg(test)]
mod tests {
    #[test]
    fn persisted_icon_size_must_reset() {
        assert!(super::too_small(64.0, 64.0));
        assert!(!super::too_small(880.0, 600.0));
        assert!(!super::too_small(1360.0, 860.0));
    }
}
