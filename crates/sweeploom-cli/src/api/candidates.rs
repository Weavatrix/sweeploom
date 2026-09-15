//! Cleanup candidate review. Dry-run only; deleting needs an explicit apply.

use std::path::Path;
use std::time::Duration;

use sweeploom_core::ProcessSnapshot;
use sweeploom_dev::{collect_review_from, ReviewRow};
use sweeploom_general::collect_offers;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;

use super::ai::list_ai_stores;
use super::views::CandidateView;

/// Generated cleanup candidates (dry-run).
#[must_use]
pub fn cleanup_candidates(root: &Path) -> Vec<CandidateView> {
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
pub fn explain_candidate(root: &Path, id: u64) -> Option<CandidateView> {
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

pub(super) fn review_rows(root: &Path) -> Vec<ReviewRow> {
    let processes = sample_processes();
    let mut rows = collect_review_from(root, &processes, 128);
    let locations = UserLocations::current();
    if root == locations.home || root == locations.temp {
        for offer in collect_offers(&locations) {
            rows.push(ReviewRow {
                candidate: offer.candidate,
                selected: offer.selected,
                title: offer.title,
            });
        }
    }
    rows
}

pub(super) fn sample_processes() -> Vec<ProcessSnapshot> {
    let mut sampler = ProcessSampler::new();
    sampler.refresh(Duration::from_millis(80)).processes
}
