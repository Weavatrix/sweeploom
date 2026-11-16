use std::time::Duration;

use super::*;
use crate::consent;
use crate::crypto::KdfParams;
use crate::session::Layout;

fn scratch() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let id = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("sweeploom-vault-{}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn token_roundtrip_hides_the_secret_on_disk() {
    let root = scratch();
    let folder = root.join("vault");
    create_with(&folder, "test-pass-ok", KdfParams::FAST).unwrap();
    let dek = unlock(&folder, "test-pass-ok").unwrap();
    put_token(&folder, &dek, "openai", "super-secret-token").unwrap();
    let raw = std::fs::read_to_string(vault_file(&folder)).unwrap();
    assert!(!raw.contains("super-secret-token"));
    assert_eq!(
        token(&folder, &dek, "openai").unwrap(),
        "super-secret-token"
    );
    assert!(unlock(&folder, "wrong-pass").is_err());
    let view = items(&folder, &dek).unwrap();
    let text = serde_json::to_string(&view).unwrap();
    assert!(!text.contains("super-secret-token"));
    assert_eq!(view[0].kind, "token");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn passkey_public_view_can_sign() {
    let root = scratch();
    let folder = root.join("vault");
    create_with(&folder, "test-pass-ok", KdfParams::FAST).unwrap();
    let dek = unlock(&folder, "test-pass-ok").unwrap();
    let created = create_passkey(&folder, &dek, "gpt", "chatgpt.com", "ada@example.com").unwrap();
    assert!(!created.public_cose.is_empty());
    assert!(created.credential_id.len() > 10);
    let listed = serde_json::to_string(&items(&folder, &dek).unwrap()).unwrap();
    assert!(!listed.contains("private"));
    assert!(sign_passkey(&folder, &dek, "gpt", b"challenge").is_ok());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn approval_gates_the_wait() {
    let root = scratch();
    let dir = root.join("pending");
    let id = consent::submit(&dir, "token", "openai", "reveal openai").unwrap();
    let watch = dir.clone();
    let copy = id.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(40));
        consent::approve(&watch, &copy).unwrap();
    });
    consent::wait(&dir, &id, Duration::from_secs(2)).unwrap();
    assert!(consent::pending(&dir).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn session_reopens_the_same_folder() {
    let root = scratch();
    let folder = root.join("vault");
    create_with(&folder, "test-pass-ok", KdfParams::FAST).unwrap();
    let dek = unlock(&folder, "test-pass-ok").unwrap();
    put_token(&folder, &dek, "openai", "super-secret-token").unwrap();
    let layout = Layout {
        root: root.join("app"),
    };
    layout.save_session(&folder, &dek).unwrap();
    let (saved, loaded) = layout.load_session().unwrap().unwrap();
    assert_eq!(saved, folder);
    assert_eq!(
        token(&saved, &loaded, "openai").unwrap(),
        "super-secret-token"
    );
    layout.clear_session().unwrap();
    assert!(layout.load_session().unwrap().is_none());
    let _ = std::fs::remove_dir_all(root);
}
