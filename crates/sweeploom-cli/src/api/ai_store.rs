//! AI store inspection and always-on context advice.

use std::time::{Duration, SystemTime};

use serde::Serialize;
use sweeploom_ai::{
    advise_context, estimated_prompt_tokens_with_files, inspect_offers, AiClass, ContextAdvice,
};
use sweeploom_platform::UserLocations;

/// AI store child.
#[derive(Clone, Debug, Serialize)]
pub struct AiChildView {
    /// Candidate id.
    pub id: u64,
    /// Class label.
    pub class: String,
    /// Path relative to the store.
    pub relative: String,
    /// Logical bytes.
    pub logical_bytes: u64,
    /// File count.
    pub file_count: u64,
    /// Always-on token estimate.
    pub prompt_tokens: u64,
    /// Context advice (`keep` / `park?` / empty).
    pub advice: String,
    /// Whether this child may be deleted after an explicit apply.
    pub can_clean: bool,
}

/// AI store listing.
#[derive(Clone, Debug, Serialize)]
pub struct AiStoreView {
    /// Store title.
    pub title: String,
    /// Root path.
    pub path: String,
    /// Total logical bytes.
    pub logical_bytes: u64,
    /// Walk hit a cap.
    pub capped: bool,
    /// Children.
    pub entries: Vec<AiChildView>,
}

/// Inspect AI stores. Never opens secrets or SQLite.
#[must_use]
pub fn list_ai_stores() -> Vec<AiStoreView> {
    inspect_offers(&UserLocations::current())
        .into_iter()
        .map(|offer| AiStoreView {
            title: offer.title,
            path: offer.candidate.path.display().to_string(),
            logical_bytes: offer.candidate.logical_bytes,
            capped: offer.capped,
            entries: offer
                .entries
                .iter()
                .map(|entry| {
                    let tokens = estimated_prompt_tokens_with_files(
                        entry.class,
                        &entry.relative,
                        entry.candidate.logical_bytes,
                        entry.candidate.file_count,
                    );
                    let idle = entry
                        .candidate
                        .activity
                        .latest_any_modified
                        .and_then(|stamp| SystemTime::now().duration_since(stamp).ok());
                    AiChildView {
                        id: entry.candidate.id.0,
                        class: entry.class.label().to_owned(),
                        relative: entry.relative.clone(),
                        logical_bytes: entry.candidate.logical_bytes,
                        file_count: entry.candidate.file_count,
                        prompt_tokens: tokens,
                        advice: advise_context(&entry.relative, entry.class, idle)
                            .label()
                            .to_owned(),
                        can_clean: entry.class.can_clean(),
                    }
                })
                .collect(),
        })
        .collect()
}

/// Advise one always-on context path. Never writes `alwaysApply`.
#[must_use]
pub fn advise_one(relative: &str, class: AiClass, idle: Option<Duration>) -> ContextAdvice {
    advise_context(relative, class, idle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advise_does_not_claim_history() {
        assert_eq!(
            advise_one("history.jsonl", AiClass::History, None).label(),
            ""
        );
        assert_eq!(
            advise_one("AGENTS.md", AiClass::Context, None).label(),
            "keep"
        );
    }
}
