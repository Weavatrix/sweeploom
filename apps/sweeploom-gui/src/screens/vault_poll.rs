//! UI-thread polling for vault jobs and the attach watcher.

use crossbeam_channel::unbounded;

use super::{Outcome, VaultScreen, jobs};

pub(super) fn poll_job(screen: &mut VaultScreen) -> bool {
    let Some(rx) = screen.job.clone() else {
        return false;
    };
    match rx.try_recv() {
        Ok(Outcome::Ready(snap)) => apply(screen, snap),
        Ok(Outcome::Failed(error)) => {
            screen.error = Some(error);
            screen.job = None;
        }
        Err(crossbeam_channel::TryRecvError::Empty) => return true,
        Err(crossbeam_channel::TryRecvError::Disconnected) => {
            screen.error = Some("The vault task stopped before it finished.".to_owned());
            screen.job = None;
        }
    }
    false
}

pub(super) fn poll_watch(screen: &mut VaultScreen) {
    let Some(rx) = screen.watch_rx.clone() else {
        return;
    };
    if let Ok(note) = rx.try_recv() {
        screen.note = note;
    }
}

pub(super) fn arm_watch(screen: &mut VaultScreen) {
    if screen.watch_stop.is_some() {
        return;
    }
    let (stop_tx, stop_rx) = crossbeam_channel::bounded(1);
    let (tx, rx) = unbounded();
    let spawned = std::thread::Builder::new()
        .name("sweeploom-vault-watch".into())
        .spawn(move || jobs::watch_loop(stop_rx, tx));
    if spawned.is_err() {
        screen.watch = false;
        screen.error = Some("Could not watch the vault folder.".to_owned());
        return;
    }
    screen.watch_stop = Some(stop_tx);
    screen.watch_rx = Some(rx);
}

fn apply(screen: &mut VaultScreen, snap: super::Snap) {
    if snap.clear_pass {
        screen.passphrase.clear();
    }
    if snap.clear_secret {
        screen.token_secret.clear();
    }
    screen.note = snap.note;
    screen.unlocked = snap.unlocked;
    screen.items = snap.items;
    screen.pins = snap.pins;
    screen.error = None;
    screen.job = None;
}
