//! Selected browser process: page address, sockets, and close.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sweeploom_browser::process_caption;
use sweeploom_core::{ProcessSnapshot, browser_identity};

use crate::app::SweepLoomApp;
use crate::widgets::{self, pointer};
use eframe::egui::{self, RichText};

pub(super) fn draw(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    let Some(key) = app.browser.selected_tab else {
        widgets::caption(
            ui,
            "Select a process to see its address, sockets, and close.",
        );
        return;
    };
    let Some(process) = app
        .snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.processes.iter().find(|item| item.key == key))
        .cloned()
    else {
        app.browser.selected_tab = None;
        app.browser.confirm_tab = false;
        return;
    };
    let parent = parent_label(app, &process);
    ui.add_space(8.0);
    let heading = heading_of(&process);
    widgets::panel(ui, &heading, |ui| {
        page_block(ui, &process);
        socket_block(ui, &process);
        fact_grid(ui, &parent, &process);
        command_block(ui, &process);
        super::browser_tab_close::bar(app, ui, &process);
    });
}

pub(super) fn page_url(command: &[String]) -> Option<String> {
    command.iter().find_map(|part| page_token(part.trim()))
}

fn page_token(value: &str) -> Option<String> {
    let value = value
        .strip_prefix("--url=")
        .or_else(|| value.strip_prefix("--app="))
        .unwrap_or(value);
    let lower = value.to_ascii_lowercase();
    if lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("chrome-extension://")
    {
        Some(value.to_owned())
    } else {
        None
    }
}

fn heading_of(process: &ProcessSnapshot) -> String {
    let family = browser_identity(process)
        .map(|item| item.family)
        .unwrap_or("Browser");
    format!(
        "{family} · {} · {}",
        process_caption(&process.command),
        process.pid
    )
}

fn page_block(ui: &mut egui::Ui, process: &ProcessSnapshot) {
    match page_url(&process.command) {
        Some(url) => {
            ui.label(
                RichText::new("Page")
                    .size(12.5)
                    .color(crate::theme::muted(ui)),
            );
            ui.add(egui::Label::new(RichText::new(&url).color(link_color(ui))).wrap());
            if pointer(ui.button("Copy link")).clicked() {
                ui.ctx().copy_text(url);
            }
        }
        None => {
            widgets::caption(
                ui,
                "The page address stays inside the browser. Connections below are hosts this process is talking to, not the page.",
            );
        }
    }
    ui.add_space(4.0);
}

fn socket_block(ui: &mut egui::Ui, process: &ProcessSnapshot) {
    let net = &process.network;
    if !net.connections_available {
        widgets::caption(ui, "Sockets are still being read.");
        return;
    }
    egui::Grid::new("browser-tab-sockets")
        .num_columns(2)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            labeled(
                ui,
                "Listen",
                &joined(net.listening_ports.iter().map(|port| port.to_string())),
            );
            labeled(ui, "Remote", &joined(net.remotes.iter().cloned()));
        });
}

fn fact_grid(ui: &mut egui::Ui, parent: &str, process: &ProcessSnapshot) {
    let cores = crate::widgets::logical_cores(ui.ctx());
    let cpu = crate::format::cpu_percent_label(process.cpu_percent, cores);
    egui::Grid::new("browser-tab-facts")
        .num_columns(2)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            labeled(ui, "Executable", &path_of(process.exe.as_deref()));
            labeled(ui, "Directory", &path_of(process.cwd.as_deref()));
            labeled(ui, "Parent", parent);
            labeled(ui, "Started", &started_of(process));
            labeled(ui, "Running", &runtime_of(process.runtime));
            labeled(
                ui,
                "Memory",
                &crate::format::format_bytes(process.rss_bytes),
            );
            labeled(ui, "CPU", &cpu);
        });
}

fn command_block(ui: &mut egui::Ui, process: &ProcessSnapshot) {
    if process.command.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(
        RichText::new("Command")
            .size(12.5)
            .color(crate::theme::muted(ui)),
    );
    ui.add(egui::Label::new(process.command.join(" ")).wrap());
}

fn labeled(ui: &mut egui::Ui, name: &str, value: &str) {
    ui.label(
        RichText::new(name)
            .size(12.5)
            .color(crate::theme::muted(ui)),
    );
    ui.add(egui::Label::new(value).wrap());
    ui.end_row();
}

fn joined(values: impl Iterator<Item = String>) -> String {
    let items: Vec<String> = values.collect();
    if items.is_empty() {
        "—".to_owned()
    } else {
        items.join(", ")
    }
}

fn parent_label(app: &SweepLoomApp, process: &ProcessSnapshot) -> String {
    let Some(key) = process.parent else {
        return "—".to_owned();
    };
    app.snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.processes.iter().find(|item| item.key == key))
        .map_or_else(
            || format!("pid {}", key.pid),
            |parent| format!("{} · {}", parent.name, parent.pid),
        )
}

fn path_of(path: Option<&Path>) -> String {
    path.map(|item| item.display().to_string())
        .unwrap_or_else(|| "—".to_owned())
}

fn started_of(process: &ProcessSnapshot) -> String {
    let Some(started) = process.started_at.or_else(|| process.key.started_at()) else {
        return "Unknown".to_owned();
    };
    let Ok(at) = started.duration_since(UNIX_EPOCH) else {
        return "Unknown".to_owned();
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or(0);
    crate::format::ago(
        u64::try_from(now).unwrap_or(0),
        u64::try_from(at.as_millis()).unwrap_or(0),
    )
}

fn runtime_of(runtime: Duration) -> String {
    let secs = runtime.as_secs();
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min", secs / 60),
        _ => format!("{} h {} min", secs / 3600, (secs % 3600) / 60),
    }
}

fn link_color(ui: &egui::Ui) -> egui::Color32 {
    if ui.visuals().dark_mode {
        crate::theme::accent_soft()
    } else {
        egui::Color32::from_rgb(133, 86, 15)
    }
}

#[cfg(test)]
mod tests {
    use super::page_url;

    #[test]
    fn page_url_reads_http_and_extension() {
        let command = [
            "chrome".to_owned(),
            "--url=https://example.com/a".to_owned(),
            "chrome-extension://abcdefghijklmnopabcdefghijklmnop/page.html".to_owned(),
        ];
        assert_eq!(page_url(&command).as_deref(), Some("https://example.com/a"));
        assert_eq!(
            page_url(&command[2..]).as_deref(),
            Some("chrome-extension://abcdefghijklmnopabcdefghijklmnop/page.html")
        );
        assert!(page_url(&["chrome".into(), "--type=renderer".into()]).is_none());
    }
}
