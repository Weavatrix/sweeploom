//! Pinned files as ciphertext. The index and blobs use random names.
//! A sync either fast-forwards one side or stops.

use std::path::Path;

use crate::snap_plan::{self, Hashed, Snap, Step};
use crate::snap_tree;
use crate::store::Dek;
use crate::{Error, Result};

#[path = "snap_disk.rs"]
mod disk;

use disk::{BlobFile, Index, PinRow, Stored};

/// What one pin did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncReport {
    /// Pin name.
    pub pin: String,
    /// `same`, `push`, `pull`, `diverged`, or `waiting`.
    pub action: String,
    /// Paths that moved. Empty when nothing was written.
    pub paths: Vec<String>,
    /// Vault head after the call, when there is one.
    pub head: Option<String>,
}

/// Store the pin's relative paths inside the encrypted index.
pub fn set_pin(folder: &Path, dek: &Dek, name: &str, paths: &[String]) -> Result<()> {
    check_pin(name, paths)?;
    let mut index = disk::load(folder, dek)?;
    upsert(&mut index, name, paths);
    disk::save(folder, dek, &index)
}

/// Compare `repo` with the vault head and fast-forward one side.
pub fn sync_repo(
    folder: &Path,
    dek: &Dek,
    name: &str,
    repo: &Path,
    paths: &[String],
    cursor: Option<&str>,
) -> Result<SyncReport> {
    check_pin(name, paths)?;
    let local = snap_tree::collect(repo, paths)?;
    let mut index = disk::load(folder, dek)?;
    upsert(&mut index, name, paths);
    match step_of(&index, name, &local, cursor)? {
        Step::Same => finish(folder, dek, &index, name, "same", Vec::new()),
        Step::Diverge => Ok(report(&index, name, "diverged", Vec::new())),
        Step::Push => push(folder, dek, repo, name, &mut index, &local),
        Step::Pull { base } => pull(folder, dek, repo, name, &mut index, &base),
    }
}

/// Seal a snapshot into app data while the vault folder is away.
pub fn enqueue(
    outbox: &Path,
    dek: &Dek,
    name: &str,
    repo: &Path,
    paths: &[String],
    parent: Option<&str>,
) -> Result<SyncReport> {
    disk::enqueue(outbox, dek, name, repo, paths, parent)
}

/// Append a queued snapshot when its parent is still the head.
pub fn drain_outbox(folder: &Path, dek: &Dek, outbox: &Path) -> Result<Option<SyncReport>> {
    disk::drain_outbox(folder, dek, outbox)
}

fn push(
    folder: &Path,
    dek: &Dek,
    repo: &Path,
    name: &str,
    index: &mut Index,
    local: &[Hashed],
) -> Result<SyncReport> {
    let parent = index.heads.get(name).cloned();
    let previous = parent.as_ref().and_then(|id| {
        index
            .snaps
            .iter()
            .find(|snap| &snap.id == id)
            .map(|snap| snap.files.clone())
    });
    let mut stored = Vec::new();
    let mut changed = Vec::new();
    for item in local {
        if let Some(file) = previous.as_ref().and_then(|files| {
            files
                .iter()
                .find(|file| file.path == item.path && file.sha256 == item.sha256)
        }) {
            stored.push(file.clone());
            continue;
        }
        let plain = read_matched(repo, item)?;
        stored.push(BlobFile {
            path: item.path.clone(),
            sha256: item.sha256.clone(),
            blob: disk::write_blob(folder, dek, &plain)?,
        });
        changed.push(item.path.clone());
    }
    if let Some(files) = &previous {
        for file in files {
            if !local.iter().any(|item| item.path == file.path) {
                changed.push(file.path.clone());
            }
        }
    }
    let id = crate::crypto::hex_encode(&crate::crypto::random(16));
    index.snaps.push(Stored {
        id: id.clone(),
        parent,
        pin: name.to_owned(),
        files: stored,
    });
    index.heads.insert(name.to_owned(), id);
    finish(folder, dek, index, name, "push", changed)
}

fn pull(
    folder: &Path,
    dek: &Dek,
    repo: &Path,
    name: &str,
    index: &mut Index,
    base: &str,
) -> Result<SyncReport> {
    let target = snap_by(
        index,
        index.heads.get(name).map(String::as_str).unwrap_or(""),
    )?;
    let base = snap_by(index, base)?;
    let mut changed = Vec::new();
    for file in &target.files {
        let plain = disk::read_blob(folder, dek, &file.blob)?;
        if snap_tree::digest(&plain) != file.sha256 {
            return Err(Error::Bad("snapshot blob".to_owned()));
        }
        let dest = repo.join(&file.path);
        if std::fs::read(&dest).ok().as_deref() != Some(plain.as_slice()) {
            disk::write_work(&dest, &plain)?;
            changed.push(file.path.clone());
        }
    }
    for file in &base.files {
        if target.files.iter().any(|item| item.path == file.path) {
            continue;
        }
        if remove_if_base(repo, file)? {
            changed.push(file.path.clone());
        }
    }
    finish(folder, dek, index, name, "pull", changed)
}

fn remove_if_base(repo: &Path, file: &BlobFile) -> Result<bool> {
    let dest = repo.join(&file.path);
    if !dest.is_file() {
        return Ok(false);
    }
    let got = std::fs::read(&dest)?;
    if snap_tree::digest(&got) != file.sha256 {
        return Err(Error::Bad("working tree changed during sync".to_owned()));
    }
    std::fs::remove_file(dest)?;
    Ok(true)
}

fn finish(
    folder: &Path,
    dek: &Dek,
    index: &Index,
    name: &str,
    action: &str,
    paths: Vec<String>,
) -> Result<SyncReport> {
    disk::save(folder, dek, index)?;
    Ok(report(index, name, action, paths))
}

fn report(index: &Index, name: &str, action: &str, paths: Vec<String>) -> SyncReport {
    SyncReport {
        pin: name.to_owned(),
        action: action.to_owned(),
        paths,
        head: index.heads.get(name).cloned(),
    }
}

fn step_of(index: &Index, name: &str, local: &[Hashed], cursor: Option<&str>) -> Result<Step> {
    let snaps = index
        .snaps
        .iter()
        .filter(|snap| snap.pin == name)
        .map(|snap| Snap {
            id: snap.id.clone(),
            parent: snap.parent.clone(),
            files: snap
                .files
                .iter()
                .map(|file| Hashed {
                    path: file.path.clone(),
                    sha256: file.sha256.clone(),
                })
                .collect(),
        })
        .collect::<Vec<_>>();
    snap_plan::decide(
        local,
        &snaps,
        index.heads.get(name).map(String::as_str),
        cursor,
    )
}

fn snap_by(index: &Index, id: &str) -> Result<Stored> {
    index
        .snaps
        .iter()
        .find(|snap| snap.id == id)
        .cloned()
        .ok_or_else(|| Error::Bad("missing snapshot".to_owned()))
}

fn read_matched(repo: &Path, item: &Hashed) -> Result<Vec<u8>> {
    let plain = std::fs::read(repo.join(&item.path))?;
    if snap_tree::digest(&plain) != item.sha256 {
        return Err(Error::Bad("working tree changed during sync".to_owned()));
    }
    Ok(plain)
}

fn upsert(index: &mut Index, name: &str, paths: &[String]) {
    if let Some(pin) = index.pins.iter_mut().find(|pin| pin.name == name) {
        pin.paths = paths.to_vec();
    } else {
        index.pins.push(PinRow {
            name: name.to_owned(),
            paths: paths.to_vec(),
        });
    }
}

fn check_pin(name: &str, paths: &[String]) -> Result<()> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'));
    if !ok {
        return Err(Error::Bad(
            "item name must be 1-64 of A-Z a-z 0-9 . _ -".to_owned(),
        ));
    }
    if paths.is_empty() {
        return Err(Error::Bad("pin needs a path".to_owned()));
    }
    for path in paths {
        snap_tree::check_rel(path)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "snap_tests.rs"]
mod snap_tests;
