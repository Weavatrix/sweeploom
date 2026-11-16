//! On-disk vault header and the encrypted record list.

use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

use crate::crypto;
use crate::files;
use crate::{Error, Result};

#[derive(Serialize, Deserialize)]
pub(super) struct FileBody {
    pub(super) version: u8,
    pub(super) memory_kib: u32,
    pub(super) iterations: u32,
    pub(super) lanes: u32,
    pub(super) salt: String,
    pub(super) dek_nonce: String,
    pub(super) dek: String,
    pub(super) body_nonce: String,
    pub(super) body: String,
    /// Platform-passkey unwrap of the same data key. Absent on older files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) prf: Option<PrfSlot>,
}

/// Public salt and credential id, plus the data key sealed by the PRF output.
#[derive(Serialize, Deserialize)]
pub(super) struct PrfSlot {
    pub(super) rp_id: String,
    pub(super) credential_id: String,
    pub(super) salt: String,
    pub(super) dek_nonce: String,
    pub(super) dek: String,
}

#[derive(Serialize, Deserialize, Default)]
pub(super) struct Records {
    pub(super) items: Vec<Record>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Record {
    pub(super) name: String,
    pub(super) token: Option<String>,
    pub(super) passkey: Option<StoredPasskey>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct StoredPasskey {
    pub(super) rp_id: String,
    pub(super) user_name: String,
    pub(super) user_handle: String,
    pub(super) credential_id: String,
    pub(super) public_cose: String,
    pub(super) private_pkcs8: String,
}

pub(super) fn read_file(folder: &Path) -> Result<FileBody> {
    let path = super::vault_file(folder);
    if !path.exists() {
        return Err(Error::Missing);
    }
    let text = std::fs::read_to_string(path)?;
    serde_json::from_str(&text).map_err(|error| Error::Bad(error.to_string()))
}

pub(super) fn write_file(path: &Path, file: &FileBody) -> Result<()> {
    let text = serde_json::to_vec_pretty(file).map_err(|error| Error::Bad(error.to_string()))?;
    files::replace(path, &text)
}

pub(super) fn check_passphrase(passphrase: &str) -> Result<()> {
    if passphrase.len() < 8 {
        Err(Error::Bad(
            "passphrase must be at least 8 characters".to_owned(),
        ))
    } else {
        Ok(())
    }
}

pub(super) fn check_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'));
    if ok {
        Ok(())
    } else {
        Err(Error::Bad(
            "item name must be 1-64 of A-Z a-z 0-9 . _ -".to_owned(),
        ))
    }
}

pub(super) fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(super) fn random_key() -> [u8; 32] {
    let bytes = crypto::random(32);
    let mut key = [0_u8; 32];
    key.copy_from_slice(&bytes);
    key
}
