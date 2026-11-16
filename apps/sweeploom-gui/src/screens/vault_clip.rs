//! Token clipboard. The secret is cleared after 30 seconds if it is still there.
//! Passkey private keys are never copied. The secret is not written into the note.

use std::time::{Duration, Instant};

use sweeploom_vault::Layout;

use super::VaultScreen;

const CLEAR_AFTER: Duration = Duration::from_secs(30);

pub(super) struct Hold {
    secret: String,
    until: Instant,
}

/// First field when the row is a token. Passkey rows return none.
#[must_use]
pub(crate) fn token_name(row: &str) -> Option<&str> {
    let mut parts = row.split_whitespace();
    let name = parts.next()?;
    match parts.next() {
        Some("token") => Some(name),
        _ => None,
    }
}

pub(super) fn copy_token(screen: &mut VaultScreen, name: &str) {
    let secret = match load_secret(name) {
        Ok(secret) => secret,
        Err(message) => {
            screen.error = Some(message);
            return;
        }
    };
    match hold_secret(&secret) {
        Ok(hold) => {
            screen.clip = Some(hold);
            screen.error = None;
            screen.note = format!("Copied {name}. The clipboard clears in 30 seconds.");
        }
        Err(message) => screen.error = Some(message),
    }
}

pub(super) fn poll(screen: &mut VaultScreen) {
    let expired = screen.clip.as_ref().is_some_and(due);
    if !expired {
        return;
    }
    let Some(hold) = screen.clip.take() else {
        return;
    };
    screen.note = if clear_if_same(&hold.secret) {
        "Clipboard cleared.".to_owned()
    } else {
        "Clipboard left unchanged.".to_owned()
    };
}

pub(super) fn discard(screen: &mut VaultScreen) {
    if let Some(hold) = screen.clip.take() {
        clear_if_same(&hold.secret);
    }
}

fn due(hold: &Hold) -> bool {
    Instant::now() >= hold.until
}

fn load_secret(name: &str) -> Result<String, String> {
    let (folder, dek) = Layout::current()
        .load_session()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "vault is locked".to_owned())?;
    sweeploom_vault::token(&folder, &dek, name).map_err(|error| error.to_string())
}

fn hold_secret(secret: &str) -> Result<Hold, String> {
    let mut board =
        arboard::Clipboard::new().map_err(|_| "Could not use the clipboard.".to_owned())?;
    board
        .set_text(secret)
        .map_err(|_| "Could not use the clipboard.".to_owned())?;
    Ok(Hold {
        secret: secret.to_owned(),
        until: Instant::now() + CLEAR_AFTER,
    })
}

fn clear_if_same(secret: &str) -> bool {
    let Ok(mut board) = arboard::Clipboard::new() else {
        return false;
    };
    let Ok(current) = board.get_text() else {
        return false;
    };
    if !still_ours(&current, secret) {
        return false;
    }
    if board.set_text("").is_ok() && board.get_text().ok().as_deref() != Some(secret) {
        return true;
    }
    board.set_text(" ").is_ok()
}

fn still_ours(current: &str, secret: &str) -> bool {
    !secret.is_empty() && current == secret
}

#[cfg(test)]
mod tests {
    use super::{still_ours, token_name};

    #[test]
    fn copy_is_token_rows_only() {
        assert_eq!(token_name("openai  token"), Some("openai"));
        assert_eq!(token_name("site  passkey  example.com"), None);
        assert_eq!(token_name("token"), None);
    }

    #[test]
    fn clears_only_the_same_secret() {
        assert!(still_ours("gui-secret-value", "gui-secret-value"));
        assert!(!still_ours("someone-else", "gui-secret-value"));
        assert!(!still_ours("", ""));
    }
}
