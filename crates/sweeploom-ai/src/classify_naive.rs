//! Shared substring-classifier core used by the accuracy and with/without benches.
//!
//! `classify_legacy` and `classify_without` are **not** the same function.
//! They share leaf extraction and the pre-tightening secret rule, then diverge
//! on purpose: legacy is the old full `classify_name`; without is the cruder
//! agent improvisation. Equivalence of the shared prefix is locked below.

use crate::classify::{AiClass, classify_name, is_history, is_log, is_sqlite, leaf_name};

/// Pre-tightening secret rule: raw `contains` on token/password (false-positives docs).
pub(crate) fn is_naive_secret(leaf: &str) -> bool {
    leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
}

/// Common prefix: same leaf, then naive secret, then the bench-specific rest.
pub(crate) fn classify_naive_secret_then(
    name: &str,
    rest: impl FnOnce(&str) -> AiClass,
) -> AiClass {
    let leaf = leaf_name(name);
    if is_naive_secret(&leaf) {
        AiClass::Secret
    } else {
        rest(leaf.as_str())
    }
}

/// Snapshot of `classify_name` before the Secret/Cache/Context tightening.
pub(crate) fn classify_legacy(name: &str) -> AiClass {
    classify_naive_secret_then(name, |leaf| {
        if is_sqlite(leaf) {
            AiClass::Sqlite
        } else if is_legacy_cache(leaf) {
            AiClass::Cache
        } else if is_log(leaf) {
            AiClass::Log
        } else if is_history(leaf) {
            AiClass::History
        } else if is_legacy_settings(leaf) {
            AiClass::Settings
        } else {
            AiClass::Other
        }
    })
}

/// Substring classifier an agent improvises without SweepLoom.
pub(crate) fn classify_without(name: &str) -> AiClass {
    classify_naive_secret_then(name, |leaf| {
        if leaf.contains("cache") {
            AiClass::Cache
        } else if leaf.ends_with(".jsonl") || matches!(leaf, "history" | "projects" | "sessions") {
            AiClass::History
        } else {
            AiClass::Other
        }
    })
}

/// Legacy cache: exact residue names plus any `cache` substring (hits `cachet.json`).
fn is_legacy_cache(leaf: &str) -> bool {
    matches!(
        leaf,
        "cache"
            | "caches"
            | "cacheddata"
            | "tmp"
            | "temp"
            | "statsig"
            | "mcp-needs-auth-cache.json"
    ) || leaf.contains("cache")
}

/// Legacy settings: no `mcp.json` / `.mcp.json` (those arrived with the live tightening).
fn is_legacy_settings(leaf: &str) -> bool {
    leaf.contains("settings") || leaf.contains("config") || leaf == "argv.json"
}

/// Inlined pre-extract copies. Used only to prove the shared fns match the old bodies.
fn classify_legacy_oracle(name: &str) -> AiClass {
    let lower = name.replace('\\', "/").to_ascii_lowercase();
    let leaf = lower.rsplit('/').next().unwrap_or(lower.as_str());
    if leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
    {
        AiClass::Secret
    } else if leaf.ends_with(".sqlite")
        || leaf.ends_with(".sqlite3")
        || leaf.ends_with(".db")
        || leaf.ends_with(".db-wal")
        || leaf.ends_with(".db-shm")
        || leaf.ends_with(".vscdb")
        || leaf.contains(".vscdb")
    {
        AiClass::Sqlite
    } else if matches!(
        leaf,
        "cache"
            | "caches"
            | "cacheddata"
            | "tmp"
            | "temp"
            | "statsig"
            | "mcp-needs-auth-cache.json"
    ) || leaf.contains("cache")
    {
        AiClass::Cache
    } else if matches!(
        leaf,
        "log" | "logs" | "debug" | ".last-cleanup" | ".last-update-result.json"
    ) || leaf.ends_with(".log")
    {
        AiClass::Log
    } else if matches!(
        leaf,
        "history" | "history.jsonl" | "sessions" | "archived_sessions" | "transcripts" | "projects"
    ) || leaf.ends_with(".jsonl")
    {
        AiClass::History
    } else if leaf.contains("settings") || leaf.contains("config") || leaf == "argv.json" {
        AiClass::Settings
    } else {
        AiClass::Other
    }
}

fn classify_without_oracle(name: &str) -> AiClass {
    let lower = name.replace('\\', "/").to_ascii_lowercase();
    let leaf = lower.rsplit('/').next().unwrap_or(lower.as_str());
    if leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
    {
        AiClass::Secret
    } else if leaf.contains("cache") {
        AiClass::Cache
    } else if leaf.ends_with(".jsonl") || matches!(leaf, "history" | "projects" | "sessions") {
        AiClass::History
    } else {
        AiClass::Other
    }
}

const PROBES: &[&str] = &[
    ".credentials.json",
    "auth.json",
    "token.txt",
    "password.json",
    "password-reset.md",
    "secret.key",
    "foo.auth.json",
    "state.vscdb",
    "foo.sqlite",
    "foo.sqlite3",
    "foo.db",
    "foo.db-wal",
    "foo.db-shm",
    "mycache.sqlite",
    "cache",
    "caches",
    "CachedData",
    "tmp",
    "temp",
    "statsig",
    "mcp-needs-auth-cache.json",
    "cachet.json",
    "foo-cache-bar.json",
    "debug",
    "logs",
    "log",
    ".last-cleanup",
    ".last-update-result.json",
    "app.log",
    "history.jsonl",
    "history",
    "projects",
    "sessions",
    "archived_sessions",
    "transcripts",
    "foo.jsonl",
    "remote-settings.json",
    "argv.json",
    "config.toml",
    "mcp.json",
    ".mcp.json",
    "AGENTS.md",
    "always-on.mdc",
    "skills",
    "plugins",
    "rules",
    "unknown-blob.bin",
    "session-store.json",
    r"foo\bar\token.txt",
    r"C:\x\cache",
    "Skills",
    "",
];

#[test]
fn shared_naive_core_matches_oracles_and_keeps_intentional_gaps() {
    for name in PROBES {
        assert_eq!(
            classify_legacy(name),
            classify_legacy_oracle(name),
            "legacy shared ≠ oracle for {name}"
        );
        assert_eq!(
            classify_without(name),
            classify_without_oracle(name),
            "without shared ≠ oracle for {name}"
        );
        assert_eq!(
            is_naive_secret(&leaf_name(name)),
            classify_legacy_oracle(name) == AiClass::Secret,
            "naive secret prefix for {name}"
        );
        if classify_without_oracle(name) == AiClass::Secret {
            assert_eq!(classify_legacy_oracle(name), AiClass::Secret, "{name}");
        }
    }

    // Intentional: without is a coarser subset, not a second copy of legacy.
    assert_eq!(classify_legacy("state.vscdb"), AiClass::Sqlite);
    assert_eq!(classify_without("state.vscdb"), AiClass::Other);
    assert_eq!(classify_legacy("archived_sessions"), AiClass::History);
    assert_eq!(classify_without("archived_sessions"), AiClass::Other);
    assert_eq!(classify_legacy("debug"), AiClass::Log);
    assert_eq!(classify_without("debug"), AiClass::Other);
    assert_eq!(classify_legacy("argv.json"), AiClass::Settings);
    assert_eq!(classify_without("argv.json"), AiClass::Other);
    assert_eq!(classify_legacy("tmp"), AiClass::Cache);
    assert_eq!(classify_without("tmp"), AiClass::Other);
    assert_eq!(classify_legacy("mycache.sqlite"), AiClass::Sqlite);
    assert_eq!(classify_without("mycache.sqlite"), AiClass::Cache);

    // Intentional: live tightening vs both substring snapshots.
    assert_eq!(classify_name("password-reset.md"), AiClass::Other);
    assert_eq!(classify_legacy("password-reset.md"), AiClass::Secret);
    assert_eq!(classify_without("password-reset.md"), AiClass::Secret);
    assert_eq!(classify_name("cachet.json"), AiClass::Other);
    assert_eq!(classify_legacy("cachet.json"), AiClass::Cache);
    assert_eq!(classify_without("cachet.json"), AiClass::Cache);
    assert_eq!(classify_name("AGENTS.md"), AiClass::Context);
    assert_eq!(classify_legacy("AGENTS.md"), AiClass::Other);
    assert_eq!(classify_without("AGENTS.md"), AiClass::Other);
    assert_eq!(classify_name("mcp.json"), AiClass::Settings);
    assert_eq!(classify_legacy("mcp.json"), AiClass::Other);
    assert_eq!(classify_without("mcp.json"), AiClass::Other);
}
