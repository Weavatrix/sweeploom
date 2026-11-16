//! Working-tree walk. `.git`, secret names, and symlinks stay out of a snapshot.

use std::path::{Component, Path};

use sha2::{Digest, Sha256};

use crate::crypto;
use crate::snap_plan::Hashed;
use crate::{Error, Result};

const MAX_FILE: usize = 4 * 1024 * 1024;
const MAX_FILES: usize = 2_000;
const MAX_TOTAL: u64 = 32 * 1024 * 1024;

pub(crate) fn digest(bytes: &[u8]) -> String {
    crypto::hex_encode(&Sha256::digest(bytes))
}

pub(crate) fn check_rel(path: &str) -> Result<()> {
    if path == "." {
        return Ok(());
    }
    let plain = Path::new(path);
    let ok = !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains('\0')
        && plain
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if ok {
        Ok(())
    } else {
        Err(Error::Bad("pin path must be relative".to_owned()))
    }
}

pub(crate) fn collect(repo: &Path, specs: &[String]) -> Result<Vec<Hashed>> {
    if !repo.is_dir() {
        return Err(Error::Bad("repo is missing".to_owned()));
    }
    let mut out = Vec::new();
    let mut total = 0_u64;
    for spec in specs {
        check_rel(spec)?;
        if spec == "." {
            walk(&mut out, &mut total, repo, repo)?;
            continue;
        }
        if skipped(spec) {
            continue;
        }
        let full = repo.join(spec);
        let meta = match std::fs::symlink_metadata(&full) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        if meta.file_type().is_symlink() {
            continue;
        } else if meta.is_file() {
            remember(&mut out, &mut total, spec, &full)?;
        } else if meta.is_dir() {
            walk(&mut out, &mut total, repo, &full)?;
        }
    }
    out.sort_by(|left, right| left.path.cmp(&right.path));
    out.dedup_by(|left, right| left.path == right.path);
    Ok(out)
}

fn walk(out: &mut Vec<Hashed>, total: &mut u64, repo: &Path, dir: &Path) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        let rel = relative(repo, &entry.path())?;
        if skipped(&rel) {
            continue;
        }
        if kind.is_dir() {
            walk(out, total, repo, &entry.path())?;
        } else if kind.is_file() {
            remember(out, total, &rel, &entry.path())?;
        }
    }
    Ok(())
}

fn remember(out: &mut Vec<Hashed>, total: &mut u64, rel: &str, full: &Path) -> Result<()> {
    if out.len() >= MAX_FILES {
        return Err(Error::Bad("pin has too many files".to_owned()));
    }
    let bytes = std::fs::read(full)?;
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if len > u64::try_from(MAX_FILE).unwrap_or(u64::MAX) {
        return Err(Error::Bad(format!("{rel} is over 4 MiB")));
    }
    *total += len;
    if *total > MAX_TOTAL {
        return Err(Error::Bad("pin is over 32 MiB".to_owned()));
    }
    out.push(Hashed {
        path: rel.to_owned(),
        sha256: digest(&bytes),
    });
    Ok(())
}

fn relative(repo: &Path, full: &Path) -> Result<String> {
    let rel = full
        .strip_prefix(repo)
        .map_err(|_| Error::Bad("path escapes the repo".to_owned()))?;
    let mut parts = Vec::new();
    for part in rel.components() {
        match part {
            Component::Normal(name) => parts.push(name.to_string_lossy().into_owned()),
            _ => return Err(Error::Bad("path escapes the repo".to_owned())),
        }
    }
    Ok(parts.join("/"))
}

fn skipped(rel: &str) -> bool {
    for part in Path::new(rel).components() {
        let Component::Normal(name) = part else {
            return true;
        };
        if name == ".git" {
            return true;
        }
    }
    secret_leaf(
        Path::new(rel)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(rel),
    )
}

fn secret_leaf(leaf: &str) -> bool {
    let lower = leaf.to_ascii_lowercase();
    if lower == ".env"
        || lower.starts_with(".env.")
        || lower == "id_rsa"
        || lower == "id_ed25519"
        || lower == "id_ecdsa"
        || lower.ends_with(".pem")
        || lower.ends_with(".p12")
        || lower.ends_with(".pfx")
        || lower.ends_with(".key")
    {
        return true;
    }
    if lower.contains("credential")
        || lower.contains("secret")
        || lower.contains(".auth")
        || lower == "auth.json"
    {
        return true;
    }
    if lower.split(['.', '_', '-']).any(|part| part == "token") && !lower.ends_with(".md") {
        return true;
    }
    lower.split(['.', '_', '-']).any(|part| part == "password")
        && (lower.ends_with(".json") || lower.ends_with(".env") || lower == "password")
}
