//! Pin cursors in app data. The vault folder stores only ciphertext.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::files;
use crate::session::Layout;
use crate::snap::{self, SyncReport};
use crate::store::{self, Dek};
use crate::{Error, Result};

static BUSY: Mutex<()> = Mutex::new(());

/// One saved pin. Paths are relative to `repo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinView {
    /// Pin name.
    pub name: String,
    /// Absolute repo path, as stored.
    pub repo: String,
    /// Relative paths, or `.` for the repo root.
    pub paths: Vec<String>,
}

/// Reports from one sync of the saved pins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncBatch {
    /// One report per pin that ran.
    pub reports: Vec<SyncReport>,
    /// True when a pin stopped because the two sides diverged.
    pub diverged: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct SavedPin {
    repo: String,
    snap: Option<String>,
    paths: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct PinFile {
    pins: BTreeMap<String, SavedPin>,
}

fn guard() -> std::sync::MutexGuard<'static, ()> {
    BUSY.lock().unwrap_or_else(PoisonError::into_inner)
}

fn pins_path(root: &Path) -> PathBuf {
    root.join("vault-pins.json")
}

fn outbox_path(root: &Path, name: &str) -> PathBuf {
    root.join("vault-outbox").join(format!("{name}.bin"))
}

fn load(root: &Path) -> Result<PinFile> {
    let path = pins_path(root);
    if !path.is_file() {
        return Ok(PinFile::default());
    }
    let text = std::fs::read_to_string(path)?;
    serde_json::from_str(&text).map_err(|error| Error::Bad(error.to_string()))
}

fn save(root: &Path, pins: &PinFile) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(pins).map_err(|error| Error::Bad(error.to_string()))?;
    files::replace(&pins_path(root), &bytes)
}

/// One display line: pin, action, and up to eight paths.
#[must_use]
pub fn format_report(report: &SyncReport) -> String {
    let names = report
        .paths
        .iter()
        .take(8)
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    if names.is_empty() {
        format!("{}\t{}", report.pin, report.action)
    } else {
        format!("{}\t{}\t{names}", report.pin, report.action)
    }
}

/// Saved pins. Empty when this machine has none.
pub fn list_pins() -> Result<Vec<PinView>> {
    let _hold = guard();
    let file = load(&Layout::current().root)?;
    Ok(file
        .pins
        .into_iter()
        .map(|(name, pin)| PinView {
            name,
            repo: pin.repo,
            paths: pin.paths,
        })
        .collect())
}

/// Remember a pin. The encrypted index updates only while the vault is open.
pub fn store_pin(name: &str, repo: &Path, paths: &[String]) -> Result<()> {
    let _hold = guard();
    if paths.is_empty() {
        return Err(Error::Bad("pin needs a relative path, or .".to_owned()));
    }
    let repo = std::fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());
    let layout = Layout::current();
    if let Some((folder, dek)) = layout.load_session()?
        && store::vault_file(&folder).is_file()
    {
        snap::set_pin(&folder, &dek, name, paths)?;
    }
    let mut pins = load(&layout.root)?;
    let snap = pins.pins.get(name).and_then(|pin| pin.snap.clone());
    pins.pins.insert(
        name.to_owned(),
        SavedPin {
            repo: repo.display().to_string(),
            snap,
            paths: paths.to_vec(),
        },
    );
    save(&layout.root, &pins)
}

/// Fast-forward every saved pin, or one named pin. Saves cursors either way.
pub fn sync_pins(folder: &Path, dek: &Dek, only: Option<&str>) -> Result<SyncBatch> {
    let _hold = guard();
    let root = Layout::current().root.clone();
    let mut pins = load(&root)?;
    let names: Vec<String> = pins
        .pins
        .keys()
        .filter(|name| only.is_none_or(|wanted| wanted == name.as_str()))
        .cloned()
        .collect();
    if names.is_empty() {
        return Err(Error::Bad("no pins".to_owned()));
    }
    let mut reports = Vec::new();
    let mut diverged = false;
    for name in names {
        let Some(saved) = pins.pins.get(&name).cloned() else {
            continue;
        };
        if step(&mut pins, folder, dek, &root, &name, &saved, &mut reports)? {
            diverged = true;
        }
    }
    save(&root, &pins)?;
    Ok(SyncBatch { reports, diverged })
}

fn step(
    pins: &mut PinFile,
    folder: &Path,
    dek: &Dek,
    root: &Path,
    name: &str,
    saved: &SavedPin,
    reports: &mut Vec<SyncReport>,
) -> Result<bool> {
    let repo = PathBuf::from(&saved.repo);
    let outbox = outbox_path(root, name);
    if !store::vault_file(folder).is_file() {
        reports.push(snap::enqueue(
            &outbox,
            dek,
            name,
            &repo,
            &saved.paths,
            saved.snap.as_deref(),
        )?);
        return Ok(false);
    }
    if let Some(drained) = snap::drain_outbox(folder, dek, &outbox)? {
        let stop = drained.action == "diverged";
        if !stop && let Some(pin) = pins.pins.get_mut(name) {
            pin.snap.clone_from(&drained.head);
        }
        reports.push(drained);
        if stop {
            return Ok(true);
        }
    }
    let cursor = pins.pins.get(name).and_then(|pin| pin.snap.clone());
    let report = snap::sync_repo(folder, dek, name, &repo, &saved.paths, cursor.as_deref())?;
    let stop = report.action == "diverged";
    if !stop && let Some(pin) = pins.pins.get_mut(name) {
        pin.snap.clone_from(&report.head);
    }
    reports.push(report);
    Ok(stop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::KdfParams;
    use crate::session::Layout;
    use crate::{create_with, set_app_data_override, unlock};

    struct Clean(PathBuf);

    impl Drop for Clean {
        fn drop(&mut self) {
            set_app_data_override(None);
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_pin_pushes_waits_and_then_applies() {
        let root = std::env::temp_dir().join(format!("sweeploom-pins-{}", std::process::id()));
        let _clean = Clean(root.clone());
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        set_app_data_override(Some(root.clone()));
        let folder = root.join("vault");
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join("notes")).unwrap();
        std::fs::write(repo.join("notes/plan.txt"), b"pin-body-one").unwrap();
        create_with(&folder, "test-pass-ok", KdfParams::FAST).unwrap();
        let dek = unlock(&folder, "test-pass-ok").unwrap();
        Layout::current().save_session(&folder, &dek).unwrap();
        store_pin("work", &repo, &["notes/plan.txt".to_owned()]).unwrap();
        let first = sync_pins(&folder, &dek, Some("work")).unwrap();
        assert_eq!(first.reports[0].action, "push");
        assert!(!first.diverged);
        let again = sync_pins(&folder, &dek, Some("work")).unwrap();
        assert_eq!(again.reports[0].action, "same");
        std::fs::write(repo.join("notes/plan.txt"), b"pin-body-two").unwrap();
        let away = root.join("vault-away");
        std::fs::rename(&folder, &away).unwrap();
        let waiting = sync_pins(&folder, &dek, Some("work")).unwrap();
        assert_eq!(waiting.reports[0].action, "waiting");
        let packed = std::fs::read(outbox_path(&root, "work")).unwrap();
        assert!(!packed.windows(12).any(|part| part == b"pin-body-two"));
        std::fs::rename(away, &folder).unwrap();
        let back = sync_pins(&folder, &dek, Some("work")).unwrap();
        assert_eq!(back.reports[0].action, "push");
        assert_eq!(back.reports[1].action, "same");
        assert!(list_pins().unwrap().iter().any(|pin| pin.name == "work"));
    }
}
