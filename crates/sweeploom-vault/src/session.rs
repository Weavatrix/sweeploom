//! Unlocked session lives in app data, not in the vault folder.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use sweeploom_platform::UserLocations;

static APP_DATA: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Tests point the vault at a temporary directory without touching the process environment.
pub fn set_app_data_override(path: Option<PathBuf>) {
    *APP_DATA.lock().unwrap_or_else(PoisonError::into_inner) = path;
}

use crate::crypto;
use crate::files;
use crate::store::Dek;
use crate::{Error, Result};

/// Paths for the folder pointer, the session key, and pending approvals.
pub struct Layout {
    /// App data directory.
    pub root: PathBuf,
}

impl Layout {
    /// `SWEEPLOOM_APP_DATA`, or the current user's SweepLoom data directory.
    #[must_use]
    pub fn current() -> Self {
        if let Some(path) = APP_DATA
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Self { root: path };
        }
        let root = std::env::var_os("SWEEPLOOM_APP_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| UserLocations::current().app_data);
        Self { root }
    }

    /// Saved vault folder.
    pub fn folder(&self) -> Result<Option<PathBuf>> {
        let path = self.root.join("vault-folder");
        if !path.exists() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(path)?;
        let folder = text.trim();
        if folder.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(folder)))
        }
    }

    /// Remember which folder this machine opens.
    pub fn save_folder(&self, folder: &Path) -> Result<()> {
        let mut bytes = folder.to_string_lossy().into_owned().into_bytes();
        bytes.push(b'\n');
        files::replace(&self.root.join("vault-folder"), &bytes)
    }

    /// Write the data key for later MCP calls. Unix mode is `0600`.
    pub fn save_session(&self, folder: &Path, dek: &Dek) -> Result<()> {
        let stored = SessionFile {
            folder: folder.to_string_lossy().into_owned(),
            dek: crypto::hex_encode(dek.as_bytes()),
        };
        let bytes = serde_json::to_vec(&stored).map_err(|error| Error::Bad(error.to_string()))?;
        files::replace(&self.session_path(), &bytes)
    }

    /// Data key from a previous unlock.
    pub fn load_session(&self) -> Result<Option<(PathBuf, Dek)>> {
        let path = self.session_path();
        if !path.exists() {
            return Ok(None);
        }
        let stored: SessionFile = serde_json::from_str(&std::fs::read_to_string(path)?)
            .map_err(|error| Error::Bad(error.to_string()))?;
        let bytes = crypto::hex_decode(&stored.dek)?;
        let dek_bytes: [u8; 32] = bytes
            .try_into()
            .map_err(|_| Error::Bad("session key".to_owned()))?;
        Ok(Some((
            PathBuf::from(stored.folder),
            Dek::from_bytes(dek_bytes),
        )))
    }

    /// Drop the unlocked key.
    pub fn clear_session(&self) -> Result<()> {
        let path = self.session_path();
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    /// Directory of approval requests.
    #[must_use]
    pub fn pending_dir(&self) -> PathBuf {
        self.root.join("vault-pending")
    }

    fn session_path(&self) -> PathBuf {
        self.root.join("vault-session.json")
    }
}

#[derive(Serialize, Deserialize)]
struct SessionFile {
    folder: String,
    dek: String,
}
