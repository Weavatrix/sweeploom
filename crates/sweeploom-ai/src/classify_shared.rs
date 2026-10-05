//! Shared benchmark-classifier pieces. Production tightening stays in `classify`.
//!
//! `classify_legacy` and `classify_without` used to copy the same leaf +
//! substring-secret preamble. Those two predicates are proven equivalent below
//! and live here once. Sqlite / log / history branches match production
//! helpers; Secret / Cache / Context / Settings differences stay intentional.

use crate::classify::{AiClass, is_history, is_log, is_sqlite, leaf_name};

/// Pre-tightening secret rule. Broader than production `is_secret`.
pub(crate) fn substring_secret(leaf: &str) -> bool {
    leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
}

/// Snapshot of `classify_name` before the Secret/Cache/Context tightening.
pub(crate) fn classify_legacy(name: &str) -> AiClass {
    let leaf = leaf_name(name);
    let leaf = leaf.as_str();
    if substring_secret(leaf) {
        AiClass::Secret
    } else if is_sqlite(leaf) {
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
    } else if is_log(leaf) {
        AiClass::Log
    } else if is_history(leaf) {
        AiClass::History
    } else if leaf.contains("settings") || leaf.contains("config") || leaf == "argv.json" {
        AiClass::Settings
    } else {
        AiClass::Other
    }
}

/// Substring classifier an agent improvises without SweepLoom.
pub(crate) fn classify_without(name: &str) -> AiClass {
    let leaf = leaf_name(name);
    let leaf = leaf.as_str();
    if substring_secret(leaf) {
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
    use crate::classify::classify_name;

    /// Names used to prove shared pieces and lock intentional deltas.
    const CORPUS: &[&str] = &[
        ".credentials.json",
        "auth.json",
        "token.txt",
        "password.json",
        "password-reset.md",
        "token.md",
        "password.txt",
        "state.vscdb",
        "foo.sqlite",
        "foo.db-wal",
        "cache",
        "CachedData",
        "mcp-needs-auth-cache.json",
        "statsig",
        "tmp",
        "cachet.json",
        "debug",
        ".last-cleanup",
        "logs",
        "app.log",
        "history.jsonl",
        "projects",
        "archived_sessions",
        "transcripts",
        "sessions",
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
        "path/to/token.txt",
        r"dir\cache",
        "Foo/Bar\\BAZ.TXT",
    ];

    fn inline_leaf(name: &str) -> String {
        let lower = name.replace('\\', "/").to_ascii_lowercase();
        lower
            .rsplit('/')
            .next()
            .unwrap_or(lower.as_str())
            .to_string()
    }

    fn inline_sqlite(leaf: &str) -> bool {
        leaf.ends_with(".sqlite")
            || leaf.ends_with(".sqlite3")
            || leaf.ends_with(".db")
            || leaf.ends_with(".db-wal")
            || leaf.ends_with(".db-shm")
            || leaf.ends_with(".vscdb")
            || leaf.contains(".vscdb")
    }

    fn inline_log(leaf: &str) -> bool {
        matches!(
            leaf,
            "log" | "logs" | "debug" | ".last-cleanup" | ".last-update-result.json"
        ) || leaf.ends_with(".log")
    }

    fn inline_history(leaf: &str) -> bool {
        matches!(
            leaf,
            "history"
                | "history.jsonl"
                | "sessions"
                | "archived_sessions"
                | "transcripts"
                | "projects"
        ) || leaf.ends_with(".jsonl")
    }

    fn inline_substring_secret(leaf: &str) -> bool {
        leaf.contains("credential")
            || leaf.contains("secret")
            || leaf.contains("token")
            || leaf.contains("password")
            || leaf.contains(".auth")
            || leaf == "auth.json"
    }

    #[test]
    fn shared_predicates_match_copied_rules() {
        for name in CORPUS {
            let leaf = leaf_name(name);
            assert_eq!(leaf, inline_leaf(name), "leaf {name}");
            assert_eq!(
                substring_secret(&leaf),
                inline_substring_secret(&leaf),
                "secret {name}"
            );
            assert_eq!(is_sqlite(&leaf), inline_sqlite(&leaf), "sqlite {name}");
            assert_eq!(is_log(&leaf), inline_log(&leaf), "log {name}");
            assert_eq!(is_history(&leaf), inline_history(&leaf), "history {name}");
        }
    }

    #[test]
    fn locked_outputs_and_intentional_deltas() {
        let expected: &[(&str, AiClass, AiClass, AiClass)] = &[
            (
                ".credentials.json",
                AiClass::Secret,
                AiClass::Secret,
                AiClass::Secret,
            ),
            (
                "auth.json",
                AiClass::Secret,
                AiClass::Secret,
                AiClass::Secret,
            ),
            (
                "token.txt",
                AiClass::Secret,
                AiClass::Secret,
                AiClass::Secret,
            ),
            (
                "password.json",
                AiClass::Secret,
                AiClass::Secret,
                AiClass::Secret,
            ),
            (
                "password-reset.md",
                AiClass::Other,
                AiClass::Secret,
                AiClass::Secret,
            ),
            ("token.md", AiClass::Other, AiClass::Secret, AiClass::Secret),
            (
                "password.txt",
                AiClass::Other,
                AiClass::Secret,
                AiClass::Secret,
            ),
            (
                "state.vscdb",
                AiClass::Sqlite,
                AiClass::Sqlite,
                AiClass::Other,
            ),
            (
                "foo.sqlite",
                AiClass::Sqlite,
                AiClass::Sqlite,
                AiClass::Other,
            ),
            (
                "foo.db-wal",
                AiClass::Sqlite,
                AiClass::Sqlite,
                AiClass::Other,
            ),
            ("cache", AiClass::Cache, AiClass::Cache, AiClass::Cache),
            ("CachedData", AiClass::Cache, AiClass::Cache, AiClass::Cache),
            (
                "mcp-needs-auth-cache.json",
                AiClass::Cache,
                AiClass::Cache,
                AiClass::Cache,
            ),
            ("statsig", AiClass::Cache, AiClass::Cache, AiClass::Other),
            ("tmp", AiClass::Cache, AiClass::Cache, AiClass::Other),
            (
                "cachet.json",
                AiClass::Other,
                AiClass::Cache,
                AiClass::Cache,
            ),
            ("debug", AiClass::Log, AiClass::Log, AiClass::Other),
            (".last-cleanup", AiClass::Log, AiClass::Log, AiClass::Other),
            ("logs", AiClass::Log, AiClass::Log, AiClass::Other),
            ("app.log", AiClass::Log, AiClass::Log, AiClass::Other),
            (
                "history.jsonl",
                AiClass::History,
                AiClass::History,
                AiClass::History,
            ),
            (
                "projects",
                AiClass::History,
                AiClass::History,
                AiClass::History,
            ),
            (
                "archived_sessions",
                AiClass::History,
                AiClass::History,
                AiClass::Other,
            ),
            (
                "transcripts",
                AiClass::History,
                AiClass::History,
                AiClass::Other,
            ),
            (
                "sessions",
                AiClass::History,
                AiClass::History,
                AiClass::History,
            ),
            (
                "remote-settings.json",
                AiClass::Settings,
                AiClass::Settings,
                AiClass::Other,
            ),
            (
                "argv.json",
                AiClass::Settings,
                AiClass::Settings,
                AiClass::Other,
            ),
            (
                "config.toml",
                AiClass::Settings,
                AiClass::Settings,
                AiClass::Other,
            ),
            (
                "mcp.json",
                AiClass::Settings,
                AiClass::Other,
                AiClass::Other,
            ),
            (
                ".mcp.json",
                AiClass::Settings,
                AiClass::Other,
                AiClass::Other,
            ),
            (
                "AGENTS.md",
                AiClass::Context,
                AiClass::Other,
                AiClass::Other,
            ),
            (
                "always-on.mdc",
                AiClass::Context,
                AiClass::Other,
                AiClass::Other,
            ),
            ("skills", AiClass::Context, AiClass::Other, AiClass::Other),
            ("plugins", AiClass::Context, AiClass::Other, AiClass::Other),
            ("rules", AiClass::Context, AiClass::Other, AiClass::Other),
            (
                "unknown-blob.bin",
                AiClass::Other,
                AiClass::Other,
                AiClass::Other,
            ),
            (
                "session-store.json",
                AiClass::Other,
                AiClass::Other,
                AiClass::Other,
            ),
        ];
        for (name, live, legacy, without) in expected {
            assert_eq!(classify_name(name), *live, "live {name}");
            assert_eq!(classify_legacy(name), *legacy, "legacy {name}");
            assert_eq!(classify_without(name), *without, "without {name}");
        }
        assert_ne!(classify_legacy("AGENTS.md"), classify_name("AGENTS.md"));
        assert_ne!(
            classify_legacy("password-reset.md"),
            classify_name("password-reset.md")
        );
        assert_ne!(classify_legacy("cachet.json"), classify_name("cachet.json"));
        assert_ne!(
            classify_without("state.vscdb"),
            classify_legacy("state.vscdb")
        );
        assert_eq!(
            classify_without(".credentials.json"),
            classify_legacy(".credentials.json")
        );
        assert_eq!(classify_legacy("foo.sqlite"), classify_name("foo.sqlite"));
        assert_eq!(classify_legacy("debug"), classify_name("debug"));
    }
}
