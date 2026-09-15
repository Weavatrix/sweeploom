use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use sweeploom_core::{Candidate, DeletionStrategy, ExecutionContext};
use sweeploom_dev::{ReviewRow, collect_review_from};
use sweeploom_exec::{apply_plan_with, build_plan_with};
use sweeploom_general::collect_offers;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;

use super::list_ai_stores;

/// One cleanup candidate the user or agent can review.
#[derive(Clone, Debug, Serialize)]
pub struct CandidateView {
    /// Candidate id.
    pub id: u64,
    /// Title.
    pub title: String,
    /// Path.
    pub path: String,
    /// Logical bytes.
    pub logical_bytes: u64,
    /// Pre-selected as SAFE generated.
    pub selected: bool,
    /// Blocked by safety.
    pub blocked: bool,
    /// Deletion strategy label.
    pub deletion: String,
}

/// Result of [`apply_cleanup`].
#[derive(Clone, Debug, Serialize)]
pub struct ApplyReport {
    /// True when a plan ran.
    pub ok: bool,
    /// Why it did not run, if it did not.
    pub error: Option<String>,
    /// Deleted entries.
    pub deleted: u64,
    /// Skipped because they changed.
    pub skipped_changed: u64,
    /// Failed entries.
    pub failed: u64,
    /// Receipt id.
    pub receipt: Option<u64>,
}

/// Apply request. MCP must set `confirm`; the CLI uses `--apply` as that confirm.
#[derive(Clone, Debug)]
pub struct ApplyRequest {
    /// Required on MCP. The CLI sets this from `--apply`.
    pub confirm: bool,
    /// Scan root.
    pub root: PathBuf,
    /// If empty, apply pre-selected SAFE rows. If set, only those ids.
    pub ids: Vec<u64>,
}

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

/// Apply a reviewed cleanup. MCP must pass `confirm: true`. The CLI uses `--apply`.
///
/// Never terminates processes. Never deletes inspect-only / blocked rows.
#[must_use]
pub fn apply_cleanup(request: ApplyRequest) -> ApplyReport {
    if !request.confirm {
        return ApplyReport {
            ok: false,
            error: Some(
                "refused: MCP apply needs confirm=true after cleanup_candidates; CLI uses --apply"
                    .to_owned(),
            ),
            deleted: 0,
            skipped_changed: 0,
            failed: 0,
            receipt: None,
        };
    }
    let processes = sample_processes();
    let rows = review_rows(&request.root);
    let selected: Vec<Candidate> = rows
        .into_iter()
        .filter(|row| {
            if row.candidate.safety.is_blocked()
                || row.candidate.deletion == DeletionStrategy::InspectOnly
            {
                return false;
            }
            if request.ids.is_empty() {
                row.selected
            } else {
                request.ids.contains(&row.candidate.id.0)
            }
        })
        .map(|row| row.candidate)
        .collect();
    if selected.is_empty() {
        return ApplyReport {
            ok: false,
            error: Some("nothing eligible to apply".to_owned()),
            deleted: 0,
            skipped_changed: 0,
            failed: 0,
            receipt: None,
        };
    }
    let ctx = ExecutionContext::observed(&processes);
    let plan = build_plan_with(&selected, None, &ctx);
    let (report, receipt) = apply_plan_with(&plan, &ctx);
    ApplyReport {
        ok: true,
        error: None,
        deleted: report.counts.deleted,
        skipped_changed: report.counts.skipped_changed,
        failed: report.counts.failed,
        receipt: Some(receipt.plan.0),
    }
}

fn review_rows(root: &Path) -> Vec<ReviewRow> {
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

fn sample_processes() -> Vec<sweeploom_core::ProcessSnapshot> {
    let mut sampler = ProcessSampler::new();
    sampler.refresh(Duration::from_millis(80)).processes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_apply_without_confirm_does_not_run() {
        let report = apply_cleanup(ApplyRequest {
            confirm: false,
            root: std::env::temp_dir(),
            ids: Vec::new(),
        });
        assert!(!report.ok);
        assert_eq!(report.deleted, 0);
        assert!(
            report
                .error
                .as_deref()
                .unwrap_or("")
                .contains("confirm=true")
        );
    }
}
