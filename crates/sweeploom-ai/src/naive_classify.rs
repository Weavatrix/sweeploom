//! Shared naive substring classifier for the AI benches.
//!
//! `classify_bench` compares the current [`crate::classify::classify_name`]
//! against this as the pre-tightening "legacy" SweepLoom heuristic, and
//! `with_without_bench` compares it against this as what an agent improvises
//! without SweepLoom. Both benches want the same naive baseline; keeping one
//! copy stops them from silently drifting into two different heuristics.

use crate::classify::AiClass;

/// Leaf-only, lowercase, `contains()`-heavy classifier. Intentionally naive:
/// this is the baseline both benches compare the real classifier against.
#[must_use]
pub(crate) fn naive_classify(name: &str) -> AiClass {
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
