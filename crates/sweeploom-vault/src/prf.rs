//! A platform passkey PRF output unwraps the same data key as the passphrase.
//!
//! [`UNLOCK_RP`] is SweepLoom itself. A stored passkey for a website keeps
//! that website's relying party, and the person does not type either one.
//!
//! The salt and credential id sit in the vault header. They are not secret:
//! the authenticator needs them before the data key exists. The PRF output
//! never is written down.

use std::path::Path;

use serde::Serialize;

use super::body::{self, PrfSlot};
use super::{Dek, vault_file};
use crate::crypto;
use crate::{Error, Result};

/// Relying party of the passkey that unwraps the vault. Not a site login.
pub const UNLOCK_RP: &str = "sweeploom.com";

/// What the system sheet needs in order to evaluate the unlock passkey.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PrfView {
    /// Relying party stored with this slot.
    pub rp_id: String,
    /// Credential id, hex.
    pub credential_id: String,
    /// PRF salt input, hex. 32 bytes.
    pub salt: String,
}

/// Fresh salt for one PRF evaluation. Pass it to the authenticator, then to [`bind_prf`].
#[must_use]
pub fn new_prf_salt() -> [u8; 32] {
    let bytes = crypto::random(32);
    let mut salt = [0_u8; 32];
    salt.copy_from_slice(&bytes);
    salt
}

/// Header fields for the passkey slot, when one is stored.
pub fn prf_view(folder: &Path) -> Result<Option<PrfView>> {
    let file = body::read_file(folder)?;
    Ok(file.prf.map(|slot| PrfView {
        rp_id: slot.rp_id,
        credential_id: slot.credential_id,
        salt: slot.salt,
    }))
}

/// Seal the data key with a 32-byte PRF output. Replaces any previous slot.
pub fn bind_prf(
    folder: &Path,
    dek: &Dek,
    rp_id: &str,
    credential_id: &[u8],
    salt: &[u8],
    output: &[u8],
) -> Result<()> {
    if rp_id.is_empty() || rp_id.contains("://") {
        return Err(Error::Bad(
            "rp_id is a domain such as example.com".to_owned(),
        ));
    }
    if credential_id.is_empty() || credential_id.len() > 128 {
        return Err(Error::Bad("credential id".to_owned()));
    }
    if salt.len() != 32 || output.len() != 32 {
        return Err(Error::Bad("prf salt and output are 32 bytes".to_owned()));
    }
    let key: [u8; 32] = output
        .try_into()
        .map_err(|_| Error::Bad("prf output".to_owned()))?;
    let (nonce, wrapped) = crypto::seal(&key, dek.as_bytes())?;
    let mut file = body::read_file(folder)?;
    file.prf = Some(PrfSlot {
        rp_id: rp_id.to_owned(),
        credential_id: crypto::hex_encode(credential_id),
        salt: crypto::hex_encode(salt),
        dek_nonce: crypto::hex_encode(&nonce),
        dek: crypto::hex_encode(&wrapped),
    });
    body::write_file(&vault_file(folder), &file)
}

/// Open the data key with the PRF output from the matching salt.
pub fn unlock_prf(folder: &Path, output: &[u8]) -> Result<Dek> {
    if output.len() != 32 {
        return Err(Error::Bad("prf output is 32 bytes".to_owned()));
    }
    let file = body::read_file(folder)?;
    let slot = file
        .prf
        .ok_or_else(|| Error::Bad("no passkey unlock".to_owned()))?;
    let key: [u8; 32] = output
        .try_into()
        .map_err(|_| Error::Bad("prf output".to_owned()))?;
    let plain = crypto::open(
        &key,
        &crypto::hex_decode(&slot.dek_nonce)?,
        &crypto::hex_decode(&slot.dek)?,
    )?;
    let bytes: [u8; 32] = plain.as_slice().try_into().map_err(|_| Error::Passphrase)?;
    Ok(Dek::from_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::KdfParams;
    use crate::store::{create_with, put_token, token, unlock};

    #[test]
    fn prf_output_opens_the_same_key_as_the_passphrase() {
        let root = std::env::temp_dir().join(format!("sweeploom-prf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let folder = root.join("vault");
        create_with(&folder, "test-pass-ok", KdfParams::FAST).unwrap();
        let dek = unlock(&folder, "test-pass-ok").unwrap();
        put_token(&folder, &dek, "openai", "super-secret-token").unwrap();
        let salt = new_prf_salt();
        let output = [7_u8; 32];
        bind_prf(&folder, &dek, "example.com", b"cred-1", &salt, &output).unwrap();
        let raw = std::fs::read_to_string(crate::store::vault_file(&folder)).unwrap();
        assert!(!raw.contains("super-secret-token"));
        assert!(raw.contains("example.com"));
        let again = unlock_prf(&folder, &output).unwrap();
        assert_eq!(
            token(&folder, &again, "openai").unwrap(),
            "super-secret-token"
        );
        assert!(unlock_prf(&folder, &[8_u8; 32]).is_err());
        assert!(unlock(&folder, "test-pass-ok").is_ok());
        let _ = std::fs::remove_dir_all(root);
    }
}
