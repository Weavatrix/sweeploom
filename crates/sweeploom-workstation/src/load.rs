//! One host load sample: totals plus the heaviest live sessions.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sweeploom_core::{ProcessKey, ProcessSnapshot};

use sweeploom_process::{HostMemory, ProcessSampler, volume_space};
use sweeploom_session::{AttributionRoots, sessions_from_snapshot};

/// Free and total bytes of one mounted volume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VolumeSpace {
    /// Mount point.
    pub mount: PathBuf,
    /// Volume capacity.
    pub total_bytes: u64,
    /// Space available to the user.
    pub available_bytes: u64,
}

/// One live session (an agent, a build, a browser…) and what it costs right now.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionLoad {
    /// Session kind label, such as `Claude Code`, `Codex` or `Build`.
    pub kind: &'static str,
    /// What a person would call it: the app bundle or executable of its largest
    /// member, or `iOS Simulator` for a simulated device.
    pub name: Option<String>,
    /// Member process count.
    pub processes: usize,
    /// Summed resident memory. Shared pages are counted in every member.
    pub rss_bytes: u64,
    /// Summed CPU percent; one busy core is 100.
    pub cpu_percent: f32,
    /// Attributed project directory, when one of the caller's roots contains it.
    pub project: Option<PathBuf>,
}

/// Host totals and the heaviest sessions at one moment.
#[derive(Clone, Debug)]
pub struct HostLoad {
    /// When the sample was taken.
    pub captured_at: SystemTime,
    /// Physical memory and swap.
    pub memory: HostMemory,
    /// Global CPU usage percent (0–100 across all cores).
    pub cpu_percent: f32,
    /// Logical CPU cores.
    pub logical_cores: usize,
    /// Physical CPU cores, when the OS reports them.
    pub physical_cores: Option<usize>,
    /// Mounted volumes with a nonzero capacity.
    pub volumes: Vec<VolumeSpace>,
    /// Heaviest sessions first, by resident memory then CPU.
    pub sessions: Vec<SessionLoad>,
}

/// Sample the host once. `cpu_gap` is slept between the two CPU refreshes the OS
/// needs; 200 ms is a good default. `project_roots` attribute sessions to projects.
/// At most `max_sessions` sessions are returned.
#[must_use]
pub fn host_load(cpu_gap: Duration, project_roots: &[PathBuf], max_sessions: usize) -> HostLoad {
    let mut sampler = ProcessSampler::new();
    let mut snapshot = sampler.refresh(cpu_gap);
    let roots = AttributionRoots {
        projects: project_roots.to_vec(),
        current_project: None,
    };
    let live = sessions_from_snapshot(&mut snapshot, &roots);
    let members: HashMap<ProcessKey, &ProcessSnapshot> = snapshot
        .processes
        .iter()
        .map(|process| (process.key, process))
        .collect();
    let mut sessions: Vec<SessionLoad> = live
        .iter()
        .map(|session| SessionLoad {
            kind: session.label(),
            name: session_name(&session.processes, &members),
            processes: session.processes.len(),
            rss_bytes: session.rss_bytes,
            cpu_percent: session.cpu_percent,
            project: session.project.as_ref().map(|item| item.0.clone()),
        })
        .collect();
    sessions.sort_by(|left, right| {
        right
            .rss_bytes
            .cmp(&left.rss_bytes)
            .then(right.cpu_percent.total_cmp(&left.cpu_percent))
    });
    sessions.truncate(max_sessions);
    HostLoad {
        captured_at: snapshot.captured_at,
        memory: snapshot.memory,
        cpu_percent: snapshot.cpu.usage_percent,
        logical_cores: snapshot.cpu.cores.len(),
        physical_cores: snapshot.cpu.physical_cores,
        volumes: volumes(),
        sessions,
    }
}

fn session_name(
    keys: &[ProcessKey],
    members: &HashMap<ProcessKey, &ProcessSnapshot>,
) -> Option<String> {
    let largest = keys
        .iter()
        .filter_map(|key| members.get(key))
        .max_by_key(|process| process.rss_bytes)?;
    let Some(exe) = &largest.exe else {
        return (!largest.name.is_empty()).then(|| largest.name.clone());
    };
    Some(process_name(exe).unwrap_or_else(|| largest.name.clone()))
}

/// `iOS Simulator` inside a simulator runtime, else the outermost `.app` bundle.
pub(crate) fn process_name(exe: &Path) -> Option<String> {
    let text = exe.to_string_lossy();
    if text.contains("/CoreSimulator/") {
        return Some("iOS Simulator".to_owned());
    }
    exe.components()
        .filter_map(|part| part.as_os_str().to_str())
        .find_map(|part| part.strip_suffix(".app"))
        .map(str::to_owned)
        .or_else(|| {
            exe.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
}

fn volumes() -> Vec<VolumeSpace> {
    let mut seen = Vec::<PathBuf>::new();
    volume_space()
        .into_iter()
        .filter(|(_, total, _)| *total > 0)
        .filter_map(|(mount, total_bytes, available_bytes)| {
            if seen.contains(&mount) {
                return None;
            }
            seen.push(mount.clone());
            Some(VolumeSpace {
                mount,
                total_bytes,
                available_bytes,
            })
        })
        .collect()
}
