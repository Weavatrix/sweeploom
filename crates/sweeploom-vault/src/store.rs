//! One JSON file in the chosen folder. Header is KDF data. Body is ciphertext.

use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Serialize;
use zeroize::Zeroize;

use crate::crypto::{self, KdfParams};
use crate::passkey;
use crate::{Error, Result};

use body::{FileBody, Record, Records, StoredPasskey};

/// Data key. Debug output does not print the bytes.
pub struct Dek([u8; 32]);

impl Drop for Dek {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl Dek {
    pub(crate) fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// Public row. No token and no private key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ItemView {
    /// Stable name inside this vault.
    pub name: String,
    /// `token` or `passkey`.
    pub kind: String,
    /// Passkey relying party, when this row is a passkey.
    pub rp_id: Option<String>,
    /// Passkey account name.
    pub user_name: Option<String>,
    /// Passkey credential id, base64url.
    pub credential_id: Option<String>,
    /// COSE public key, base64url.
    pub public_cose: Option<String>,
}

/// Public half of a passkey just created.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PasskeyCreated {
    /// Vault name.
    pub name: String,
    /// Relying party id stored with the key.
    pub rp_id: String,
    /// Account label stored with the key.
    pub user_name: String,
    /// Credential id, base64url.
    pub credential_id: String,
    /// COSE_Key, base64url.
    pub public_cose: String,
}

#[path = "store_body.rs"]
mod body;

/// Path of the vault file inside `folder`.
#[must_use]
pub fn vault_file(folder: &Path) -> PathBuf {
    folder.join("vault.slv.json")
}

/// Create a vault with [`KdfParams::PRODUCTION`].
pub fn create(folder: &Path, passphrase: &str) -> Result<()> {
    create_with(folder, passphrase, KdfParams::PRODUCTION)
}

/// Create a vault. `params` is stored in the file and used on unlock.
pub fn create_with(folder: &Path, passphrase: &str, params: KdfParams) -> Result<()> {
    body::check_passphrase(passphrase)?;
    std::fs::create_dir_all(folder)?;
    let path = vault_file(folder);
    if path.exists() {
        return Err(Error::Bad("vault already exists".to_owned()));
    }
    let salt = crypto::random(16);
    let wrapping = crypto::derive(passphrase, &salt, params)?;
    let dek = Dek::from_bytes(body::random_key());
    let (dek_nonce, dek_wrapped) = crypto::seal(&wrapping, dek.as_bytes())?;
    let (body_nonce, sealed) = crypto::seal(dek.as_bytes(), b"{\"items\":[]}")?;
    body::write_file(
        &path,
        &FileBody {
            version: 1,
            memory_kib: params.memory_kib,
            iterations: params.iterations,
            lanes: params.lanes,
            salt: crypto::hex_encode(&salt),
            dek_nonce: crypto::hex_encode(&dek_nonce),
            dek: crypto::hex_encode(&dek_wrapped),
            body_nonce: crypto::hex_encode(&body_nonce),
            body: crypto::hex_encode(&sealed),
            prf: None,
        },
    )
}

/// Open the data key. Wrong passphrase and a damaged wrap share one error.
pub fn unlock(folder: &Path, passphrase: &str) -> Result<Dek> {
    let file = body::read_file(folder)?;
    let params = KdfParams {
        memory_kib: file.memory_kib,
        iterations: file.iterations,
        lanes: file.lanes,
    };
    let wrapping = crypto::derive(passphrase, &crypto::hex_decode(&file.salt)?, params)?;
    let plain = crypto::open(
        &wrapping,
        &crypto::hex_decode(&file.dek_nonce)?,
        &crypto::hex_decode(&file.dek)?,
    )?;
    let bytes: [u8; 32] = plain.as_slice().try_into().map_err(|_| Error::Passphrase)?;
    Ok(Dek::from_bytes(bytes))
}

/// Store a token under `name`.
pub fn put_token(folder: &Path, dek: &Dek, name: &str, secret: &str) -> Result<()> {
    body::check_name(name)?;
    if secret.is_empty() {
        return Err(Error::Bad("token is empty".to_owned()));
    }
    mutate(folder, dek, |records| {
        if records.iter().any(|item| item.name == name) {
            return Err(Error::Exists);
        }
        records.push(Record {
            name: name.to_owned(),
            token: Some(secret.to_owned()),
            passkey: None,
        });
        Ok(())
    })
}

/// Create a software passkey and store the private key.
pub fn create_passkey(
    folder: &Path,
    dek: &Dek,
    name: &str,
    rp_id: &str,
    user_name: &str,
) -> Result<PasskeyCreated> {
    body::check_name(name)?;
    let material = passkey::generate(rp_id, user_name)?;
    let created = PasskeyCreated {
        name: name.to_owned(),
        rp_id: material.rp_id.clone(),
        user_name: material.user_name.clone(),
        credential_id: body::b64(&material.credential_id),
        public_cose: body::b64(&material.public_cose),
    };
    let stored = StoredPasskey {
        rp_id: material.rp_id,
        user_name: material.user_name,
        user_handle: body::b64(&material.user_handle),
        credential_id: created.credential_id.clone(),
        public_cose: created.public_cose.clone(),
        private_pkcs8: body::b64(&material.private_pkcs8),
    };
    mutate(folder, dek, |records| {
        if records.iter().any(|item| item.name == name) {
            return Err(Error::Exists);
        }
        records.push(Record {
            name: name.to_owned(),
            token: None,
            passkey: Some(stored),
        });
        Ok(())
    })?;
    Ok(created)
}

/// Names and public passkey fields.
pub fn items(folder: &Path, dek: &Dek) -> Result<Vec<ItemView>> {
    Ok(load(folder, dek)?
        .items
        .into_iter()
        .map(|item| ItemView {
            name: item.name,
            kind: if item.token.is_some() {
                "token"
            } else {
                "passkey"
            }
            .to_owned(),
            rp_id: item.passkey.as_ref().map(|row| row.rp_id.clone()),
            user_name: item.passkey.as_ref().map(|row| row.user_name.clone()),
            credential_id: item.passkey.as_ref().map(|row| row.credential_id.clone()),
            public_cose: item.passkey.as_ref().map(|row| row.public_cose.clone()),
        })
        .collect())
}

/// Token bytes for one name.
pub fn token(folder: &Path, dek: &Dek, name: &str) -> Result<String> {
    let records = load(folder, dek)?;
    let item = records
        .items
        .into_iter()
        .find(|item| item.name == name)
        .ok_or_else(|| Error::Unknown(name.to_owned()))?;
    item.token.ok_or_else(|| Error::NotToken(name.to_owned()))
}

/// Sign `message` with the named passkey. Returns a DER ECDSA signature.
pub fn sign_passkey(folder: &Path, dek: &Dek, name: &str, message: &[u8]) -> Result<Vec<u8>> {
    let records = load(folder, dek)?;
    let item = records
        .items
        .into_iter()
        .find(|item| item.name == name)
        .ok_or_else(|| Error::Unknown(name.to_owned()))?;
    let passkey = item
        .passkey
        .ok_or_else(|| Error::NotPasskey(name.to_owned()))?;
    let pkcs8 = URL_SAFE_NO_PAD
        .decode(passkey.private_pkcs8)
        .map_err(|error| Error::Bad(error.to_string()))?;
    passkey::sign(&pkcs8, message)
}

fn mutate(
    folder: &Path,
    dek: &Dek,
    change: impl FnOnce(&mut Vec<Record>) -> Result<()>,
) -> Result<()> {
    let mut records = load(folder, dek)?;
    change(&mut records.items)?;
    let plain = serde_json::to_vec(&records).map_err(|error| Error::Bad(error.to_string()))?;
    let (nonce, sealed) = crypto::seal(dek.as_bytes(), &plain)?;
    let mut file = body::read_file(folder)?;
    file.body_nonce = crypto::hex_encode(&nonce);
    file.body = crypto::hex_encode(&sealed);
    body::write_file(&vault_file(folder), &file)
}

fn load(folder: &Path, dek: &Dek) -> Result<Records> {
    let file = body::read_file(folder)?;
    let plain = crypto::open(
        dek.as_bytes(),
        &crypto::hex_decode(&file.body_nonce)?,
        &crypto::hex_decode(&file.body)?,
    )
    .map_err(|_| Error::Bad("vault body".to_owned()))?;
    serde_json::from_slice(&plain).map_err(|error| Error::Bad(error.to_string()))
}

#[path = "prf.rs"]
mod prf;

pub use prf::{PrfView, UNLOCK_RP, bind_prf, new_prf_salt, prf_view, unlock_prf};

#[cfg(test)]
#[path = "store_tests.rs"]
mod store_tests;
