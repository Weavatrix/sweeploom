//! Background vault work: open, store, sync, and the attach watcher.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};

use sweeploom_vault::{
    Layout, UNLOCK_RP, bind_platform_prf, format_report, items, list_pins, put_token, store_pin,
    sync_pins, unlock_platform_prf, vault_file,
};

use super::{Job, Outcome, Snap, VaultScreen};

pub(super) fn folder_of(text: &str) -> Option<PathBuf> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

pub(super) fn launch(screen: &mut VaultScreen, job: Job) {
    if screen.job.is_some() {
        return;
    }
    let (tx, rx) = unbounded();
    let spawned = std::thread::Builder::new()
        .name("sweeploom-vault".into())
        .spawn(move || {
            let _ = tx.send(execute(job));
        });
    if let Err(error) = spawned {
        screen.error = Some(error.to_string());
        return;
    }
    screen.error = None;
    screen.job = Some(rx);
}

pub(super) fn execute(job: Job) -> Outcome {
    let result = match job {
        Job::Create { folder, passphrase } => open_new(&folder, &passphrase, true),
        Job::Unlock { folder, passphrase } => open_new(&folder, &passphrase, false),
        Job::Token { name, secret } => store_named(&name, &secret),
        Job::Pin { name, repo, paths } => remember(&name, &repo, &paths),
        Job::Sync => sync_all(),
        Job::BindPrf => bind_passkey(),
        Job::UnlockPrf { folder } => open_passkey(&folder),
    };
    match result {
        Ok(snap) => Outcome::Ready(snap),
        Err(error) => Outcome::Failed(error.to_string()),
    }
}

pub(super) fn item_lines(
    folder: &Path,
    dek: &sweeploom_vault::Dek,
) -> sweeploom_vault::Result<Vec<String>> {
    Ok(items(folder, dek)?
        .into_iter()
        .map(|item| match item.rp_id {
            Some(rp) => format!("{}  {}  {rp}", item.name, item.kind),
            None => format!("{}  {}", item.name, item.kind),
        })
        .collect())
}

pub(super) fn pin_lines() -> sweeploom_vault::Result<Vec<String>> {
    Ok(list_pins()?
        .into_iter()
        .map(|pin| format!("{}  {}  {}", pin.name, pin.repo, pin.paths.join(" ")))
        .collect())
}

pub(super) fn watch_loop(stop: Receiver<()>, tx: Sender<String>) {
    let mut attached = false;
    loop {
        if stop.try_recv() != Err(crossbeam_channel::TryRecvError::Empty) {
            break;
        }
        tick(&mut attached, &tx);
        if !matches!(
            stop.recv_timeout(Duration::from_secs(2)),
            Err(crossbeam_channel::RecvTimeoutError::Timeout)
        ) {
            break;
        }
    }
}

fn open_new(folder: &Path, passphrase: &str, creating: bool) -> sweeploom_vault::Result<Snap> {
    if creating {
        sweeploom_vault::create(folder, passphrase)?;
    }
    let dek = sweeploom_vault::unlock(folder, passphrase)?;
    let layout = Layout::current();
    layout.save_folder(folder)?;
    layout.save_session(folder, &dek)?;
    finish(
        if creating {
            "Vault created."
        } else {
            "Vault unlocked."
        },
        true,
        false,
    )
}

fn store_named(name: &str, secret: &str) -> sweeploom_vault::Result<Snap> {
    let (folder, dek) = session()?;
    put_token(&folder, &dek, name, secret)?;
    finish("Token stored.", false, true)
}

fn remember(name: &str, repo: &Path, paths: &[String]) -> sweeploom_vault::Result<Snap> {
    store_pin(name, repo, paths)?;
    finish("Pin stored.", false, false)
}

fn bind_passkey() -> sweeploom_vault::Result<Snap> {
    let (folder, dek) = session()?;
    bind_platform_prf(&folder, &dek, UNLOCK_RP)?;
    finish("Passkey unlock stored.", false, false)
}

fn open_passkey(folder: &Path) -> sweeploom_vault::Result<Snap> {
    let dek = unlock_platform_prf(folder)?;
    let layout = Layout::current();
    layout.save_folder(folder)?;
    layout.save_session(folder, &dek)?;
    finish("Vault unlocked with passkey.", true, false)
}

fn sync_all() -> sweeploom_vault::Result<Snap> {
    let (folder, dek) = session()?;
    let batch = sync_pins(&folder, &dek, None)?;
    let mut lines: Vec<String> = batch.reports.iter().map(format_report).collect();
    if batch.diverged {
        lines.push("sync diverged; nothing was overwritten".to_owned());
        return Err(sweeploom_vault::Error::Bad(lines.join("\n")));
    }
    let note = if lines.is_empty() {
        "Nothing to sync.".to_owned()
    } else {
        lines.join("\n")
    };
    finish_note(note, false, false)
}

fn finish(note: &str, clear_pass: bool, clear_secret: bool) -> sweeploom_vault::Result<Snap> {
    finish_note(note.to_owned(), clear_pass, clear_secret)
}

fn finish_note(
    note: String,
    clear_pass: bool,
    clear_secret: bool,
) -> sweeploom_vault::Result<Snap> {
    let opened = session().ok();
    let rows = opened
        .as_ref()
        .map(|(folder, dek)| item_lines(folder, dek))
        .transpose()?
        .unwrap_or_default();
    Ok(Snap {
        note,
        unlocked: opened.is_some(),
        items: rows,
        pins: pin_lines()?,
        clear_pass,
        clear_secret,
    })
}

fn session() -> sweeploom_vault::Result<(PathBuf, sweeploom_vault::Dek)> {
    Layout::current()
        .load_session()?
        .ok_or(sweeploom_vault::Error::Locked)
}

fn tick(attached: &mut bool, tx: &Sender<String>) {
    let Some((folder, dek)) = Layout::current().load_session().ok().flatten() else {
        *attached = false;
        return;
    };
    let ready = vault_file(&folder).is_file();
    if ready && !*attached {
        let _ = tx.send(attach_note(&folder, &dek));
    } else if !ready && *attached {
        let _ = tx.send("Vault folder detached.".to_owned());
    }
    *attached = ready;
}

fn attach_note(folder: &Path, dek: &sweeploom_vault::Dek) -> String {
    match sync_pins(folder, dek, None) {
        Ok(batch) => {
            let mut lines = vec!["Vault folder attached.".to_owned()];
            lines.extend(batch.reports.iter().map(format_report));
            if batch.diverged {
                lines.push("sync diverged; nothing was overwritten".to_owned());
            }
            lines.join("\n")
        }
        Err(error) => error.to_string(),
    }
}
