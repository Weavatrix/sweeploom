//! A pending MCP call sits here until a person approves or denies it.
//! The request file names the item. It never contains the secret.

use std::path::Path;
use std::time::{Duration, Instant};

use rand::RngCore;
use serde::{Deserialize, Serialize};

use crate::files;
use crate::{Error, Result};

/// One call waiting for a person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    /// Id to pass to approve or deny.
    pub id: String,
    /// `token` or `passkey`.
    pub op: String,
    /// Vault item name.
    pub name: String,
    /// What the person is agreeing to. No secret.
    pub detail: String,
}

/// Write a request and return its id.
pub fn submit(dir: &Path, op: &str, name: &str, detail: &str) -> Result<String> {
    std::fs::create_dir_all(dir)?;
    let id = fresh_id();
    let pending = Pending {
        id: id.clone(),
        op: op.to_owned(),
        name: name.to_owned(),
        detail: detail.to_owned(),
    };
    let bytes =
        serde_json::to_vec_pretty(&pending).map_err(|error| Error::Bad(error.to_string()))?;
    files::replace(&dir.join(format!("{id}.json")), &bytes)?;
    Ok(id)
}

/// Requests that have not been decided.
pub fn pending(dir: &Path) -> Result<Vec<Pending>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut rows = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let text = std::fs::read_to_string(&path)?;
        if let Ok(row) = serde_json::from_str::<Pending>(&text) {
            rows.push(row);
        }
    }
    rows.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(rows)
}

/// Mark `id` approved.
pub fn approve(dir: &Path, id: &str) -> Result<()> {
    decide(dir, id, "approved")
}

/// Mark `id` denied.
pub fn deny(dir: &Path, id: &str) -> Result<()> {
    decide(dir, id, "denied")
}

/// Block until the person decides, or `timeout` elapses.
pub fn wait(dir: &Path, id: &str, timeout: Duration) -> Result<()> {
    let start = Instant::now();
    loop {
        match read_decision(dir, id)? {
            Some(true) => {
                clear(dir, id)?;
                return Ok(());
            }
            Some(false) => {
                clear(dir, id)?;
                return Err(Error::Denied);
            }
            None if start.elapsed() > timeout => {
                clear(dir, id)?;
                return Err(Error::Timeout);
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

fn decide(dir: &Path, id: &str, word: &str) -> Result<()> {
    let request = dir.join(format!("{id}.json"));
    if !request.exists() {
        return Err(Error::Bad(format!("no pending approval {id}")));
    }
    files::replace(&dir.join(format!("{id}.decision")), word.as_bytes())
}

fn read_decision(dir: &Path, id: &str) -> Result<Option<bool>> {
    let path = dir.join(format!("{id}.decision"));
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path)?;
    match text.trim() {
        "approved" => Ok(Some(true)),
        "denied" => Ok(Some(false)),
        _ => Err(Error::Bad("bad approval file".to_owned())),
    }
}

fn clear(dir: &Path, id: &str) -> Result<()> {
    for suffix in ["json", "decision"] {
        let path = dir.join(format!("{id}.{suffix}"));
        if path.exists() {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn fresh_id() -> String {
    let mut bytes = [0_u8; 8];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    crypto_hex(&bytes)
}

fn crypto_hex(bytes: &[u8]) -> String {
    crate::crypto::hex_encode(bytes)
}
