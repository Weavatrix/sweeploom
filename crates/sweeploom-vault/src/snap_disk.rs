//! Ciphertext index, blobs, and the outbox written while the disk is away.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{SyncReport, report, upsert};
use crate::crypto;
use crate::files;
use crate::snap_tree;
use crate::store::Dek;
use crate::{Error, Result};

#[derive(Serialize, Deserialize, Default)]
pub(super) struct Index {
    #[serde(default)]
    pub(super) pins: Vec<PinRow>,
    #[serde(default)]
    pub(super) snaps: Vec<Stored>,
    #[serde(default)]
    pub(super) heads: BTreeMap<String, String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct PinRow {
    pub(super) name: String,
    pub(super) paths: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Stored {
    pub(super) id: String,
    pub(super) parent: Option<String>,
    pub(super) pin: String,
    pub(super) files: Vec<BlobFile>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct BlobFile {
    pub(super) path: String,
    pub(super) sha256: String,
    pub(super) blob: String,
}

#[derive(Serialize, Deserialize)]
struct Outbox {
    pin: String,
    parent: Option<String>,
    paths: Vec<String>,
    files: Vec<OutFile>,
}

#[derive(Serialize, Deserialize)]
struct OutFile {
    path: String,
    sha256: String,
    nonce: String,
    body: String,
}

pub(super) fn enqueue(
    outbox: &Path,
    dek: &Dek,
    name: &str,
    repo: &Path,
    paths: &[String],
    parent: Option<&str>,
) -> Result<SyncReport> {
    super::check_pin(name, paths)?;
    let local = snap_tree::collect(repo, paths)?;
    let mut files = Vec::new();
    for item in &local {
        let plain = super::read_matched(repo, item)?;
        let (nonce, body) = crypto::seal(dek.as_bytes(), &plain)?;
        files.push(OutFile {
            path: item.path.clone(),
            sha256: item.sha256.clone(),
            nonce: crypto::hex_encode(&nonce),
            body: crypto::hex_encode(&body),
        });
    }
    let boxed = Outbox {
        pin: name.to_owned(),
        parent: parent.map(str::to_owned),
        paths: paths.to_vec(),
        files,
    };
    let plain = serde_json::to_vec(&boxed).map_err(|error| Error::Bad(error.to_string()))?;
    write_sealed(outbox, dek, &plain)?;
    Ok(SyncReport {
        pin: name.to_owned(),
        action: "waiting".to_owned(),
        paths: local.into_iter().map(|item| item.path).collect(),
        head: parent.map(str::to_owned),
    })
}

pub(super) fn drain_outbox(folder: &Path, dek: &Dek, outbox: &Path) -> Result<Option<SyncReport>> {
    if !outbox.is_file() {
        return Ok(None);
    }
    let boxed: Outbox = open_json(outbox, dek, "outbox")?;
    let mut index = load(folder, dek)?;
    let head = index.heads.get(&boxed.pin).cloned();
    if head != boxed.parent {
        return Ok(Some(report(&index, &boxed.pin, "diverged", Vec::new())));
    }
    let mut stored = Vec::new();
    let mut paths = Vec::new();
    for file in boxed.files {
        let plain = crypto::open(
            dek.as_bytes(),
            &crypto::hex_decode(&file.nonce)?,
            &crypto::hex_decode(&file.body)?,
        )
        .map_err(|_| Error::Bad("outbox".to_owned()))?;
        if snap_tree::digest(&plain) != file.sha256 {
            return Err(Error::Bad("outbox".to_owned()));
        }
        stored.push(BlobFile {
            path: file.path.clone(),
            sha256: file.sha256,
            blob: write_blob(folder, dek, &plain)?,
        });
        paths.push(file.path);
    }
    let id = crypto::hex_encode(&crypto::random(16));
    index.snaps.push(Stored {
        id: id.clone(),
        parent: boxed.parent,
        pin: boxed.pin.clone(),
        files: stored,
    });
    index.heads.insert(boxed.pin.clone(), id);
    upsert(&mut index, &boxed.pin, &boxed.paths);
    save(folder, dek, &index)?;
    std::fs::remove_file(outbox)?;
    Ok(Some(report(&index, &boxed.pin, "push", paths)))
}

pub(super) fn load(folder: &Path, dek: &Dek) -> Result<Index> {
    let path = index_path(folder);
    if !path.is_file() {
        return Ok(Index::default());
    }
    open_json(&path, dek, "snapshot index")
}

pub(super) fn save(folder: &Path, dek: &Dek, index: &Index) -> Result<()> {
    let plain = serde_json::to_vec(index).map_err(|error| Error::Bad(error.to_string()))?;
    write_sealed(&index_path(folder), dek, &plain)
}

pub(super) fn write_blob(folder: &Path, dek: &Dek, plain: &[u8]) -> Result<String> {
    let id = crypto::hex_encode(&crypto::random(16));
    write_sealed(&folder.join("b").join(&id), dek, plain)?;
    Ok(id)
}

pub(super) fn read_blob(folder: &Path, dek: &Dek, id: &str) -> Result<Vec<u8>> {
    if id.len() != 32 || !id.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(Error::Bad("snapshot blob".to_owned()));
    }
    open_sealed(&folder.join("b").join(id), dek, "snapshot blob")
}

pub(super) fn write_work(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let tmp = path.with_file_name(format!(".{name}.sweeploom-tmp"));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).map_err(|error| {
        let _ = std::fs::remove_file(&tmp);
        Error::Io(error)
    })
}

fn write_sealed(path: &Path, dek: &Dek, plain: &[u8]) -> Result<()> {
    let (nonce, body) = crypto::seal(dek.as_bytes(), plain)?;
    let mut bytes = nonce;
    bytes.extend(body);
    files::replace(path, &bytes)
}

fn open_sealed(path: &Path, dek: &Dek, label: &str) -> Result<Vec<u8>> {
    let bytes = std::fs::read(path)?;
    if bytes.len() < 24 {
        return Err(Error::Bad(label.to_owned()));
    }
    let plain = crypto::open(dek.as_bytes(), &bytes[..24], &bytes[24..])
        .map_err(|_| Error::Bad(label.to_owned()))?;
    Ok(plain.to_vec())
}

fn open_json<T: for<'a> Deserialize<'a>>(path: &Path, dek: &Dek, label: &str) -> Result<T> {
    let plain = open_sealed(path, dek, label)?;
    serde_json::from_slice(&plain).map_err(|error| Error::Bad(error.to_string()))
}

fn index_path(folder: &Path) -> PathBuf {
    folder.join("snap.idx")
}
