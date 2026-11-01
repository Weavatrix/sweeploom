//! Live sockets. Byte totals stay blank where the OS does not provide them.

use sweeploom_core::{NetPeer, ProcessKey, ProcessSnapshot};

use crate::app::SweepLoomApp;
use crate::format::format_bytes;
use crate::sort::Sort;
use crate::widgets::{self, page_title};
use eframe::egui;

use super::network_detail::{self, After};

#[path = "network_table.rs"]
mod table;

struct Row {
    key: ProcessKey,
    name: String,
    pid: u32,
    icon: Option<std::path::PathBuf>,
    to: String,
    to_full: String,
    from: String,
    from_full: String,
    listen: String,
    listen_full: String,
    down: u64,
    up: u64,
    bytes: bool,
    cpu: f32,
    rss: u64,
}

pub fn ui_network(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    page_title(
        ui,
        "Network",
        "To is where the process connects. From is who connected to it. Select a row for every peer.",
    );
    let (bytes, rows) = match prepare(ui, app) {
        Ok(ready) => ready,
        Err(text) => {
            ui.spinner();
            ui.label(text);
            return;
        }
    };
    widgets::caption(
        ui,
        if bytes {
            "Down and Up are bytes observed since SweepLoom started watching. A hostname or the network name replaces a bare address."
        } else {
            "A hostname or the network name replaces a bare address. Byte totals are not available on this Mac."
        },
    );
    if rows.is_empty() {
        remember(ui, None);
        ui.label("No listening ports or open connections in the latest sample.");
        return;
    }
    let mut sort = sort_of(ui);
    let mut picked = picked_key(ui).filter(|key| rows.iter().any(|row| row.key == *key));
    table::draw(ui, &rows, &mut sort, &mut picked, bytes);
    ui.ctx().data_mut(|data| data.insert_temp(sort_id(), sort));
    if picked != picked_key(ui) {
        ui.ctx()
            .data_mut(|data| data.insert_temp(confirm_id(), false));
    }
    match picked {
        Some(key) => {
            let cleared = egui::ScrollArea::vertical()
                .id_salt("network-detail")
                .auto_shrink([false, true])
                .show(ui, |ui| network_detail::draw(app, ui, key) == After::Clear)
                .inner;
            if cleared {
                picked = None;
            }
        }
        None => {
            widgets::caption(
                ui,
                "Select a process to see its path, command, parent, and every socket.",
            );
        }
    }
    remember(ui, picked);
}

fn prepare(
    ui: &egui::Ui,
    app: &SweepLoomApp,
) -> Result<(bool, std::sync::Arc<Vec<Row>>), &'static str> {
    let Some(snapshot) = app.snapshot.as_ref() else {
        return Err("Waiting for the first process sample…");
    };
    if !snapshot
        .processes
        .iter()
        .any(|process| process.network.connections_available)
    {
        return Err("Reading sockets from the process table…");
    }
    let at = snapshot.captured_at;
    let count = snapshot.processes.len();
    if let Some(hit) = table::cached(ui, at, count) {
        return Ok(hit);
    }
    let bytes = snapshot
        .processes
        .iter()
        .any(|process| process.network.byte_rate_available);
    let rows = std::sync::Arc::new(collect(&snapshot.processes));
    table::store(ui, at, count, bytes, std::sync::Arc::clone(&rows));
    Ok((bytes, rows))
}

fn collect(processes: &[ProcessSnapshot]) -> Vec<Row> {
    processes
        .iter()
        .filter(|process| {
            process.network.connections_available
                && (!process.network.listening_ports.is_empty()
                    || !process.network.peers.is_empty()
                    || !process.network.remotes.is_empty()
                    || process.network.observed_rx_bytes + process.network.observed_tx_bytes > 0)
        })
        .map(|process| {
            let (to, to_full) = peer_cell(&process.network.peers, &process.network.remotes, false);
            let (from, from_full) = peer_cell(&process.network.peers, &[], true);
            let (listen, listen_full) = brief(
                process
                    .network
                    .listening_ports
                    .iter()
                    .map(|port| port.to_string())
                    .collect(),
                2,
            );
            Row {
                key: process.key,
                name: process.name.clone(),
                pid: process.pid,
                icon: crate::icon_path::for_process(process, processes),
                to,
                to_full,
                from,
                from_full,
                listen,
                listen_full,
                down: process.network.observed_rx_bytes,
                up: process.network.observed_tx_bytes,
                bytes: process.network.byte_rate_available,
                cpu: process.cpu_percent,
                rss: process.rss_bytes,
            }
        })
        .collect()
}

fn peer_cell(peers: &[NetPeer], fallback: &[String], inbound: bool) -> (String, String) {
    let full = if peers.is_empty() && !inbound {
        fallback.to_vec()
    } else {
        direction_lines(peers, inbound, true)
    };
    let short_src = if peers.is_empty() && !inbound {
        fallback.to_vec()
    } else {
        direction_lines(peers, inbound, false)
    };
    let (short, _) = brief(short_src, 2);
    let hover = if full.is_empty() {
        "—".to_owned()
    } else {
        full.join("\n")
    };
    (short, hover)
}

pub(super) fn direction_lines(peers: &[NetPeer], inbound: bool, with_address: bool) -> Vec<String> {
    let mut grouped: Vec<(NetPeer, usize)> = Vec::new();
    for peer in peers.iter().filter(|item| item.inbound == inbound) {
        if let Some(found) = grouped.iter_mut().find(|item| {
            item.0.host == peer.host && item.0.address == peer.address && item.0.port == peer.port
        }) {
            found.1 += 1;
        } else {
            grouped.push((peer.clone(), 1));
        }
    }
    grouped
        .into_iter()
        .map(|(peer, count)| peer_text(&peer, count, with_address))
        .collect()
}

fn peer_text(peer: &NetPeer, count: usize, with_address: bool) -> String {
    let host = bracket_ip(&peer.host);
    let who = if with_address && peer.host != peer.address {
        format!("{host} · {}", bracket_ip(&peer.address))
    } else {
        host
    };
    let service = service(peer.port)
        .map(|name| format!(" · {name}"))
        .unwrap_or_default();
    let times = if count > 1 {
        format!(" ×{count}")
    } else {
        String::new()
    };
    if peer.inbound {
        format!("{who} on :{}{service}{times}", peer.port)
    } else {
        format!("{who}:{}{service}{times}", peer.port)
    }
}

fn bracket_ip(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    }
}

fn service(port: u16) -> Option<&'static str> {
    match port {
        80 => Some("HTTP"),
        443 => Some("HTTPS"),
        22 => Some("SSH"),
        53 => Some("DNS"),
        5223 => Some("Apple push"),
        5228 => Some("Google"),
        _ => None,
    }
}

/// Cell text, then the full list for the hover (one entry per line).
fn brief(values: Vec<String>, show: usize) -> (String, String) {
    if values.is_empty() {
        return ("—".to_owned(), "—".to_owned());
    }
    let full = values.join("\n");
    let short = if values.len() <= show {
        values.join(", ")
    } else {
        format!("{}, +{}", values[..show].join(", "), values.len() - show)
    };
    (short, full)
}

pub(super) fn traffic(known: bool, bytes: u64) -> String {
    if known {
        format_bytes(bytes)
    } else {
        "—".to_owned()
    }
}

fn sort_of(ui: &egui::Ui) -> Sort {
    ui.ctx()
        .data(|data| data.get_temp(sort_id()))
        .unwrap_or_else(Sort::size_desc)
}

fn picked_key(ui: &egui::Ui) -> Option<ProcessKey> {
    ui.ctx().data(|data| data.get_temp(pick_id()))
}

fn remember(ui: &egui::Ui, picked: Option<ProcessKey>) {
    ui.ctx().data_mut(|data| match picked {
        Some(key) => data.insert_temp(pick_id(), key),
        None => data.remove::<ProcessKey>(pick_id()),
    });
}

fn sort_id() -> egui::Id {
    egui::Id::new("sweeploom-network-sort")
}

pub(super) fn pick_id() -> egui::Id {
    egui::Id::new("sweeploom-network-pick")
}

pub(super) fn confirm_id() -> egui::Id {
    egui::Id::new("sweeploom-network-confirm")
}
