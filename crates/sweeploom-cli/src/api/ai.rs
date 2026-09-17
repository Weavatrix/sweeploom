use std::time::{Duration, SystemTime};

use sweeploom_ai::{
    advise_context, estimated_prompt_tokens_with_files, inspect_offers, AiClass, ContextAdvice,
};
use sweeploom_platform::UserLocations;

use super::views::{AiStoreView, AiChildView, CandidateView};
use super::cleanup::review_rows;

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

/// Generated cleanup candidates (dry-run).
#[must_use]
pub fn cleanup_candidates(root: &std::path::Path) -> Vec<CandidateView> {
    review_rows(root)
        .into_iter()
        .map(|row| CandidateView {
            id: row.candidate.id.0,
            title: row.title,
            path: row.candidate.path.display().to_string(),
            logical_bytes: row.candidate.logical_bytes,
            selected: row.selected,
            blocked: row.candidate.safety.is_blocked(),
            deletion: format!("{:?}", row.candidate.deletion),
        })
        .collect()
}

/// Explain one candidate by id.
#[must_use]
pub fn explain_candidate(root: &std::path::Path, id: u64) -> Option<CandidateView> {
    cleanup_candidates(root)
        .into_iter()
        .find(|item| item.id == id)
        .or_else(|| {
            list_ai_stores()
                .into_iter()
                .flat_map(|store| store.entries)
                .find(|item| item.id == id)
                .map(|item| CandidateView {
                    id: item.id,
                    title: item.relative.clone(),
                    path: item.relative,
                    logical_bytes: item.logical_bytes,
                    selected: false,
                    blocked: !item.can_clean,
                    deletion: if item.can_clean {
                        "PermanentGenerated".to_owned()
                    } else {
                        "InspectOnly".to_owned()
                    },
                })
        })
}
