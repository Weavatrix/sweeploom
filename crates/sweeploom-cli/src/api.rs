//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.
//!
//! - `views`: serialisable rows shared by every surface.
//! - `live`: live sessions and browser pressure.
//! - `cleanup`: cleanup candidates, explanations, and explicit apply.
//! - This file: disk, project, and AI-store inspection.

mod cleanup;
mod live;
mod views;

use std::path::Path;
use std::time::{Duration, SystemTime};

use sweeploom_ai::{
    AiClass, ContextAdvice, advise_context, estimated_prompt_tokens_with_files, inspect_offers,
};
use sweeploom_dev::{classify_project, inspect};
use sweeploom_platform::UserLocations;
use sweeploom_storage::{InventoryLimits, scan_inventory};

pub use cleanup::{apply_cleanup, cleanup_candidates, explain_candidate};
pub use live::{list_browser, list_sessions, list_sessions_plan};
pub use views::{
    AiChildView, AiStoreView, ApplyReport, ApplyRequest, BrowserView, CandidateView, DiskChild,
    DiskInventory, ProjectView, SessionView,
};

/// Scan a disk tree. Metadata only.
pub fn disk_inventory(root: &Path) -> Result<DiskInventory, String> {
    let report =
        scan_inventory(root, InventoryLimits::default()).map_err(|error| error.to_string())?;
    Ok(DiskInventory {
        root: report.root.display().to_string(),
        entries: report.entries,
        projects: report.projects.len(),
        capped: report.capped,
        logical_bytes: report.tree.logical_bytes,
        children: report
            .tree
            .children
            .iter()
            .take(32)
            .map(|child| DiskChild {
                path: child.path.display().to_string(),
                logical_bytes: child.logical_bytes,
                category: format!("{:?}", child.category),
            })
            .collect(),
    })
}

/// Project heat and git safety under `root`.
pub fn list_projects(root: &Path) -> Result<Vec<ProjectView>, String> {
    let report =
        scan_inventory(root, InventoryLimits::default()).map_err(|error| error.to_string())?;
    let now = SystemTime::now();
    Ok(report
        .projects
        .iter()
        .map(|project| {
            let (source, artifact) = report.project_heat(project, now);
            ProjectView {
                path: project.display().to_string(),
                kind: classify_project(project)
                    .into_iter()
                    .map(|item| item.label())
                    .collect::<Vec<_>>()
                    .join(","),
                source: source.label().to_owned(),
                artifact: artifact.label().to_owned(),
                git: inspect(project).label().to_owned(),
            }
        })
        .collect())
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
