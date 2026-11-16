//! `sweeploom vault` — create a folder vault and approve MCP calls.

use std::path::PathBuf;

use sweeploom_vault::{Layout, create, items, put_token, unlock};

#[path = "cmd_vault_prf.rs"]
mod prf;
#[path = "cmd_vault_sync.rs"]
mod sync;

pub fn run(args: impl Iterator<Item = String>) {
    let args: Vec<String> = args.collect();
    let result = match args.first().map(String::as_str) {
        Some("init") => init(args.get(1)),
        Some("unlock") => unlock_cmd(args.get(1)),
        Some("lock") => lock(),
        Some("put-token") => put(args.get(1)),
        Some("items") => list_items(),
        Some("pending") => list_pending(),
        Some("approve") => decide(args.get(1), true),
        Some("deny") => decide(args.get(1), false),
        Some("pin") => sync::pin(&args[1..]),
        Some("sync") => sync::sync(args.get(1)),
        Some("watch") => sync::watch(),
        Some("bind-prf") => prf::bind(args.get(1)),
        Some("unlock-prf") => prf::unlock(args.get(1)),
        _ => Err(sweeploom_vault::Error::Bad(help().to_owned())),
    };
    if let Err(error) = result {
        eprintln!("sweeploom vault: {error}");
        std::process::exit(1);
    }
}

fn help() -> &'static str {
    "\
usage:
  sweeploom vault init [folder]
  sweeploom vault unlock [folder]
  sweeploom vault lock
  sweeploom vault put-token <name>
  sweeploom vault items
  sweeploom vault pending
  sweeploom vault approve <id>
  sweeploom vault deny <id>
  sweeploom vault pin <name> <repo> <relative-path>...
  sweeploom vault sync [name]
  sweeploom vault watch
  sweeploom vault bind-prf
  sweeploom vault unlock-prf [folder]
Passphrase: prompt, or stdin when not a terminal.
SWEEPLOOM_VAULT_PASSPHRASE and SWEEPLOOM_VAULT_SECRET are local overrides.
sync fast-forwards pinned files. It stops when the two sides diverge.
watch syncs when the vault folder appears. bind-prf opens the system passkey sheet."
}

fn init(folder: Option<&String>) -> sweeploom_vault::Result<()> {
    let folder = folder_arg(folder)?;
    let passphrase = read_passphrase();
    create(&folder, &passphrase)?;
    Layout::current().save_folder(&folder)?;
    println!("vault created");
    Ok(())
}

fn unlock_cmd(folder: Option<&String>) -> sweeploom_vault::Result<()> {
    let layout = Layout::current();
    let folder = match folder {
        Some(path) => PathBuf::from(path),
        None => layout.folder()?.ok_or_else(|| {
            sweeploom_vault::Error::Bad("pass a folder or run vault init".to_owned())
        })?,
    };
    let dek = unlock(&folder, &read_passphrase())?;
    layout.save_folder(&folder)?;
    layout.save_session(&folder, &dek)?;
    println!("vault unlocked");
    Ok(())
}

fn lock() -> sweeploom_vault::Result<()> {
    Layout::current().clear_session()?;
    println!("vault locked");
    Ok(())
}

fn put(name: Option<&String>) -> sweeploom_vault::Result<()> {
    let name = name.ok_or_else(|| sweeploom_vault::Error::Bad("name required".to_owned()))?;
    let (folder, dek) = open_session()?;
    put_token(&folder, &dek, name, &read_secret())?;
    println!("token stored");
    Ok(())
}

fn list_items() -> sweeploom_vault::Result<()> {
    let (folder, dek) = open_session()?;
    for item in items(&folder, &dek)? {
        match item.rp_id {
            Some(rp) => println!("{}\t{}\t{rp}", item.name, item.kind),
            None => println!("{}\t{}", item.name, item.kind),
        }
    }
    Ok(())
}

fn list_pending() -> sweeploom_vault::Result<()> {
    for row in sweeploom_vault::pending(&Layout::current().pending_dir())? {
        println!("{}\t{}\t{}\t{}", row.id, row.op, row.name, row.detail);
    }
    Ok(())
}

fn decide(id: Option<&String>, allow: bool) -> sweeploom_vault::Result<()> {
    let id = id.ok_or_else(|| sweeploom_vault::Error::Bad("id required".to_owned()))?;
    let dir = Layout::current().pending_dir();
    if allow {
        sweeploom_vault::approve(&dir, id)?;
        println!("approved {id}");
    } else {
        sweeploom_vault::deny(&dir, id)?;
        println!("denied {id}");
    }
    Ok(())
}

pub(super) fn open_session() -> sweeploom_vault::Result<(PathBuf, sweeploom_vault::Dek)> {
    Layout::current()
        .load_session()?
        .ok_or(sweeploom_vault::Error::Locked)
}

fn folder_arg(folder: Option<&String>) -> sweeploom_vault::Result<PathBuf> {
    folder
        .map(|path| PathBuf::from(path.as_str()))
        .or_else(|| Layout::current().folder().ok().flatten())
        .ok_or_else(|| sweeploom_vault::Error::Bad("folder required".to_owned()))
}

fn read_passphrase() -> String {
    if let Ok(value) = std::env::var("SWEEPLOOM_VAULT_PASSPHRASE")
        && !value.is_empty()
    {
        return value;
    }
    if std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        return rpassword::prompt_password("Vault passphrase: ").unwrap_or_default();
    }
    read_line()
}

fn read_secret() -> String {
    if let Ok(value) = std::env::var("SWEEPLOOM_VAULT_SECRET")
        && !value.is_empty()
    {
        return value;
    }
    read_line()
}

fn read_line() -> String {
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    if line.ends_with('\n') {
        line.pop();
        if line.ends_with('\r') {
            line.pop();
        }
    }
    line
}
