//! Platform passkey sheet. Tests and `SWEEPLOOM_VAULT_PRF` skip the sheet.
//! The helper is a subprocess. The GUI must not call this in the App Store edition.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use crate::crypto;
use crate::session::Layout;
use crate::{Dek, Error, Result, bind_prf, new_prf_salt, prf_view, unlock_prf};

static OVERRIDE: Mutex<Option<PrfOverride>> = Mutex::new(None);

/// Credential id and PRF output supplied by a test. The sheet is not opened.
#[derive(Clone)]
pub struct PrfOverride {
    /// Credential id the register sheet would have returned.
    pub credential_id: Vec<u8>,
    /// 32-byte PRF output. It is never written down.
    pub output: [u8; 32],
}

/// Install or clear the test override. `None` restores the sheet and the env path.
pub fn set_prf_override(value: Option<PrfOverride>) {
    *OVERRIDE.lock().unwrap_or_else(PoisonError::into_inner) = value;
}

/// Seal the data key with the platform PRF output for `rp`.
pub fn bind_platform_prf(folder: &Path, dek: &Dek, rp: &str) -> Result<()> {
    let salt = new_prf_salt();
    let (credential, output) = prf_material("register", rp, &salt, None)?;
    bind_prf(folder, dek, rp, &credential, &salt, &output)
}

/// Open the data key with the platform PRF output stored in the header.
pub fn unlock_platform_prf(folder: &Path) -> Result<Dek> {
    let view = prf_view(folder)?.ok_or_else(|| Error::Bad("no passkey unlock".to_owned()))?;
    let salt = exact32(&view.salt)?;
    let credential = crypto::hex_decode(&view.credential_id)?;
    let (_, output) = prf_material("assert", &view.rp_id, &salt, Some(&credential))?;
    unlock_prf(folder, &output)
}

fn prf_material(
    mode: &str,
    rp: &str,
    salt: &[u8],
    credential: Option<&[u8]>,
) -> Result<(Vec<u8>, [u8; 32])> {
    if let Some(over) = OVERRIDE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
    {
        let id = if mode == "register" {
            over.credential_id
        } else {
            credential.unwrap_or(&over.credential_id).to_vec()
        };
        return Ok((id, over.output));
    }
    if let Ok(value) = std::env::var("SWEEPLOOM_VAULT_PRF")
        && !value.is_empty()
    {
        return from_env(mode, &value, credential);
    }
    sheet(mode, rp, salt, credential)
}

fn from_env(mode: &str, value: &str, credential: Option<&[u8]>) -> Result<(Vec<u8>, [u8; 32])> {
    let output = exact32(value)?;
    let id = if mode == "register" {
        let raw = std::env::var("SWEEPLOOM_VAULT_PRF_ID")
            .map_err(|_| Error::Bad("SWEEPLOOM_VAULT_PRF_ID required".to_owned()))?;
        crypto::hex_decode(&raw)?
    } else {
        credential.unwrap_or_default().to_vec()
    };
    Ok((id, output))
}

fn exact32(text: &str) -> Result<[u8; 32]> {
    let bytes = crypto::hex_decode(text)?;
    bytes
        .try_into()
        .map_err(|_| Error::Bad("expected 32 bytes".to_owned()))
}

fn sheet(
    mode: &str,
    rp: &str,
    salt: &[u8],
    credential: Option<&[u8]>,
) -> Result<(Vec<u8>, [u8; 32])> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (mode, rp, salt, credential);
        return Err(Error::Bad("passkey unlock sheet is macOS only".to_owned()));
    }
    #[cfg(target_os = "macos")]
    {
        let bin = compile_helper()?;
        let mut cmd = std::process::Command::new(bin);
        cmd.arg(mode).arg(rp).arg(crypto::hex_encode(salt));
        if let Some(credential) = credential {
            cmd.arg(crypto::hex_encode(credential));
        }
        let output = cmd.output().map_err(Error::Io)?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr);
            return Err(Error::Bad(message.trim().to_owned()));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut parts = text.split_whitespace();
        if mode == "register" {
            let id = crypto::hex_decode(parts.next().unwrap_or(""))?;
            let prf = exact32(parts.next().unwrap_or(""))?;
            Ok((id, prf))
        } else {
            let prf = exact32(parts.next().unwrap_or(""))?;
            Ok((credential.unwrap_or_default().to_vec(), prf))
        }
    }
}

#[cfg(target_os = "macos")]
fn compile_helper() -> Result<std::path::PathBuf> {
    let dir = Layout::current().root.join("prf-cache");
    std::fs::create_dir_all(&dir)?;
    let source = dir.join("prf_helper.m");
    let bin = dir.join("sweeploom-prf");
    let text = include_str!("prf_helper.m");
    if std::fs::read_to_string(&source).ok().as_deref() != Some(text) || !bin.is_file() {
        std::fs::write(&source, text)?;
        let status = std::process::Command::new("clang")
            .args([
                "-fobjc-arc",
                "-framework",
                "AuthenticationServices",
                "-framework",
                "AppKit",
                "-framework",
                "Foundation",
                "-o",
            ])
            .arg(&bin)
            .arg(&source)
            .status()
            .map_err(Error::Io)?;
        if !status.success() {
            return Err(Error::Bad("could not compile the passkey sheet".to_owned()));
        }
    }
    Ok(bin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::KdfParams;
    use crate::{create_with, token, unlock};

    struct Clean(std::path::PathBuf);

    impl Drop for Clean {
        fn drop(&mut self) {
            set_prf_override(None);
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn override_binds_without_opening_the_sheet() {
        let root = std::env::temp_dir().join(format!("sweeploom-prf-sheet-{}", std::process::id()));
        let _clean = Clean(root.clone());
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        set_prf_override(Some(PrfOverride {
            credential_id: b"cred-gui".to_vec(),
            output: [9_u8; 32],
        }));
        let folder = root.join("vault");
        create_with(&folder, "test-pass-ok", KdfParams::FAST).unwrap();
        let dek = unlock(&folder, "test-pass-ok").unwrap();
        crate::put_token(&folder, &dek, "openai", "sheet-secret-value").unwrap();
        bind_platform_prf(&folder, &dek, "example.com").unwrap();
        let raw = std::fs::read_to_string(crate::vault_file(&folder)).unwrap();
        assert!(raw.contains("example.com"));
        assert!(!raw.contains("09".repeat(32).as_str()));
        assert!(!raw.contains("sheet-secret-value"));
        let again = unlock_platform_prf(&folder).unwrap();
        assert_eq!(
            token(&folder, &again, "openai").unwrap(),
            "sheet-secret-value"
        );
    }
}
