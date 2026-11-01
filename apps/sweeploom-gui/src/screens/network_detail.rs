//! Selected network process: sockets, path, command, and stop.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sweeploom_core::{ProcessKey, ProcessSafetyClass, ProcessSnapshot};

use crate::app::SweepLoomApp;
use crate::widgets::{self, pointer};
use eframe::egui::{self, RichText};

/// What the Network screen should do with the current selection.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum After {
    /// Keep the selected process.
    Keep,
    /// The process left, or the user stopped it.
    Clear,
}

pub(super) fn draw(app: &mut SweepLoomApp, ui: &mut egui::Ui, key: ProcessKey) -> After {
    let Some(process) = app
        .snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.processes.iter().find(|item| item.key == key))
        .cloned()
    else {
        return After::Clear;
    };
    let parent = parent_label(app, &process);
    ui.add_space(8.0);
    let mut clear = false;
    widgets::panel(ui, &format!("{} · {}", process.name, process.pid), |ui| {
        socket_block(ui, &process);
        fact_grid(ui, &parent, &process);
        clear = stop_bar(app, ui, &process);
        command_block(ui, &process);
    });
    if clear { After::Clear } else { After::Keep }
}

fn socket_block(ui: &mut egui::Ui, process: &ProcessSnapshot) {
    let net = &process.network;
    if !net.connections_available {
        widgets::caption(ui, "Sockets are still being read.");
        return;
    }
    let to = joined_peers(&net.peers, &net.remotes, false);
    let from = joined_peers(&net.peers, &[], true);
    let listen = joined(net.listening_ports.iter().map(|port| port.to_string()));
    stacked(ui, "To", &to);
    stacked(ui, "From", &from);
    stacked(ui, "Listen", &listen);
    let links = joined(net.links.iter().cloned());
    if links != "—" {
        stacked(ui, "Link", &links);
    }
    let copied = if links == "—" {
        format!("To\n{to}\nFrom\n{from}")
    } else {
        format!("To\n{to}\nFrom\n{from}\nLink\n{links}")
    };
    if (to != "—" || from != "—" || links != "—") && pointer(ui.button("Copy peers")).clicked()
    {
        ui.ctx().copy_text(copied);
    }
    ui.add_space(4.0);
}

fn joined_peers(peers: &[sweeploom_core::NetPeer], fallback: &[String], inbound: bool) -> String {
    let lines = if peers.is_empty() && !inbound {
        fallback.to_vec()
    } else {
        super::network::direction_lines(peers, inbound, true)
    };
    if lines.is_empty() {
        "—".to_owned()
    } else {
        lines.join("\n")
    }
}

fn stacked(ui: &mut egui::Ui, name: &str, value: &str) {
    field_name(ui, name);
    ui.add(egui::Label::new(value).wrap());
    ui.add_space(2.0);
}

fn fact_grid(ui: &mut egui::Ui, parent: &str, process: &ProcessSnapshot) {
    let cores = crate::widgets::logical_cores(ui.ctx());
    let cpu = crate::format::cpu_percent_label(process.cpu_percent, cores);
    let net = &process.network;
    let down = super::network::traffic(net.byte_rate_available, net.observed_rx_bytes);
    let up = super::network::traffic(net.byte_rate_available, net.observed_tx_bytes);
    let memory = crate::format::format_bytes(process.rss_bytes);
    let started = started_of(process);
    let running = runtime_of(process.runtime);
    let width = (ui.available_width() - 148.0).max(180.0);
    egui::Grid::new("network-detail-facts")
        .num_columns(2)
        .spacing([18.0, 6.0])
        .min_col_width(88.0)
        .max_col_width(width)
        .show(ui, |ui| {
            labeled(ui, "Role", role_of(process.safety_class));
            labeled(ui, "Parent", parent);
            labeled(ui, "Started", &started);
            labeled(ui, "Running", &running);
            labeled(ui, "Memory", &memory);
            labeled(ui, "CPU", &cpu);
            labeled(ui, "Down", &down);
            labeled(ui, "Up", &up);
            labeled(ui, "Executable", &path_of(process.exe.as_deref()));
            labeled(ui, "Directory", &path_of(process.cwd.as_deref()));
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

fn stop_bar(app: &mut SweepLoomApp, ui: &mut egui::Ui, process: &ProcessSnapshot) -> bool {
    ui.add_space(8.0);
    if !stoppable(process) {
        widgets::caption(ui, "System services stay running.");
        return false;
    }
    let confirm = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(super::network::confirm_id()))
        .unwrap_or(false);
    if !confirm {
        if widgets::danger_button(ui, "Stop process", true).clicked() {
            ui.ctx()
                .data_mut(|data| data.insert_temp(super::network::confirm_id(), true));
        }
        return false;
    }
    ui.label(format!(
        "Stop {} ({})? It can quit without saving.",
        process.name, process.pid
    ));
    let mut stopped = false;
    ui.horizontal(|ui| {
        if pointer(ui.button("Cancel")).clicked() {
            ui.ctx()
                .data_mut(|data| data.insert_temp(super::network::confirm_id(), false));
        }
        if widgets::danger_button(ui, "Stop", true).clicked() {
            super::session_actions::apply_stop(app, &[process.key], false);
            ui.ctx()
                .data_mut(|data| data.insert_temp(super::network::confirm_id(), false));
            stopped = true;
        }
    });
    stopped
}

fn stoppable(process: &ProcessSnapshot) -> bool {
    process.key.started_at_unix_ms != 0
        && !matches!(
            process.safety_class,
            ProcessSafetyClass::SystemCritical | ProcessSafetyClass::SystemService
        )
}

fn role_of(class: ProcessSafetyClass) -> &'static str {
    match class {
        ProcessSafetyClass::SystemCritical => "System critical",
        ProcessSafetyClass::SystemService => "System service",
        ProcessSafetyClass::UserApp => "App",
        ProcessSafetyClass::DeveloperTool => "Developer tool",
        ProcessSafetyClass::DevServer => "Dev server",
        ProcessSafetyClass::Agent => "Agent",
        ProcessSafetyClass::Helper | ProcessSafetyClass::OrphanCandidate => "Helper",
        ProcessSafetyClass::Unknown => "Process",
    }
}

fn labeled(ui: &mut egui::Ui, name: &str, value: &str) {
    field_name(ui, name);
    ui.add(egui::Label::new(value).wrap());
    ui.end_row();
}

fn field_name(ui: &mut egui::Ui, name: &str) {
    ui.label(
        RichText::new(name)
            .size(12.5)
            .color(crate::theme::muted(ui)),
    );
}

fn joined(values: impl Iterator<Item = String>) -> String {
    let items: Vec<String> = values.collect();
    if items.is_empty() {
        "—".to_owned()
    } else {
        items.join("\n")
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
