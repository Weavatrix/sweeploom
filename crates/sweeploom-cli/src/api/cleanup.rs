use std::path::Path;
use std::time::Duration;

use sweeploom_ai::AiClass;
use sweeploom_core::{Candidate, DeletionStrategy, ExecutionContext};
use sweeploom_dev::collect_review_from;
use sweeploom_exec::{apply_plan_with, build_plan_with};
use sweeploom_general::collect_offers;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;
use sweeploom_dev::ReviewRow;

use super::views::{ApplyReport, ApplyRequest};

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

pub(crate) fn review_rows(root: &Path) -> Vec<ReviewRow> {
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
        assert!(report.error.as_deref().unwrap_or("").contains("confirm=true"));
    }

    #[test]
    fn advise_does_not_claim_history() {
        use crate::api::advise_one;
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
