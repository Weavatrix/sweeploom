//! Vault jobs. Argon2 and sync run off the UI thread. Secrets stay out of the note.

use std::path::PathBuf;

use crossbeam_channel::{Receiver, Sender};

use sweeploom_vault::Layout;

#[path = "vault_clip.rs"]
mod clip;
#[path = "vault_jobs.rs"]
mod jobs;
#[path = "vault_poll.rs"]
mod poll;

#[cfg(test)]
#[path = "vault_ui_tests.rs"]
mod ui_tests;

pub(crate) use clip::token_name;

/// Form state for the Vault screen.
#[derive(Default)]
pub struct VaultScreen {
    /// Vault folder. Empty until remembered or typed.
    pub folder: String,
    /// Passphrase field. Cleared after a successful open.
    pub passphrase: String,
    /// Name for a new token.
    pub token_name: String,
    /// Secret for a new token. Cleared after it is stored.
    pub token_secret: String,
    /// Pin name.
    pub pin_name: String,
    /// Repo directory for the pin.
    pub pin_repo: String,
    /// Relative paths, separated by spaces.
    pub pin_paths: String,
    /// Last successful note.
    pub note: String,
    /// Last error.
    pub error: Option<String>,
    /// `name  kind` rows. No secrets.
    pub items: Vec<String>,
    /// `name  repo  paths` rows.
    pub pins: Vec<String>,
    /// True while a session file is present.
    pub unlocked: bool,
    /// Sync when the vault folder appears.
    pub watch: bool,
    loaded: bool,
    job: Option<Receiver<Outcome>>,
    watch_stop: Option<Sender<()>>,
    watch_rx: Option<Receiver<String>>,
    clip: Option<clip::Hold>,
}

enum Job {
    Create {
        folder: PathBuf,
        passphrase: String,
    },
    Unlock {
        folder: PathBuf,
        passphrase: String,
    },
    Token {
        name: String,
        secret: String,
    },
    Pin {
        name: String,
        repo: PathBuf,
        paths: Vec<String>,
    },
    Sync,
    BindPrf,
    UnlockPrf {
        folder: PathBuf,
    },
}

struct Snap {
    note: String,
    unlocked: bool,
    items: Vec<String>,
    pins: Vec<String>,
    clear_pass: bool,
    clear_secret: bool,
}

enum Outcome {
    Ready(Snap),
    Failed(String),
}

impl VaultScreen {
    /// Fill the folder and rows from app data once.
    pub(crate) fn load_saved(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if self.folder.trim().is_empty()
            && let Ok(Some(folder)) = Layout::current().folder()
        {
            self.folder = folder.display().to_string();
        }
        self.unlocked = Layout::current().load_session().ok().flatten().is_some();
        self.pins = jobs::pin_lines().unwrap_or_default();
        if let Some((folder, dek)) = Layout::current().load_session().ok().flatten() {
            self.items = jobs::item_lines(&folder, &dek).unwrap_or_default();
        }
    }

    /// True while create, unlock, or sync is still running.
    pub(crate) fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// True while a background vault task should keep the window repainting.
    pub(crate) fn poll(&mut self) -> bool {
        let working = poll::poll_job(self);
        poll::poll_watch(self);
        clip::poll(self);
        working || self.watch || self.clip.is_some()
    }

    /// Create a vault and open it.
    pub(crate) fn create(&mut self) {
        let Some(folder) = jobs::folder_of(&self.folder) else {
            self.error = Some("Folder required.".to_owned());
            return;
        };
        if self.passphrase.is_empty() {
            self.error = Some("Passphrase required.".to_owned());
            return;
        }
        jobs::launch(
            self,
            Job::Create {
                folder,
                passphrase: self.passphrase.clone(),
            },
        );
    }

    /// Open an existing vault.
    pub(crate) fn unlock(&mut self) {
        let Some(folder) = jobs::folder_of(&self.folder) else {
            self.error = Some("Folder required.".to_owned());
            return;
        };
        if self.passphrase.is_empty() {
            self.error = Some("Passphrase required.".to_owned());
            return;
        }
        jobs::launch(
            self,
            Job::Unlock {
                folder,
                passphrase: self.passphrase.clone(),
            },
        );
    }

    /// Drop the session key.
    pub(crate) fn lock(&mut self) {
        clip::discard(self);
        if let Err(error) = Layout::current().clear_session() {
            self.error = Some(error.to_string());
            return;
        }
        self.unlocked = false;
        self.items.clear();
        self.passphrase.clear();
        self.token_secret.clear();
        self.note = "Vault locked.".to_owned();
        self.error = None;
    }

    /// Bind the Mac passkey that opens this vault. The App Store edition does not open the sheet.
    pub(crate) fn bind_passkey(&mut self) {
        if crate::edition::STORE {
            self.error = Some("The passkey sheet is not in the App Store edition.".to_owned());
            return;
        }
        jobs::launch(self, Job::BindPrf);
    }

    /// Open the vault with the passkey stored for it.
    pub(crate) fn unlock_passkey(&mut self) {
        if crate::edition::STORE {
            self.error = Some("The passkey sheet is not in the App Store edition.".to_owned());
            return;
        }
        let Some(folder) = jobs::folder_of(&self.folder) else {
            self.error = Some("Folder required.".to_owned());
            return;
        };
        jobs::launch(self, Job::UnlockPrf { folder });
    }

    /// Copy one token to the clipboard. Passkey rows never reach this.
    pub(crate) fn copy_token(&mut self, name: &str) {
        clip::copy_token(self, name);
    }

    /// Store a token under the typed name.
    pub(crate) fn store_token(&mut self) {
        let name = self.token_name.trim().to_owned();
        if name.is_empty() || self.token_secret.is_empty() {
            self.error = Some("Token name and secret are required.".to_owned());
            return;
        }
        jobs::launch(
            self,
            Job::Token {
                name,
                secret: self.token_secret.clone(),
            },
        );
    }

    /// Remember a pin and update the encrypted index.
    pub(crate) fn pin(&mut self) {
        let name = self.pin_name.trim().to_owned();
        let repo = PathBuf::from(self.pin_repo.trim());
        let paths = split_paths(&self.pin_paths);
        if name.is_empty() || self.pin_repo.trim().is_empty() || paths.is_empty() {
            self.error = Some("Pin needs a name, a repo, and a relative path.".to_owned());
            return;
        }
        jobs::launch(self, Job::Pin { name, repo, paths });
    }

    /// Fast-forward every saved pin.
    pub(crate) fn sync(&mut self) {
        jobs::launch(self, Job::Sync);
    }

    /// Start or stop the attach watcher.
    pub(crate) fn set_watch(&mut self, on: bool) {
        self.watch = on;
        if on {
            poll::arm_watch(self);
        } else {
            self.watch_stop.take();
            self.watch_rx = None;
        }
    }
}

impl Drop for VaultScreen {
    fn drop(&mut self) {
        self.watch_stop.take();
        clip::discard(self);
    }
}

/// Split a pin-path field on whitespace.
#[must_use]
pub(crate) fn split_paths(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::split_paths;

    #[test]
    fn paths_split_on_whitespace() {
        assert_eq!(split_paths(" notes/a.txt\n.\t"), vec!["notes/a.txt", "."]);
        assert!(split_paths("  ").is_empty());
    }
}
