//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.

use std::path::Path;
use std::time::{Duration, SystemTime};

use sweeploom_ai::{
    advise_context, estimated_prompt_tokens_with_files, inspect_offers, AiClass, ContextAdvice,
};
use sweeploom_browser::{load_snapshot, BrowserPressure};
use sweeploom_core::ProjectId;
use sweeploom_dev::{classify_project, inspect};
use sweeploom_network::enrich_network;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;
use sweeploom_session::{
    plan_free_ram, plan_quiet_workstation, plan_reduce_cpu, sessions_from_snapshot,
    AttributionRoots,
};
use sweeploom_storage::{scan_inventory, InventoryLimits};

mod cleanup;
mod models;

pub use cleanup::{apply_cleanup, cleanup_candidates, explain_candidate};
pub use models::{
    AiChildView, AiStoreView, ApplyReport, ApplyRequest, BrowserView, CandidateView, DiskChild,
    DiskInventory, ProjectView, SessionView,
};

/// List live sessions. Does not terminate anything.
#[must_use]
pub fn list_sessions() -> Vec<SessionView> {
    list_sessions_plan(None, None, false)
}

/// List sessions and mark a dry-run plan.
#[must_use]
pub fn list_sessions_plan(
    free_ram_gb: Option<f64>,
    reduce_cpu: Option<f32>,
    quiet: bool,
) -> Vec<SessionView> {
    let mut sampler = ProcessSampler::new();
    let mut snapshot = sampler.refresh(Duration::from_millis(200));
    snapshot.resolve_parents();
    let _ = enrich_network(&mut snapshot.processes);
    let locations = UserLocations::current();
    let current_project = std::env::current_dir().ok().map(ProjectId);
    let roots = AttributionRoots {
        projects: vec![locations.home.clone()],
        current_project: current_project.clone(),
    };
    let sessions = sessions_from_snapshot(&mut snapshot, &roots);
    let planned = planned_ids(
        &sessions,
        current_project.as_ref(),
        free_ram_gb,
        reduce_cpu,
        quiet,
    );
    sessions
        .iter()
        .map(|session| SessionView {
            kind: session.label().to_owned(),
            processes: session.processes.len(),
            rss_bytes: session.rss_bytes,
            cpu_percent: session.cpu_percent,
            recommendation: session.recommendation.recommendation.label().to_owned(),
            activity: session.activity.label().to_owned(),
            project: session
                .project
                .as_ref()
                .map(|item| item.0.display().to_string()),
            planned: planned.contains(&session.id),
        })
        .collect()
}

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

/// Browser process pressure. Tab counts only with a fresh companion.
#[must_use]
pub fn list_browser() -> BrowserView {
    let mut sampler = ProcessSampler::new();
    let mut snapshot = sampler.refresh(Duration::from_millis(200));
    snapshot.resolve_parents();
    let _ = enrich_network(&mut snapshot.processes);
    let locations = UserLocations::current();
    let roots = AttributionRoots {
        projects: vec![locations.home.clone()],
        current_project: None,
    };
    let sessions = sessions_from_snapshot(&mut snapshot, &roots);
    let pressure = BrowserPressure::from_live(&sessions, &snapshot.processes);
    let now_ms = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|item| u64::try_from(item.as_millis()).unwrap_or(0))
        .unwrap_or(0);
    let stored = load_snapshot(&locations.app_data).ok().flatten();
    let companion = if stored.as_ref().is_some_and(|item| item.is_fresh(now_ms)) {
        "connected"
    } else if stored.is_some() {
        "stale"
    } else {
        "disconnected"
    };
    BrowserView {
        companion: companion.to_owned(),
        hosts: pressure.hosts.len(),
        rss_bytes: pressure.rss_bytes(),
        tabs: stored
            .as_ref()
            .filter(|item| item.is_fresh(now_ms))
            .map(|item| item.tabs.tabs.len()),
    }
}

fn planned_ids(
    sessions: &[sweeploom_core::LiveSession],
    current_project: Option<&ProjectId>,
    free_ram_gb: Option<f64>,
    reduce_cpu: Option<f32>,
    quiet: bool,
) -> Vec<sweeploom_core::SessionId> {
    if quiet {
        return plan_quiet_workstation(sessions, current_project);
    }
    let mut ids = Vec::new();
    if let Some(gb) = free_ram_gb {
        ids.extend(plan_free_ram(sessions, (gb * 1_000_000_000.0) as u64));
    }
    if let Some(cpu) = reduce_cpu {
        for id in plan_reduce_cpu(sessions, cpu) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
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
        assert!(report
            .error
            .as_deref()
            .unwrap_or("")
            .contains("confirm=true"));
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
