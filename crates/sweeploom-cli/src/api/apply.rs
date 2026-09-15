//! The one write path. Refuses without confirm; never touches blocked rows.

use sweeploom_core::{Candidate, DeletionStrategy, ExecutionContext};
use sweeploom_exec::{apply_plan_with, build_plan_with};

use super::candidates::{review_rows, sample_processes};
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
