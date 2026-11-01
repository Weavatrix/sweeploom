//! Disk map for a finished Explorer scan.
//!
//! Two rings. Click a folder to open it. Free space is drawn only when the
//! scan root is that volume and the scanned bytes fit in what macOS reports.

use std::path::{Path, PathBuf};

use eframe::egui;
use sweeploom_storage::DirectoryNode;

use super::disk_map_geom::{self as geom};
use super::disk_map_paint;
use crate::format::format_bytes;

/// Volume totals from macOS, in bytes. `available` is what the OS still calls free.
#[derive(Clone, Copy)]
pub struct Volume {
    pub total: u64,
    pub available: u64,
}

/// List / Map switch. True when the map is showing.
pub fn toggle(ui: &mut egui::Ui) -> bool {
    let id = egui::Id::new("sweeploom-disk-map");
    let mut on = ui.data(|data| data.get_temp::<bool>(id).unwrap_or(false));
    ui.horizontal(|ui| {
        if ui.selectable_label(!on, "List").clicked() {
            on = false;
        }
        if ui.selectable_label(on, "Map").clicked() {
            on = true;
        }
        ui.label(
            egui::RichText::new("Map uses the last scan. It does not walk the disk again.")
                .size(12.0)
                .color(crate::theme::muted(ui)),
        );
    });
    ui.data_mut(|data| data.insert_temp(id, on));
    on
}

/// Volume whose mount is exactly `root`.
#[must_use]
pub fn volume_of(root: &Path, volumes: &[(PathBuf, u64, u64)]) -> Option<Volume> {
    let (_, total, available) = volumes.iter().find(|(mount, _, _)| mount == root)?;
    (*total > 0).then_some(Volume {
        total: *total,
        available: *available,
    })
}

/// Sets the scan root. The walk starts only when Scan is pressed.
pub fn pick(ui: &mut egui::Ui, volumes: &[(PathBuf, u64, u64)], scan_root: &str) -> Option<String> {
    let mut chosen = None;
    let current = Path::new(scan_root);
    ui.horizontal_wrapped(|ui| {
        for (mount, total, free) in listed(volumes) {
            let label = format!("{} · {} free", volume_name(mount), format_bytes(*free));
            let tip = format!(
                "{} · {} total. Sets the scan root. Press Scan to walk it.",
                mount.display(),
                format_bytes(*total)
            );
            if ui
                .selectable_label(current == mount.as_path(), label)
                .on_hover_text(tip)
                .clicked()
            {
                chosen = Some(mount.display().to_string());
            }
        }
    });
    chosen
}

/// Sunburst of `root`. `volume` adds Free when the scan is that whole volume.
pub fn show(ui: &mut egui::Ui, root: &DirectoryNode, volume: Option<Volume>) {
    let zoom_id = egui::Id::new("sweeploom-disk-zoom");
    let mut zoom: Option<PathBuf> = ui.data(|data| data.get_temp(zoom_id));
    if zoom
        .as_deref()
        .is_some_and(|path| geom::find(root, path).is_none())
    {
        zoom = None;
    }
    let node = zoom
        .as_deref()
        .and_then(|path| geom::find(root, path))
        .unwrap_or(root);
    if node.path != root.path && crumb(ui, &node.path) {
        zoom = None;
    }
    let node = zoom
        .as_deref()
        .and_then(|path| geom::find(root, path))
        .unwrap_or(root);
    let built = geom::build(node, volume.map(|item| (item.total, item.available)));
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(
            ui.available_width(),
            ui.available_height().clamp(280.0, 560.0),
        ),
        egui::Sense::click(),
    );
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.46;
    let hit = disk_map_paint::draw(ui, &response, center, radius, node, &built, volume);
    if let Some(path) = hit.as_ref().and_then(|item| item.open.clone()) {
        zoom = Some(path);
    }
    match &zoom {
        Some(path) => ui.data_mut(|data| data.insert_temp(zoom_id, path.clone())),
        None => {
            ui.data_mut(|data| data.remove::<PathBuf>(zoom_id));
        }
    }
    let caption = hit
        .as_ref()
        .map(|item| item.caption.clone())
        .unwrap_or_else(|| {
            format!(
                "{} · {}",
                geom::label(&node.path),
                format_bytes(node.disk_bytes())
            )
        });
    ui.label(caption);
    volume_note(ui, volume, built.mixed);
}

fn crumb(ui: &mut egui::Ui, path: &Path) -> bool {
    let mut up = false;
    ui.horizontal(|ui| {
        if ui.button("All").clicked() {
            up = true;
        }
        ui.label(path.display().to_string());
    });
    up
}

fn volume_note(ui: &mut egui::Ui, volume: Option<Volume>, mixed: bool) {
    let Some(volume) = volume else {
        return;
    };
    let line = format!(
        "macOS reports {} free of {}.",
        format_bytes(volume.available),
        format_bytes(volume.total)
    );
    ui.label(
        egui::RichText::new(line)
            .size(12.0)
            .color(crate::theme::muted(ui)),
    );
    if !mixed {
        ui.label(
            egui::RichText::new(
                "The ring is this folder. Free space stays in that sentence because it does not fit the scan.",
            )
            .size(12.0)
            .color(crate::theme::muted(ui)),
        );
    }
}

fn listed(volumes: &[(PathBuf, u64, u64)]) -> Vec<&(PathBuf, u64, u64)> {
    let mut rows: Vec<_> = volumes
        .iter()
        .filter(|(mount, total, _)| *total > 0 && !system_volume(mount))
        .collect();
    rows.sort_by_key(|(mount, _, _)| volume_rank(mount));
    rows
}

fn system_volume(mount: &Path) -> bool {
    mount.starts_with("/System/Volumes") && mount != Path::new("/System/Volumes/Data")
}

fn volume_rank(mount: &Path) -> u8 {
    if mount == Path::new("/System/Volumes/Data") {
        0
    } else if mount == Path::new("/") {
        1
    } else {
        2
    }
}

fn volume_name(mount: &Path) -> String {
    if mount == Path::new("/System/Volumes/Data") {
        "This Mac".to_owned()
    } else if mount == Path::new("/") {
        "System".to_owned()
    } else {
        mount
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Volume")
            .to_owned()
    }
}
