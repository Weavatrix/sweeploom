//! Vault MCP tools. A token or a new passkey waits for a person on this machine.
//! `confirm=true` is not an argument. The private key is never returned.

use std::time::Duration;

use mcport::ToolError;
use sweeploom_vault::{Layout, create_passkey, items, token};

/// List vault items. Names and passkey sites only. No secrets. A locked vault returns locked=true.
#[mcport::tool(read_only)]
pub(crate) fn vault_items() -> Result<String, ToolError> {
    let layout = Layout::current();
    let Some((folder, dek)) = layout.load_session().map_err(tool_err)? else {
        let folder = layout.folder().map_err(tool_err)?;
        return json(&serde_json::json!({
            "locked": true,
            "folder": folder.map(|path| path.display().to_string()),
        }));
    };
    let rows = items(&folder, &dek).map_err(tool_err)?;
    json(&serde_json::json!({
        "locked": false,
        "folder": folder.display().to_string(),
        "items": rows,
    }))
}

/// Return one stored token. Blocks until a person runs `sweeploom vault approve` on this machine. There is no confirm argument. Passkey private keys are never returned.
#[mcport::tool]
pub(crate) fn vault_token(name: String) -> Result<String, ToolError> {
    let (folder, dek) = session()?;
    let _ = token(&folder, &dek, &name).map_err(tool_err)?;
    let detail = format!("reveal token {name}");
    approve("token", &name, &detail)?;
    let secret = token(&folder, &dek, &name).map_err(tool_err)?;
    json(&serde_json::json!({ "name": name, "token": secret }))
}

/// Create a P-256 passkey in the vault for a site such as chatgpt.com. Blocks until a person approves on this machine. Returns the public key only. Does not register the passkey with the site.
#[mcport::tool]
pub(crate) fn vault_create_passkey(
    name: String,
    rp_id: String,
    user_name: String,
) -> Result<String, ToolError> {
    let (folder, dek) = session()?;
    if rp_id.contains("://") || rp_id.is_empty() || user_name.is_empty() {
        return Err(ToolError::new(
            "rp_id is a domain such as chatgpt.com, and user_name is required",
        ));
    }
    if items(&folder, &dek)
        .map_err(tool_err)?
        .iter()
        .any(|item| item.name == name)
    {
        return Err(ToolError::new("item already exists"));
    }
    let detail = format!("create passkey {name} for {rp_id} ({user_name})");
    approve("passkey", &name, &detail)?;
    let created = create_passkey(&folder, &dek, &name, &rp_id, &user_name).map_err(tool_err)?;
    json(&created)
}

fn session() -> Result<(std::path::PathBuf, sweeploom_vault::Dek), ToolError> {
    Layout::current()
        .load_session()
        .map_err(tool_err)?
        .ok_or_else(|| ToolError::new("vault is locked; run sweeploom vault unlock"))
}

fn approve(op: &str, name: &str, detail: &str) -> Result<(), ToolError> {
    let dir = Layout::current().pending_dir();
    let id = sweeploom_vault::submit(&dir, op, name, detail).map_err(tool_err)?;
    eprintln!("sweeploom vault: waiting for approval {id} ({detail})");
    sweeploom_vault::wait(&dir, &id, wait_budget()).map_err(tool_err)
}

fn wait_budget() -> Duration {
    if let Some(millis) = WAIT_MS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
    {
        return Duration::from_millis(*millis);
    }
    std::env::var("SWEEPLOOM_VAULT_WAIT_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .map(Duration::from_millis)
        .unwrap_or(Duration::from_secs(120))
}

static WAIT_MS: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);

/// Tests shorten the approval wait without writing the process environment.
#[cfg(test)]
pub(crate) fn set_wait_ms(millis: Option<u64>) {
    *WAIT_MS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = millis;
}

fn tool_err(error: sweeploom_vault::Error) -> ToolError {
    ToolError::new(error.to_string())
}

fn json<T: serde::Serialize>(value: &T) -> Result<String, ToolError> {
    serde_json::to_string_pretty(value).map_err(|error| ToolError::new(error.to_string()))
}

#[cfg(test)]
pub(crate) fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
