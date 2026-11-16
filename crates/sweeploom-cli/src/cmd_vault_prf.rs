//! Bind or open the vault with a platform passkey. The sheet is macOS.
//! `SWEEPLOOM_VAULT_PRF` (64 hex chars) skips the sheet. Register also reads
//! `SWEEPLOOM_VAULT_PRF_ID`.

use std::path::PathBuf;

use sweeploom_vault::{Layout, UNLOCK_RP, bind_platform_prf, unlock_platform_prf};

use super::open_session;

pub(super) fn bind(extra: Option<&String>) -> sweeploom_vault::Result<()> {
    if extra.is_some() {
        return Err(sweeploom_vault::Error::Bad(
            "usage: vault bind-prf".to_owned(),
        ));
    }
    let (folder, dek) = open_session()?;
    bind_platform_prf(&folder, &dek, UNLOCK_RP)?;
    println!("passkey unlock stored");
    Ok(())
}

pub(super) fn unlock(folder: Option<&String>) -> sweeploom_vault::Result<()> {
    let layout = Layout::current();
    let folder = match folder {
        Some(path) => PathBuf::from(path),
        None => layout.folder()?.ok_or_else(|| {
            sweeploom_vault::Error::Bad("pass a folder or run vault init".to_owned())
        })?,
    };
    let dek = unlock_platform_prf(&folder)?;
    layout.save_folder(&folder)?;
    layout.save_session(&folder, &dek)?;
    println!("vault unlocked");
    Ok(())
}
