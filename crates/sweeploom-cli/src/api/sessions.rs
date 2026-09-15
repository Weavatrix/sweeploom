use std::time::Duration;

use serde::Serialize;
use sweeploom_core::ProjectId;
use sweeploom_network::enrich_network;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;
use sweeploom_session::{
    AttributionRoots, plan_free_ram, plan_quiet_workstation, plan_reduce_cpu,
    sessions_from_snapshot,
};

/// Live session row. Command lines are omitted on purpose.
#[derive(Clone, Debug, Serialize)]
pub struct SessionView {
    /// Session kind label.
    pub kind: String,
    /// Process count.
    pub processes: usize,
    /// Combined RSS.
    pub rss_bytes: u64,
    /// Combined CPU percent.
    pub cpu_percent: f32,
    /// Recommendation label.
    pub recommendation: String,
    /// Activity label.
    pub activity: String,
    /// Project path, if attributed.
    pub project: Option<String>,
    /// True when a RAM/CPU/quiet plan would include this session (dry-run).
    pub planned: bool,
}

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
