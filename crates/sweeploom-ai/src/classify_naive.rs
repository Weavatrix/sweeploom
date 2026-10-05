//! Shared naive substring rules used by the accuracy and with/without benches.
//!
//! [`classify_legacy`] and [`classify_without`] share leaf extraction and the
//! contains-based secret check. They are not equivalent after that: legacy is
//! the pre-tightening snapshot; without is the thinner improvised agent.

use crate::classify::{is_history, is_log, is_sqlite, leaf_name, AiClass};

/// Old contains-based secret rule (`password-reset.md` is Secret).
pub(crate) fn is_naive_secret(leaf: &str) -> bool {
    leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
}

/// Snapshot of classify_name before the Secret/Cache/Context tightening.
pub(crate) fn classify_legacy(name: &str) -> AiClass {
    let leaf = leaf_name(name);
    let leaf = leaf.as_str();
    if is_naive_secret(leaf) {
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
    if is_naive_secret(leaf) {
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
mod tests {
    use super::*;
    use crate::classify::classify_name;

    fn old_leaf_extract(name: &str) -> String {
        let lower = name.replace('\\', "/").to_ascii_lowercase();
        lower
            .rsplit('/')
            .next()
            .unwrap_or(lower.as_str())
            .to_string()
    }

    #[test]
    fn leaf_name_matches_legacy_extraction() {
        for name in [
            "AGENTS.md",
            r"foo\bar\token.txt",
            "dir/cache",
            "CachedData",
            "",
        ] {
            assert_eq!(leaf_name(name), old_leaf_extract(name), "{name}");
        }
    }

    #[test]
    fn naive_secret_is_shared_and_looser_than_classify_name() {
        for name in [
            ".credentials.json",
            "auth.json",
            "token.txt",
            "dir/password.json",
            "password-reset.md",
        ] {
            let leaf = leaf_name(name);
            assert!(is_naive_secret(&leaf), "{name}");
            assert_eq!(classify_legacy(name), AiClass::Secret, "{name}");
            assert_eq!(classify_without(name), AiClass::Secret, "{name}");
        }
        assert_eq!(classify_name("password-reset.md"), AiClass::Other);
        assert_eq!(classify_name("token.txt"), AiClass::Secret);
    }

    #[test]
    fn legacy_and_without_diverge_after_secrets() {
        assert_eq!(classify_legacy("foo.sqlite"), AiClass::Sqlite);
        assert_eq!(classify_without("foo.sqlite"), AiClass::Other);
        assert_eq!(classify_legacy("debug"), AiClass::Log);
        assert_eq!(classify_without("debug"), AiClass::Other);
        assert_eq!(classify_legacy("statsig"), AiClass::Cache);
        assert_eq!(classify_without("statsig"), AiClass::Other);
        assert_eq!(classify_legacy("archived_sessions"), AiClass::History);
        assert_eq!(classify_without("archived_sessions"), AiClass::Other);
        assert_eq!(classify_legacy("argv.json"), AiClass::Settings);
        assert_eq!(classify_without("argv.json"), AiClass::Other);
        assert_eq!(classify_legacy("cachet.json"), AiClass::Cache);
        assert_eq!(classify_without("cachet.json"), AiClass::Cache);
        assert_eq!(classify_name("cachet.json"), AiClass::Other);
        assert_ne!(classify_legacy("AGENTS.md"), AiClass::Context);
        assert_ne!(classify_without("AGENTS.md"), AiClass::Context);
        assert_eq!(classify_name("AGENTS.md"), AiClass::Context);
        assert_eq!(classify_name("mcp.json"), AiClass::Settings);
        assert_eq!(classify_legacy("mcp.json"), AiClass::Other);
        assert_eq!(classify_without("mcp.json"), AiClass::Other);
    }

    #[test]
    fn legacy_reuses_production_sqlite_log_history() {
        for name in [
            "state.vscdb",
            "foo.sqlite",
            "foo.db-wal",
            "debug",
            ".last-cleanup",
            "logs",
            "history.jsonl",
            "projects",
            "archived_sessions",
            "transcripts",
        ] {
            let leaf = leaf_name(name);
            if is_sqlite(&leaf) {
                assert_eq!(classify_legacy(name), AiClass::Sqlite, "{name}");
            } else if is_log(&leaf) {
                assert_eq!(classify_legacy(name), AiClass::Log, "{name}");
            } else if is_history(&leaf) {
                assert_eq!(classify_legacy(name), AiClass::History, "{name}");
            }
        }
    }
}
