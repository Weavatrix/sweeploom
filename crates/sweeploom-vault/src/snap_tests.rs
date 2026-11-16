use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::crypto::KdfParams;
use crate::store::{create_with, unlock};

fn scratch() -> std::path::PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let id = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("sweeploom-snap-{}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn vault(root: &Path) -> (PathBuf, Dek) {
    let folder = root.join("vault");
    create_with(&folder, "test-pass-ok", KdfParams::FAST).unwrap();
    let dek = unlock(&folder, "test-pass-ok").unwrap();
    (folder, dek)
}

fn write(repo: &Path, rel: &str, body: &str) {
    let path = repo.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

#[test]
fn push_hides_bytes_and_an_older_tree_fast_forwards() {
    let root = scratch();
    let (folder, dek) = vault(&root);
    let repo = root.join("repo");
    write(&repo, "notes/plan.txt", "version-one-distinctive");
    write(&repo, ".git/config", "gitdir: leak");
    write(&repo, ".env", "TOKEN=super-secret-file");
    let paths = vec![".".to_owned()];
    let first = sync_repo(&folder, &dek, "app", &repo, &paths, None).unwrap();
    assert_eq!(first.action, "push");
    assert_eq!(first.paths, vec!["notes/plan.txt".to_owned()]);
    let disk = std::fs::read(folder.join("snap.idx")).unwrap();
    let text = String::from_utf8_lossy(&disk);
    assert!(!text.contains("version-one-distinctive"));
    assert!(!text.contains("notes/plan.txt"));
    assert!(!text.contains("super-secret-file"));
    let copy = root.join("copy");
    write(&copy, "notes/plan.txt", "version-one-distinctive");
    let same = sync_repo(&folder, &dek, "app", &copy, &paths, first.head.as_deref()).unwrap();
    assert_eq!(same.action, "same");
    write(&repo, "notes/plan.txt", "version-two-distinctive");
    let pushed = sync_repo(&folder, &dek, "app", &repo, &paths, first.head.as_deref()).unwrap();
    assert_eq!(pushed.action, "push");
    let pulled = sync_repo(&folder, &dek, "app", &copy, &paths, first.head.as_deref()).unwrap();
    assert_eq!(pulled.action, "pull");
    let got = std::fs::read_to_string(copy.join("notes/plan.txt")).unwrap();
    assert_eq!(got, "version-two-distinctive");
    assert!(!copy.join(".env").exists());
    assert!(!copy.join(".git").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_fork_writes_nothing() {
    let root = scratch();
    let (folder, dek) = vault(&root);
    let repo = root.join("repo");
    let paths = vec!["a.txt".to_owned()];
    write(&repo, "a.txt", "v1");
    let first = sync_repo(&folder, &dek, "app", &repo, &paths, None).unwrap();
    write(&repo, "a.txt", "v2");
    let second = sync_repo(&folder, &dek, "app", &repo, &paths, first.head.as_deref()).unwrap();
    assert_eq!(second.action, "push");
    write(&repo, "a.txt", "fork");
    let stopped = sync_repo(&folder, &dek, "app", &repo, &paths, first.head.as_deref()).unwrap();
    assert_eq!(stopped.action, "diverged");
    assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "fork");
    let other = root.join("other");
    write(&other, "a.txt", "v2");
    let same = sync_repo(&folder, &dek, "app", &other, &paths, second.head.as_deref()).unwrap();
    assert_eq!(same.action, "same");
    assert_eq!(std::fs::read_to_string(other.join("a.txt")).unwrap(), "v2");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_outbox_applies_when_the_folder_is_back() {
    let root = scratch();
    let (folder, dek) = vault(&root);
    let repo = root.join("repo");
    let paths = vec!["a.txt".to_owned()];
    write(&repo, "a.txt", "v1");
    let first = sync_repo(&folder, &dek, "app", &repo, &paths, None).unwrap();
    write(&repo, "a.txt", "queued-body");
    let outbox = root.join("out.bin");
    let waiting = enqueue(&outbox, &dek, "app", &repo, &paths, first.head.as_deref()).unwrap();
    assert_eq!(waiting.action, "waiting");
    let raw = std::fs::read(&outbox).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains("queued-body"));
    let drained = drain_outbox(&folder, &dek, &outbox).unwrap().unwrap();
    assert_eq!(drained.action, "push");
    assert!(!outbox.exists());
    let copy = root.join("copy");
    write(&copy, "a.txt", "v1");
    let pulled = sync_repo(&folder, &dek, "app", &copy, &paths, first.head.as_deref()).unwrap();
    assert_eq!(pulled.action, "pull");
    assert_eq!(
        std::fs::read_to_string(copy.join("a.txt")).unwrap(),
        "queued-body"
    );
    let _ = std::fs::remove_dir_all(root);
}
