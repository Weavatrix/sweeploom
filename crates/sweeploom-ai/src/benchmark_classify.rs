//! Shared classifier snapshots used only by benchmark-style tests.

use crate::classify::AiClass;

/// Which historical benchmark behavior to reproduce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BenchmarkClassifier {
    /// The classifier used before Secret/Cache/Context tightening.
    Legacy,
    /// The deliberately incomplete classifier used without SweepLoom.
    WithoutSweepLoom,
}

/// Reproduce one historical benchmark classifier.
pub(crate) fn classify_benchmark(name: &str, classifier: BenchmarkClassifier) -> AiClass {
    let lower = name.replace('\\', "/").to_ascii_lowercase();
    let leaf = lower.rsplit('/').next().unwrap_or(lower.as_str());
    let legacy = classifier == BenchmarkClassifier::Legacy;

    if leaf.contains("credential")
        || leaf.contains("secret")
        || leaf.contains("token")
        || leaf.contains("password")
        || leaf.contains(".auth")
        || leaf == "auth.json"
    {
        AiClass::Secret
    } else if legacy && is_legacy_sqlite(leaf) {
        AiClass::Sqlite
    } else if leaf.contains("cache") || legacy && matches!(leaf, "tmp" | "temp" | "statsig") {
        AiClass::Cache
    } else if legacy && is_legacy_log(leaf) {
        AiClass::Log
    } else if leaf.ends_with(".jsonl")
        || matches!(leaf, "history" | "projects" | "sessions")
        || legacy && matches!(leaf, "archived_sessions" | "transcripts")
    {
        AiClass::History
    } else if legacy
        && (leaf.contains("settings") || leaf.contains("config") || leaf == "argv.json")
    {
        AiClass::Settings
    } else {
        AiClass::Other
    }
}

fn is_legacy_sqlite(leaf: &str) -> bool {
    leaf.ends_with(".sqlite")
        || leaf.ends_with(".sqlite3")
        || leaf.ends_with(".db")
        || leaf.ends_with(".db-wal")
        || leaf.ends_with(".db-shm")
        || leaf.ends_with(".vscdb")
        || leaf.contains(".vscdb")
}

fn is_legacy_log(leaf: &str) -> bool {
    matches!(
        leaf,
        "log" | "logs" | "debug" | ".last-cleanup" | ".last-update-result.json"
    ) || leaf.ends_with(".log")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn benchmark_classifier_snapshots_are_preserved() {
        let cases = [
            (r"nested\TOKEN.txt", AiClass::Secret, AiClass::Secret),
            ("password-reset.md", AiClass::Secret, AiClass::Secret),
            ("cachet.json", AiClass::Cache, AiClass::Cache),
            ("tmp", AiClass::Cache, AiClass::Other),
            ("state.vscdb", AiClass::Sqlite, AiClass::Other),
            ("debug", AiClass::Log, AiClass::Other),
            ("history.jsonl", AiClass::History, AiClass::History),
            ("archived_sessions", AiClass::History, AiClass::Other),
            ("remote-settings.json", AiClass::Settings, AiClass::Other),
            ("AGENTS.md", AiClass::Other, AiClass::Other),
        ];

        for (name, legacy, without) in cases {
            assert_eq!(
                classify_benchmark(name, BenchmarkClassifier::Legacy),
                legacy,
                "legacy classifier changed for {name}"
            );
            assert_eq!(
                classify_benchmark(name, BenchmarkClassifier::WithoutSweepLoom),
                without,
                "without-SweepLoom classifier changed for {name}"
            );
        }
    }
}
