//! Legacy and naive classifiers shared by benchmark tests.

use crate::classify::{leaf_name, AiClass};

/// Gold labels for classify accuracy bench.
pub(crate) const GOLD: &[(&str, AiClass)] = &[
    (".credentials.json", AiClass::Secret),
    ("auth.json", AiClass::Secret),
    ("token.txt", AiClass::Secret),
    ("password.json", AiClass::Secret),
    ("password-reset.md", AiClass::Other),
    ("state.vscdb", AiClass::Sqlite),
    ("foo.sqlite", AiClass::Sqlite),
    ("foo.db-wal", AiClass::Sqlite),
    ("cache", AiClass::Cache),
    ("CachedData", AiClass::Cache),
    ("mcp-needs-auth-cache.json", AiClass::Cache),
    ("statsig", AiClass::Cache),
    ("tmp", AiClass::Cache),
    ("cachet.json", AiClass::Other),
    ("debug", AiClass::Log),
    (".last-cleanup", AiClass::Log),
    ("logs", AiClass::Log),
    ("history.jsonl", AiClass::History),
    ("projects", AiClass::History),
    ("archived_sessions", AiClass::History),
    ("transcripts", AiClass::History),
    ("remote-settings.json", AiClass::Settings),
    ("argv.json", AiClass::Settings),
    ("config.toml", AiClass::Settings),
    ("AGENTS.md", AiClass::Context),
    ("always-on.mdc", AiClass::Context),
    ("skills", AiClass::Context),
    ("plugins", AiClass::Context),
    ("unknown-blob.bin", AiClass::Other),
    ("session-store.json", AiClass::Other),
];

/// Substring secret rules before segment-aware tightening (legacy + without).
#[must_use]
fn legacy_loose_is_secret(leaf: &str) -> bool {
    leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
}

/// Snapshot of `classify_name` before the Secret/Cache/Context tightening.
#[must_use]
pub(crate) fn classify_legacy(name: &str) -> AiClass {
    let leaf = leaf_name(name);
    let leaf = leaf.as_str();
    if legacy_loose_is_secret(leaf) {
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
#[must_use]
pub(crate) fn classify_without(name: &str) -> AiClass {
    let leaf = leaf_name(name);
    let leaf = leaf.as_str();
    if legacy_loose_is_secret(leaf) {
        AiClass::Secret
    } else if leaf.contains("cache") {
        AiClass::Cache
    } else if leaf.ends_with(".jsonl") || matches!(leaf, "history" | "projects" | "sessions") {
        AiClass::History
    } else {
        AiClass::Other
    }
}

#[cfg(test)]
mod proof {
    use super::*;
    use super::GOLD;
    use crate::gold::GOLD_STORE;

    fn inline_loose_is_secret(leaf: &str) -> bool {
        leaf.contains("credential")
            || leaf.contains("secret")
            || leaf.contains("token")
            || leaf.contains("password")
            || leaf.contains(".auth")
            || leaf == "auth.json"
    }

    fn inline_classify_legacy(name: &str) -> AiClass {
        let lower = name.replace('\\', "/").to_ascii_lowercase();
        let leaf = lower.rsplit('/').next().unwrap_or(lower.as_str());
        if inline_loose_is_secret(leaf) {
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

    fn inline_classify_without(name: &str) -> AiClass {
        let lower = name.replace('\\', "/").to_ascii_lowercase();
        let leaf = lower.rsplit('/').next().unwrap_or(lower.as_str());
        if inline_loose_is_secret(leaf) {
            AiClass::Secret
        } else if leaf.contains("cache") {
            AiClass::Cache
        } else if leaf.ends_with(".jsonl") || matches!(leaf, "history" | "projects" | "sessions") {
            AiClass::History
        } else {
            AiClass::Other
        }
    }

    #[test]
    fn shared_baseline_matches_prior_inline_duplicates() {
        let mut names: Vec<&str> = GOLD.iter().map(|(name, _)| *name).collect();
        for leaf in GOLD_STORE {
            if !names.contains(&leaf.name) {
                names.push(leaf.name);
            }
        }
        for name in names {
            assert_eq!(
                classify_legacy(name),
                inline_classify_legacy(name),
                "legacy {name}"
            );
            assert_eq!(
                classify_without(name),
                inline_classify_without(name),
                "without {name}"
            );
            let leaf = leaf_name(name);
            assert_eq!(
                legacy_loose_is_secret(&leaf),
                inline_loose_is_secret(&leaf),
                "secret {name}"
            );
        }
    }
}
