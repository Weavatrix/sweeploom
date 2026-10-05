//! Gold-set accuracy vs the previous substring rules, plus a microbench.

use crate::classify::{
    classify_legacy, classify_name, is_history, is_log, is_secret_legacy, is_sqlite, leaf_name,
    AiClass,
};

/// Inline leaf extraction copied from the pre-share bench classifiers.
fn bench_leaf_snapshot(name: &str) -> String {
    let lower = name.replace('\\', "/").to_ascii_lowercase();
    lower
        .rsplit('/')
        .next()
        .unwrap_or(lower.as_str())
        .to_string()
}

/// Locked outputs of the pre-share `classify_legacy` body.
const LEGACY_LOCKED: &[(&str, AiClass)] = &[
    (".credentials.json", AiClass::Secret),
    ("auth.json", AiClass::Secret),
    ("token.txt", AiClass::Secret),
    ("password.json", AiClass::Secret),
    ("password-reset.md", AiClass::Secret),
    ("dir/token.md", AiClass::Secret),
    ("state.vscdb", AiClass::Sqlite),
    ("foo.sqlite", AiClass::Sqlite),
    ("foo.db-wal", AiClass::Sqlite),
    (r"store\foo.sqlite3", AiClass::Sqlite),
    ("cache", AiClass::Cache),
    ("CachedData", AiClass::Cache),
    ("mcp-needs-auth-cache.json", AiClass::Cache),
    ("statsig", AiClass::Cache),
    ("tmp", AiClass::Cache),
    ("cachet.json", AiClass::Cache),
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
    ("mcp.json", AiClass::Other),
    ("AGENTS.md", AiClass::Other),
    ("always-on.mdc", AiClass::Other),
    ("skills", AiClass::Other),
    ("plugins", AiClass::Other),
    ("unknown-blob.bin", AiClass::Other),
    ("session-store.json", AiClass::Other),
];

const GOLD: &[(&str, AiClass)] = &[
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

fn hits(classify: fn(&str) -> AiClass) -> usize {
    GOLD.iter()
        .filter(|(name, gold)| classify(name) == *gold)
        .count()
}

fn false_clean_on_secret(classify: fn(&str) -> AiClass) -> usize {
    GOLD.iter()
        .filter(|(name, gold)| {
            *gold == AiClass::Secret && classify(name).can_clean()
        })
        .count()
}

#[test]
fn proof_leaf_and_legacy_helpers_are_equivalent() {
    let names = [
        r"C:\store\AGENTS.md",
        "dir/TOKEN.TXT",
        "password-reset.md",
        "cachet.json",
        "state.vscdb",
        "debug",
        "history.jsonl",
        "mcp.json",
        "tmp",
        "archived_sessions",
    ];
    for name in names {
        assert_eq!(leaf_name(name), bench_leaf_snapshot(name), "{name}");
    }
    for (name, class) in LEGACY_LOCKED {
        assert_eq!(classify_legacy(name), *class, "{name}");
        let leaf = leaf_name(name);
        match class {
            AiClass::Secret => assert!(is_secret_legacy(&leaf), "{name}"),
            AiClass::Sqlite => {
                assert!(!is_secret_legacy(&leaf), "{name}");
                assert!(is_sqlite(&leaf), "{name}");
            }
            AiClass::Log => {
                assert!(!is_secret_legacy(&leaf), "{name}");
                assert!(!is_sqlite(&leaf), "{name}");
                assert!(is_log(&leaf), "{name}");
            }
            AiClass::History => {
                assert!(!is_secret_legacy(&leaf), "{name}");
                assert!(!is_sqlite(&leaf), "{name}");
                assert!(!is_log(&leaf), "{name}");
                assert!(is_history(&leaf), "{name}");
            }
            _ => {}
        }
    }
}

#[test]
fn proof_shared_helpers_match_live_where_rules_agree() {
    let agree = [
        "state.vscdb",
        "foo.sqlite",
        "foo.db-wal",
        "debug",
        "logs",
        ".last-cleanup",
        "history.jsonl",
        "projects",
        "archived_sessions",
        "transcripts",
        ".credentials.json",
        "auth.json",
        "token.txt",
        "password.json",
        "cache",
        "CachedData",
        "mcp-needs-auth-cache.json",
        "statsig",
        "tmp",
        "remote-settings.json",
        "argv.json",
        "config.toml",
    ];
    for name in agree {
        assert_eq!(classify_legacy(name), classify_name(name), "{name}");
    }
}

#[test]
fn proof_intentional_legacy_deltas() {
    let deltas = [
        ("password-reset.md", AiClass::Secret, AiClass::Other),
        ("cachet.json", AiClass::Cache, AiClass::Other),
        ("AGENTS.md", AiClass::Other, AiClass::Context),
        ("always-on.mdc", AiClass::Other, AiClass::Context),
        ("skills", AiClass::Other, AiClass::Context),
        ("plugins", AiClass::Other, AiClass::Context),
        ("mcp.json", AiClass::Other, AiClass::Settings),
        ("dir/token.md", AiClass::Secret, AiClass::Other),
    ];
    for (name, legacy, live) in deltas {
        assert_eq!(classify_legacy(name), legacy, "legacy {name}");
        assert_eq!(classify_name(name), live, "live {name}");
        assert_ne!(legacy, live, "{name} must stay a documented delta");
    }
}

#[test]
fn bench_classify_accuracy_and_speed() {
    let old = hits(classify_legacy);
    let new = hits(classify_name);
    let old_leak = false_clean_on_secret(classify_legacy);
    let new_leak = false_clean_on_secret(classify_name);
    eprintln!(
        "classify gold {}/{}  legacy {}/{}  secret-false-clean legacy={} now={}",
        new,
        GOLD.len(),
        old,
        GOLD.len(),
        old_leak,
        new_leak
    );
    for (name, gold) in GOLD {
        let was = classify_legacy(name);
        let now = classify_name(name);
        if was != now {
            eprintln!("  delta {name}: {was:?} -> {now:?} (gold {gold:?})");
        }
    }
    assert_eq!(new_leak, 0, "must never mark a gold Secret as cleanable");
    assert!(
        new > old,
        "expected accuracy to rise: now {new} vs legacy {old}"
    );

    let names: Vec<&str> = GOLD.iter().map(|(name, _)| *name).collect();
    let warmup = names.iter().fold(0_u64, |acc, name| {
        acc.wrapping_add(u64::from(classify_name(name).can_clean()))
    });
    let rounds = 50_000_u32;
    let start = std::time::Instant::now();
    let mut sink = warmup;
    for _ in 0..rounds {
        for name in &names {
            sink = sink.wrapping_add(u64::from(classify_name(name).can_clean()));
        }
    }
    let elapsed = start.elapsed();
    let calls = u64::from(rounds) * names.len() as u64;
    let ns = elapsed.as_nanos() / u128::from(calls);
    eprintln!("classify_name {calls} calls in {elapsed:?} (~{ns} ns/call) sink={sink}");
    assert!(ns < 50_000, "classify_name got slower than 50µs/call: {ns} ns");
}
