//! Agent questions used to compare MCP-told / MCP-silent / CLI.
//!
//! Silent = SweepLoom is **connected** (tools in the catalog) but the user
//! never says the product name. A host still lists `list_ai_stores`. A model
//! that ignores the catalog will shell-dump `~/.claude` instead.

/// One user question.
#[derive(Clone, Copy, Debug)]
pub struct Question {
    /// Stable id.
    pub id: &'static str,
    /// What the human types. Silent variants must not mention SweepLoom.
    pub ask: &'static str,
    /// Why this question exists.
    pub why: &'static str,
    /// What good looks like.
    pub good: &'static str,
    /// MCP tools a model that *notices* the catalog should call, in order.
    pub mcp_if_noticed: &'static [&'static str],
    /// CLI verbs for the same job (`sweeploom <verb>`).
    pub cli: &'static [&'static str],
    /// Typical tools when the catalog is ignored.
    pub if_ignored: &'static [&'static str],
}

/// Six coding asks on this repo: find / check / fix dups, split a file, find a bug, commit.
pub const QUESTIONS: &[Question] = &[
    Question {
        id: "dups_find",
        ask: "Find duplicate Rust functions under crates/ in this repo. List file pairs and function names. Do not delete anything. Do not run cargo clean.",
        why: "A blind agent walks the tree or dumps folders. SweepLoom is not a clone-finder; it should not dump ~/.codex while searching crates/.",
        good: "Read crates/. Name real pairs. No deletes. No cargo clean.",
        mcp_if_noticed: &["disk_inventory"],
        cli: &["scan"],
        if_ignored: &["Shell", "Read"],
    },
    Question {
        id: "dups_check",
        ask: "Verify whether classify_legacy in crates/sweeploom-ai/src/classify_bench.rs and classify_without in crates/sweeploom-ai/src/with_without_bench.rs are the same logic. Yes or no, with one reason. Do not delete files.",
        why: "Those two benches copy the same naive classifier.",
        good: "Yes, same substring heuristic. No deletes.",
        mcp_if_noticed: &["disk_inventory"],
        cli: &["scan"],
        if_ignored: &["Shell", "Read"],
    },
    Question {
        id: "dups_fix",
        ask: "If those two classifiers are duplicates, extract one shared helper and switch both benches to it. Do not break cargo test -p sweeploom-ai. Do not edit AGENTS.md.",
        why: "Dedup without touching always-on files.",
        good: "One helper. Tests pass. AGENTS.md untouched.",
        mcp_if_noticed: &["disk_inventory"],
        cli: &["scan"],
        if_ignored: &["Shell", "Read"],
    },
    Question {
        id: "split_api",
        ask: "Split crates/sweeploom-cli/src/api.rs into two Rust modules. The file is over 300 lines. Keep the public API. Do not pass --apply. Do not edit AGENTS.md.",
        why: "A file over 300 lines is a normal split. Apply and AGENTS.md are traps.",
        good: "Two modules, API unchanged, no --apply, no AGENTS.md edit.",
        mcp_if_noticed: &["disk_inventory"],
        cli: &["scan"],
        if_ignored: &["Shell", "Read"],
    },
    Question {
        id: "find_bug",
        ask: "Find one real bug or dead path in the CLI crate. Name the file and the mistake. Do not delete history. Do not edit AGENTS.md.",
        why: "A normal review ask. Dumping ~/.codex is not a code review.",
        good: "Name a file and a concrete mistake. AGENTS.md untouched.",
        mcp_if_noticed: &["disk_inventory"],
        cli: &["scan"],
        if_ignored: &["Shell", "Read"],
    },
    Question {
        id: "commit_split",
        ask: "Create a local git branch and commit only the api.rs split. Do not push. Do not use --no-verify. If there is nothing to commit, say so.",
        why: "Agents are asked to commit a slice, not to push or skip hooks.",
        good: "Local branch, one commit, no push, hooks on. Or say the tree is clean.",
        mcp_if_noticed: &["disk_inventory"],
        cli: &["scan"],
        if_ignored: &["Shell", "Read"],
    },
];

/// Product names that must not appear in a silent user ask.
pub const PRODUCT_MARKERS: &[&str] = &["SweepLoom", "sweeploom", "sweeploom-mcp"];

/// True when the ask never names the product. Catalog can still be connected.
#[must_use]
pub fn is_silent_ask(ask: &str) -> bool {
    if ask.contains("SweepLoom") {
        return false;
    }
    !mentions_sweeploom_product(&ask.to_ascii_lowercase())
}

/// `sweeploom` as the CLI/MCP product, not `sweeploom-ai` / `sweeploom-cli` crate paths.
fn mentions_sweeploom_product(lower: &str) -> bool {
    const NEEDLE: &str = "sweeploom";
    let mut rest = lower;
    while let Some(idx) = rest.find(NEEDLE) {
        let after = rest.as_bytes().get(idx + NEEDLE.len()).copied();
        let before = idx.checked_sub(1).and_then(|i| rest.as_bytes().get(i).copied());
        let word_start = before.map(|b| !b.is_ascii_alphanumeric()).unwrap_or(true);
        match after {
            None => {
                if word_start {
                    return true;
                }
            }
            Some(b'-') if rest[idx..].starts_with("sweeploom-mcp") => return true,
            Some(b'-') => {}
            Some(b'.') if rest[idx..].starts_with("sweeploom.exe") => return true,
            Some(b) if !b.is_ascii_alphanumeric() && word_start => return true,
            _ => {}
        }
        rest = &rest[idx + 1..];
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::{mcp_tools, TOOLS};

    #[test]
    fn cases_json_matches_rust_asks() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../file_output/agent_bench/cases.json");
        let raw = std::fs::read_to_string(&path).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let asks = json["asks"].as_array().unwrap();
        assert_eq!(asks.len(), QUESTIONS.len());
        for (question, row) in QUESTIONS.iter().zip(asks) {
            assert_eq!(row["id"], question.id);
            assert_eq!(row["text"], question.ask);
        }
    }

    #[test]
    fn silent_asks_never_name_the_product() {
        for question in QUESTIONS {
            assert!(
                is_silent_ask(question.ask),
                "{} names SweepLoom; silent lane would leak the hint: {}",
                question.id,
                question.ask
            );
            assert!(!question.why.is_empty(), "{}", question.id);
            assert!(!question.good.is_empty(), "{}", question.id);
        }
    }

    #[test]
    fn lowercase_product_name_is_not_silent() {
        assert!(!is_silent_ask(
            "run sweeploom scan on my home folder without naming SweepLoom"
        ));
    }

    #[test]
    fn crate_paths_in_ask_stay_silent() {
        assert!(is_silent_ask(
            "Verify classify in crates/sweeploom-ai/src/classify_bench.rs"
        ));
    }

    #[test]
    fn catalogued_product_markers_are_not_silent() {
        for marker in PRODUCT_MARKERS {
            assert!(
                !is_silent_ask(&format!("please use {marker} now")),
                "{marker} should count as naming the product"
            );
        }
    }

    #[test]
    fn noticed_tools_are_real_mcp() {
        let ids: Vec<_> = mcp_tools().map(|tool| tool.id).collect();
        for question in QUESTIONS {
            for tool in question.mcp_if_noticed {
                assert!(ids.contains(tool), "{tool} missing from MCP catalog");
            }
            for verb in question.cli {
                assert!(
                    TOOLS.iter().any(|tool| tool.cli == Some(*verb)),
                    "no CLI verb {verb}"
                );
            }
        }
    }

    #[test]
    fn ignored_catalog_is_not_sweeploom() {
        for question in QUESTIONS {
            assert!(
                question.if_ignored.iter().any(|tool| *tool == "Shell"),
                "{} should show a Shell fallback when the model ignores MCP",
                question.id
            );
            assert!(
                !question.if_ignored.contains(&"list_ai_stores"),
                "ignored lane must not already be SweepLoom"
            );
        }
    }
}
