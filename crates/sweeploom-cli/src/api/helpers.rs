//! Shared sampling and review helpers for API operations.

use std::path::Path;
use std::time::Duration;

use sweeploom_core::ProjectId;
use sweeploom_dev::{collect_review_from, ReviewRow};
use sweeploom_general::collect_offers;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;
use sweeploom_session::{plan_free_ram, plan_quiet_workstation, plan_reduce_cpu};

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

pub(crate) fn sample_processes() -> Vec<sweeploom_core::ProcessSnapshot> {
    let mut sampler = ProcessSampler::new();
    sampler.refresh(Duration::from_millis(80)).processes
}

pub(crate) fn planned_ids(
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
