use std::time::Duration;

use sweeploom_network::enrich_network;
use sweeploom_process::{ProcessSampler, ProcessSnapshotSet};

pub(crate) fn sample_processes() -> Vec<sweeploom_core::ProcessSnapshot> {
    let mut sampler = ProcessSampler::new();
    sampler.refresh(Duration::from_millis(80)).processes
}

pub(crate) fn refresh_snapshot(duration: Duration) -> ProcessSnapshotSet {
    let mut sampler = ProcessSampler::new();
    let mut snapshot = sampler.refresh(duration);
    snapshot.resolve_parents();
    let _ = enrich_network(&mut snapshot.processes);
    snapshot
}
