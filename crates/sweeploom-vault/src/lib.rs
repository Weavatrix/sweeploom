//! Local encrypted vault. The folder holds ciphertext. A token leaves only
//! after a person approves on this machine. A passkey private key never does.
//!
//! Unlocking writes the data key into the app-data session file (mode `0600`).
//! That file is the unlocked state. The vault folder itself stays encrypted.
//! A platform passkey PRF output can unwrap the same data key. Pinned repo
//! files are stored as ciphertext and move only by fast-forward.

#![cfg_attr(not(test), warn(missing_docs))]

mod consent;
mod crypto;
mod files;
mod passkey;
mod pins;
mod prf_sheet;
mod session;
mod snap;
mod snap_plan;
mod snap_tree;
mod store;

pub use consent::{Pending, approve, deny, pending, submit, wait};
pub use crypto::KdfParams;
pub use pins::{PinView, SyncBatch, format_report, list_pins, store_pin, sync_pins};
pub use prf_sheet::{PrfOverride, bind_platform_prf, set_prf_override, unlock_platform_prf};
pub use session::{Layout, set_app_data_override};
pub use snap::{SyncReport, drain_outbox, enqueue, set_pin, sync_repo};
pub use store::{
    Dek, ItemView, PasskeyCreated, PrfView, UNLOCK_RP, bind_prf, create, create_passkey,
    create_with, items, new_prf_salt, prf_view, put_token, sign_passkey, token, unlock, unlock_prf,
    vault_file,
};

/// Vault error. Decrypt failures share one message.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No vault file in the folder.
    #[error("vault file is missing")]
    Missing,
    /// Passphrase did not open the vault.
    #[error("passphrase refused")]
    Passphrase,
    /// No unlocked session on this machine.
    #[error("vault is locked")]
    Locked,
    /// Name is not in the vault.
    #[error("unknown item {0}")]
    Unknown(String),
    /// The named item is not a token.
    #[error("item {0} is not a token")]
    NotToken(String),
    /// The named item is not a passkey.
    #[error("item {0} is not a passkey")]
    NotPasskey(String),
    /// Name already stored.
    #[error("item already exists")]
    Exists,
    /// Person denied the pending call.
    #[error("approval denied")]
    Denied,
    /// Nobody approved before the wait ended.
    #[error("approval timed out")]
    Timeout,
    /// Caller input or vault bytes are unusable.
    #[error("{0}")]
    Bad(String),
    /// Filesystem failure.
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

/// Result alias.
pub type Result<T> = std::result::Result<T, Error>;
