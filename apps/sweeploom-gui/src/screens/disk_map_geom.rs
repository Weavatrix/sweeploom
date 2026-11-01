//! Angle math for the disk map. Weights come from the finished scan tree.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::{Path, PathBuf};

use sweeploom_storage::DirectoryNode;

pub(super) struct Slice {
    pub path: Option<PathBuf>,
    pub name: String,
    pub bytes: u64,
    pub start: f32,
    pub end: f32,
    pub kind: Kind,
    pub tone: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Folder,
    Files,
    Other,
    Free,
    Unread,
}

pub(super) struct Rings {
    pub inner: Vec<Slice>,
    pub outer: Vec<Slice>,
    pub mixed: bool,
}

pub(super) fn build(node: &DirectoryNode, volume: Option<(u64, u64)>) -> Rings {
    let scanned = node.disk_bytes();
    let (folder_sweep, mixed) = volume_sweep(scanned, volume);
    let start = -FRAC_PI_2;
    let mut inner = parts(node, 14, start, folder_sweep, 0, 0);
    if mixed {
        push_volume(&mut inner, scanned, volume, start + folder_sweep);
    }
    let mut outer = Vec::new();
    for slice in &inner {
        if slice.kind != Kind::Folder {
            continue;
        }
        let Some(path) = slice.path.as_deref() else {
            continue;
        };
        let Some(child) = direct(node, path) else {
            continue;
        };
        let sweep = slice.end - slice.start;
        outer.extend(parts(
            child,
            8,
            slice.start,
            sweep,
            slice.tone.wrapping_add(3),
            slice.tone,
        ));
    }
    Rings {
        inner,
        outer,
        mixed,
    }
}

pub(super) fn find<'a>(node: &'a DirectoryNode, path: &Path) -> Option<&'a DirectoryNode> {
    if node.path == path {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, path))
}

fn direct<'a>(node: &'a DirectoryNode, path: &Path) -> Option<&'a DirectoryNode> {
    node.children.iter().find(|child| child.path == path)
}

fn volume_sweep(scanned: u64, volume: Option<(u64, u64)>) -> (f32, bool) {
    let Some((total, available)) = volume else {
        return (TAU, false);
    };
    if total == 0 || available > total || scanned.saturating_add(available) > total {
        return (TAU, false);
    }
    ((scanned as f32 / total as f32) * TAU, true)
}

fn push_volume(rows: &mut Vec<Slice>, scanned: u64, volume: Option<(u64, u64)>, mut cursor: f32) {
    let Some((total, available)) = volume else {
        return;
    };
    let unread = total.saturating_sub(available).saturating_sub(scanned);
    if unread > 0 {
        let sweep = (unread as f32 / total as f32) * TAU;
        rows.push(plain("Not read", unread, cursor, sweep, Kind::Unread));
        cursor += sweep;
    }
    let sweep = (available as f32 / total as f32) * TAU;
    rows.push(plain("Free", available, cursor, sweep, Kind::Free));
}

fn parts(
    node: &DirectoryNode,
    cap: usize,
    start: f32,
    sweep: f32,
    tone_at: usize,
    files_tone: usize,
) -> Vec<Slice> {
    if sweep <= f32::EPSILON || node.disk_bytes() == 0 {
        return Vec::new();
    }
    let bytes: Vec<u64> = node
        .children
        .iter()
        .map(DirectoryNode::disk_bytes)
        .collect();
    let (keep, other, files) = split(&bytes, node.disk_bytes(), cap);
    let mut rows = Vec::new();
    for (offset, child) in node
        .children
        .iter()
        .filter(|child| child.disk_bytes() > 0)
        .take(keep)
        .enumerate()
    {
        rows.push(Slice {
            path: Some(child.path.clone()),
            name: label(&child.path).to_owned(),
            bytes: child.disk_bytes(),
            start: 0.0,
            end: 0.0,
            kind: Kind::Folder,
            tone: tone_at.wrapping_add(offset),
        });
    }
    if other > 0 {
        rows.push(plain("Other", other, 0.0, 0.0, Kind::Other));
    }
    if files > 0 {
        let mut slice = plain("Files", files, 0.0, 0.0, Kind::Files);
        slice.tone = files_tone;
        rows.push(slice);
    }
    place(&mut rows, start, sweep);
    rows
}

fn plain(name: &str, bytes: u64, start: f32, sweep: f32, kind: Kind) -> Slice {
    Slice {
        path: None,
        name: name.to_owned(),
        bytes,
        start,
        end: start + sweep,
        kind,
        tone: 0,
    }
}

fn place(rows: &mut [Slice], start: f32, sweep: f32) {
    let weights: Vec<u64> = rows.iter().map(|row| row.bytes).collect();
    for (row, (from, to)) in rows.iter_mut().zip(arcs(&weights, start, sweep)) {
        row.start = from;
        row.end = to;
    }
}

pub(super) fn label(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("disk")
}

/// How many child folders stay visible, plus bytes rolled into Other and loose Files.
pub(super) fn split(child_bytes: &[u64], total: u64, cap: usize) -> (usize, u64, u64) {
    let positive: Vec<u64> = child_bytes
        .iter()
        .copied()
        .filter(|bytes| *bytes > 0)
        .collect();
    let cap = cap.max(1);
    let (keep, other) = if positive.len() > cap {
        let keep = cap - 1;
        (keep, positive[keep..].iter().sum())
    } else {
        (positive.len(), 0)
    };
    let shown = positive.iter().sum::<u64>();
    (keep, other, total.saturating_sub(shown))
}

fn arcs(weights: &[u64], start: f32, sweep: f32) -> Vec<(f32, f32)> {
    let total = weights.iter().sum::<u64>().max(1);
    let mut cursor = start;
    weights
        .iter()
        .map(|bytes| {
            let end = cursor + (*bytes as f32 / total as f32) * sweep;
            let pair = (cursor, end);
            cursor = end;
            pair
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{arcs, split};

    #[test]
    fn arcs_fill_the_given_sweep() {
        let drawn = arcs(&[1, 1, 2], -1.0, 4.0);
        assert_eq!(drawn.len(), 3);
        assert!((drawn[0].0 + 1.0).abs() < 0.001);
        assert!((drawn[2].1 - 3.0).abs() < 0.001);
        assert!((drawn[0].1 - drawn[1].0).abs() < 0.001);
    }

    #[test]
    fn loose_files_keep_their_share() {
        assert_eq!(split(&[10, 20], 100, 14), (2, 0, 70));
    }

    #[test]
    fn capped_children_become_other() {
        assert_eq!(split(&[1; 20], 20, 4), (3, 17, 0));
    }
}
