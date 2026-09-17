use std::time::Duration;
use sweeploom_process::ProcessSampler;

pub(super) fn sample_processes() -> Vec<sweeploom_core::ProcessSnapshot> {
    let mut sampler = ProcessSampler::new();
    sampler.refresh(Duration::from_millis(80)).processes
}
