//! Catalog and system locations, measured with full metadata walks.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use sweeploom_storage::directory_disk_usage;

use crate::catalog::{Policy, RULES, Section};
use crate::space::{SpaceGroup, SpaceItem, SpaceItemKind, SpaceOptions, SpaceSection, group, past};

/// Locations outside the catalog that still explain a full disk.
const SYSTEM: &[(&str, &str)] = &[
    (
        "iOS Simulator devices",
        "Library/Developer/CoreSimulator/Devices",
    ),
    ("Simulator caches", "Library/Developer/CoreSimulator/Caches"),
    (
        "Docker Desktop disk",
        "Library/Containers/com.docker.docker/Data/vms",
    ),
    ("Downloads", "Downloads"),
    ("Trash", ".Trash"),
];

/// Simulators, virtual machine disks, Downloads and the Trash. Inspect-only.
pub(crate) fn system_group(home: &Path, options: &SpaceOptions) -> Option<SpaceGroup> {
    let mut items = Vec::new();
    for (title, relative) in SYSTEM {
        if past(options.deadline) {
            break;
        }
        if let Some((bytes, partial)) = measure(home, relative) {
            items.push(SpaceItem {
                title: (*title).to_owned(),
                path: home.join(relative),
                bytes,
                kind: SpaceItemKind::Inspect,
                partial,
            });
        }
    }
    (!items.is_empty()).then(|| {
        group(
            "system".to_owned(),
            "Simulators, disks and Trash".to_owned(),
            SpaceSection::System,
            items,
            options,
        )
    })
}

/// One group per catalog section; rules sharing a label become one item.
pub(crate) fn catalog_groups(home: &Path, options: &SpaceOptions) -> Vec<SpaceGroup> {
    let mut by_section: HashMap<Section, Vec<SpaceItem>> = HashMap::new();
    for rule in RULES {
        if past(options.deadline) {
            break;
        }
        let Some((bytes, partial)) = measure(home, rule.path) else {
            continue;
        };
        let items = by_section.entry(rule.section).or_default();
        if let Some(item) = items.iter_mut().find(|item| item.title == rule.label) {
            item.bytes = item.bytes.saturating_add(bytes);
            item.partial |= partial;
            continue;
        }
        items.push(SpaceItem {
            title: rule.label.to_owned(),
            path: home.join(rule.path),
            bytes,
            kind: match rule.policy {
                Policy::Cache => SpaceItemKind::Regenerable,
                Policy::Trash => SpaceItemKind::UserData,
                Policy::Inspect => SpaceItemKind::Inspect,
            },
            partial,
        });
    }
    [Section::Caches, Section::Data, Section::Models]
        .into_iter()
        .filter_map(|section| {
            let items = by_section.remove(&section)?;
            let section = SpaceSection::from_catalog(section);
            let title = match section {
                SpaceSection::Caches => "Developer caches",
                SpaceSection::Models => "AI models",
                _ => "Archives, logs and toolchains",
            };
            Some(group(
                section.id().to_owned(),
                title.to_owned(),
                section,
                items,
                options,
            ))
        })
        .collect()
}

/// Allocated bytes of `home/relative` and whether the walk was partial.
/// Absent paths, symlinks and paths escaping `home` are not measured.
pub(crate) fn measure(home: &Path, relative: &str) -> Option<(u64, bool)> {
    let path = home.join(relative);
    if !inside_home(home, &path) {
        return None;
    }
    let meta = fs::symlink_metadata(&path).ok()?;
    if meta.is_dir() {
        let usage = directory_disk_usage(&path).ok()?;
        Some((usage.bytes, !usage.complete))
    } else if meta.is_file() {
        Some((allocated(&meta), false))
    } else {
        None
    }
}

fn inside_home(home: &Path, path: &Path) -> bool {
    if path == home || !path.starts_with(home) {
        return false;
    }
    let mut current = Some(path);
    while let Some(part) = current {
        if part == home {
            return true;
        }
        if fs::symlink_metadata(part).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return false;
        }
        current = part.parent();
    }
    false
}

#[cfg(unix)]
fn allocated(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.blocks().saturating_mul(512)
}

#[cfg(not(unix))]
fn allocated(meta: &fs::Metadata) -> u64 {
    meta.len()
}
