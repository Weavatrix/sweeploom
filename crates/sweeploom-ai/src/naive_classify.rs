//! Naive substring classifiers used only by benchmark tests.

use crate::classify::{path_leaf_name, AiClass};

fn naive_secret_leaf(leaf: &str) -> bool {
    leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
}

/// Snapshot of `classify_name` before the Secret/Cache/Context tightening.
pub fn classify_legacy(name: &str) -> AiClass {
    let leaf = path_leaf_name(name);
    let leaf = leaf.as_str();
    if naive_secret_leaf(leaf) {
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

/// Substring classifier an agent improvises without SweepLoom.
pub fn classify_without(name: &str) -> AiClass {
    let leaf = path_leaf_name(name);
    let leaf = leaf.as_str();
    if naive_secret_leaf(leaf) {
        AiClass::Secret
    } else if leaf.contains("cache") {
        AiClass::Cache
    } else if leaf.ends_with(".jsonl") || matches!(leaf, "history" | "projects" | "sessions") {
        AiClass::History
    } else {
        AiClass::Other
    }
}
