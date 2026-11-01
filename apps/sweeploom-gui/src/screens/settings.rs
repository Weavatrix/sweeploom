//! Local-only settings. Telemetry stays off.

use eframe::egui::{self, RichText};

use crate::app::SweepLoomApp;
use crate::autostart;
use crate::prefs::{PowerMode, SCALE_CHOICES, ThemeMode};
use crate::tray;
use crate::widgets::{self, page_title};

#[path = "settings_marks.rs"]
mod marks;

pub fn ui_settings(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    page_title(ui, "Settings", "Local-only. Telemetry stays off.");
    crate::folder_access_ui::settings(app, ui);
    if ui.available_width() < 920.0 {
        stack(app, ui);
        return;
    }
    let gap = 16.0;
    let column = (ui.available_width() - gap) * 0.5;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.vertical(|ui| {
            ui.set_width(column);
            appearance(app, ui);
            power(app, ui);
        });
        ui.vertical(|ui| {
            ui.set_width(column);
            background(app, ui);
            about(app, ui);
            super::settings_about::edition(ui);
        });
    });
}

fn stack(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    appearance(app, ui);
    power(app, ui);
    background(app, ui);
    about(app, ui);
    super::settings_about::edition(ui);
}

fn pane(
    ui: &mut egui::Ui,
    icon: &'static [u8],
    id: &str,
    title: &str,
    hint: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    widgets::card_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            crate::brand::paint_png(ui, id, icon, 40.0);
            let rest = (ui.available_width() - 12.0).max(40.0);
            ui.vertical(|ui| {
                ui.set_width(rest);
                ui.label(RichText::new(title).size(16.0).strong());
                if !hint.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(hint)
                                .size(12.5)
                                .color(crate::theme::muted(ui)),
                        )
                        .wrap(),
                    );
                }
            });
        });
        ui.add_space(crate::theme::MD);
        add_contents(ui);
    });
    ui.add_space(crate::theme::MD);
}

fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(
        RichText::new(label)
            .size(13.0)
            .color(crate::theme::muted(ui)),
    );
    ui.add_space(4.0);
    add(ui);
    ui.add_space(crate::theme::SM);
}

fn appearance(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    pane(
        ui,
        marks::APPEARANCE,
        "settings-appearance",
        "Appearance",
        "Theme and size apply immediately and are stored in prefs.json.",
        |ui| {
            field(ui, "Theme", |ui| {
                let mut mode = app.prefs.theme;
                if widgets::segmented_wrap(
                    ui,
                    &mut mode,
                    &[
                        (ThemeMode::Auto, "Auto"),
                        (ThemeMode::Dark, "Dark"),
                        (ThemeMode::Light, "Light"),
                        (ThemeMode::Cyberpunk, "Cyberpunk"),
                    ],
                ) {
                    app.prefs.theme = mode;
                    app.persist_prefs();
                }
            });
            field(ui, "Interface size", |ui| {
                let mut scale = SCALE_CHOICES
                    .iter()
                    .position(|(_, scale)| (app.prefs.ui_scale - *scale).abs() < 0.01)
                    .unwrap_or(usize::MAX);
                let options: Vec<(usize, &str)> = SCALE_CHOICES
                    .iter()
                    .enumerate()
                    .map(|(index, (label, _))| (index, *label))
                    .collect();
                if widgets::segmented_wrap(ui, &mut scale, &options)
                    && let Some((_, value)) = SCALE_CHOICES.get(scale)
                {
                    app.prefs.ui_scale = *value;
                    app.persist_prefs();
                }
            });
        },
    );
}

fn power(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    pane(
        ui,
        marks::POWER,
        "settings-power",
        "Power",
        "Caps how often SweepLoom samples the machine and walks project folders.",
        |ui| {
            field(ui, "Limit", |ui| {
                let mut mode = app.prefs.power;
                if widgets::segmented_wrap(
                    ui,
                    &mut mode,
                    &[
                        (PowerMode::Low, "Low"),
                        (PowerMode::Balanced, "Balanced"),
                        (PowerMode::High, "High"),
                    ],
                ) {
                    app.prefs.power = mode;
                    app.persist_prefs();
                }
            });
            ui.add_space(crate::theme::SM);
            widgets::caption(ui, app.prefs.power.summary());
        },
    );
}

fn background(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    pane(
        ui,
        marks::TRAY,
        "settings-tray",
        "Background",
        "Quiet tray watch: no UI, no network scan, process tables dropped until you open the window.",
        |ui| {
            if !tray::is_supported() {
                ui.label("Tray is available on Windows and macOS. Closing the window quits.");
                return;
            }
            let mut tray_on = app.prefs.tray_enabled;
            if widgets::check_label(
                ui,
                &mut tray_on,
                "Keep running in the tray when the window closes",
            )
            .changed()
            {
                app.prefs.tray_enabled = tray_on;
                app.sync_tray();
                app.persist_prefs();
                if !tray_on {
                    app.leave_background(ui.ctx());
                }
            }
            if app.prefs.tray_enabled && app.tray.is_none() {
                ui.label("Tray icon could not be created. Closing the window will still quit.");
            }
            ui.add_space(6.0);
            if autostart::is_supported() {
                let mut auto = autostart::is_enabled();
                if widgets::check_label(ui, &mut auto, "Start SweepLoom in the tray when I sign in")
                    .changed()
                    && let Err(error) = autostart::set_enabled(auto)
                {
                    app.action_message = Some(error);
                }
            } else if crate::edition::STORE {
                widgets::caption(
                    ui,
                    "To open SweepLoom when you sign in, add it in System Settings → General → Login Items.",
                );
            } else {
                widgets::caption(
                    ui,
                    "Sign-in autostart is available on Windows. Launch with --tray to start hidden.",
                );
            }
        },
    );
}

fn about(app: &SweepLoomApp, ui: &mut egui::Ui) {
    pane(ui, marks::ABOUT, "settings-about", "About", "", |ui| {
        let line = |ui: &mut egui::Ui, key: &str, value: &str| {
            ui.horizontal(|ui| {
                ui.set_width(ui.available_width());
                ui.allocate_ui_with_layout(
                    egui::vec2(148.0, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(RichText::new(key).color(crate::theme::muted(ui)));
                    },
                );
                ui.add(egui::Label::new(value).truncate())
                    .on_hover_text(value);
            });
        };
        line(ui, "Version", env!("CARGO_PKG_VERSION"));
        line(ui, "Edition", crate::edition::label());
        line(ui, "Telemetry", "None");
        line(
            ui,
            "License",
            "MPL-2.0 (SweepLoom). Weavatrix crates remain MIT.",
        );
        let home = app.locations.home.display().to_string();
        line(ui, "Home", &home);
        let config = app.locations.app_config.display().to_string();
        line(ui, "Config", &config);
        if !crate::edition::STORE {
            if let Some(snapshot) = &app.snapshot {
                let count = snapshot.processes.len().to_string();
                line(ui, "Observed processes", &count);
            }
            line(ui, "Hidden launch", "sweeploom-gui --tray");
        }
        super::settings_about::links(ui);
    });
}
