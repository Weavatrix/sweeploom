//! Hierarchical grouping: project → terminal/agent session → helpers.

use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use sweeploom_core::{
    LiveSession, ProcessKey, ProcessSafetyClass, ProcessSnapshot, Recommendation, SessionActivity,
    SessionDiskUsage, SessionId, SessionKind, SessionNetworkUsage, SessionRecommendation,
    SessionSafety,
};

use crate::detectors::classify_process;
use crate::forgotten::safety_from_class;

/// Group processes into logical sessions.
#[must_use]
pub fn group_sessions(processes: &[ProcessSnapshot]) -> Vec<LiveSession> {
    let by_key: HashMap<ProcessKey, &ProcessSnapshot> = processes
        .iter()
        .map(|process| (process.key, process))
        .collect();
    let children = child_index(processes);
    let kinds = kind_index(processes);
    let mut assigned: HashSet<ProcessKey> = HashSet::new();
    let mut sessions = Vec::new();

    let mut roots: Vec<&ProcessSnapshot> = processes
        .iter()
        .filter(|process| kinds.contains_key(&process.key))
        .filter(|process| is_owning_root(process, &by_key, &kinds))
        .collect();
    roots.sort_by_key(|process| ancestry_depth(process, &by_key));

    for root in roots {
        if assigned.contains(&root.key) {
            continue;
        }
        let kind = kinds
            .get(&root.key)
            .copied()
            .unwrap_or(SessionKind::Unknown);
        let members = collect_descendants(root.key, &kinds, &children, &assigned);
        for member in &members {
            assigned.insert(*member);
        }
        sessions.push(build_session(session_id(root.key), kind, &members, &by_key));
    }

    for process in processes {
        if assigned.contains(&process.key)
            || process.safety_class == ProcessSafetyClass::SystemCritical
            || leftover_waits_for_parent(process, &assigned, &by_key)
        {
            continue;
        }
        let members = collect_unassigned(process.key, &by_key, &children, &assigned);
        for member in &members {
            assigned.insert(*member);
        }
        sessions.push(build_session(
            session_id(process.key),
            SessionKind::GenericApp,
            &members,
            &by_key,
        ));
    }

    sessions.sort_by_key(|session| std::cmp::Reverse(session.rss_bytes));
    sessions
}

fn session_id(root: ProcessKey) -> SessionId {
    SessionId(u64::from(root.pid) << 32 ^ root.started_at_unix_ms)
}

fn kind_index(processes: &[ProcessSnapshot]) -> HashMap<ProcessKey, SessionKind> {
    processes
        .iter()
        .filter_map(|process| classify_process(process).map(|item| (process.key, item.kind)))
        .collect()
}

fn is_owning_root(
    process: &ProcessSnapshot,
    by_key: &HashMap<ProcessKey, &ProcessSnapshot>,
    kinds: &HashMap<ProcessKey, SessionKind>,
) -> bool {
    let Some(kind) = kinds.get(&process.key).copied() else {
        return false;
    };
    let mut parent = process.parent;
    while let Some(key) = parent {
        let Some(item) = by_key.get(&key) else {
            break;
        };
        if kinds.get(&item.key).is_some_and(|found| *found == kind) {
            return false;
        }
        parent = item.parent;
    }
    true
}

fn ancestry_depth(
    process: &ProcessSnapshot,
    by_key: &HashMap<ProcessKey, &ProcessSnapshot>,
) -> u32 {
    let mut depth = 0;
    let mut parent = process.parent;
    while let Some(key) = parent {
        depth += 1;
        parent = by_key.get(&key).and_then(|item| item.parent);
        if depth > 64 {
            break;
        }
    }
    depth
}

fn child_index(processes: &[ProcessSnapshot]) -> HashMap<ProcessKey, Vec<ProcessKey>> {
    let mut children: HashMap<ProcessKey, Vec<ProcessKey>> = HashMap::new();
    for process in processes {
        if let Some(parent) = process.parent {
            children.entry(parent).or_default().push(process.key);
        }
    }
    children
}

fn collect_descendants(
    root: ProcessKey,
    kinds: &HashMap<ProcessKey, SessionKind>,
    children: &HashMap<ProcessKey, Vec<ProcessKey>>,
    assigned: &HashSet<ProcessKey>,
) -> Vec<ProcessKey> {
    let root_kind = kinds.get(&root).copied();
    walk_tree(root, children, |key| {
        if assigned.contains(&key) {
            return false;
        }
        kinds
            .get(&key)
            .copied()
            .is_none_or(|kind| Some(kind) == root_kind)
    })
}

fn leftover_waits_for_parent(
    process: &ProcessSnapshot,
    assigned: &HashSet<ProcessKey>,
    by_key: &HashMap<ProcessKey, &ProcessSnapshot>,
) -> bool {
    let Some(parent) = process.parent else {
        return false;
    };
    if assigned.contains(&parent) {
        return false;
    }
    by_key
        .get(&parent)
        .is_some_and(|item| item.safety_class != ProcessSafetyClass::SystemCritical)
}

fn collect_unassigned(
    root: ProcessKey,
    by_key: &HashMap<ProcessKey, &ProcessSnapshot>,
    children: &HashMap<ProcessKey, Vec<ProcessKey>>,
    assigned: &HashSet<ProcessKey>,
) -> Vec<ProcessKey> {
    walk_tree(root, children, |key| {
        if assigned.contains(&key) {
            return false;
        }
        by_key
            .get(&key)
            .is_some_and(|process| process.safety_class != ProcessSafetyClass::SystemCritical)
    })
}

/// Parent links are recorded in snapshot order, then walked once.
fn walk_tree(
    root: ProcessKey,
    children: &HashMap<ProcessKey, Vec<ProcessKey>>,
    mut take: impl FnMut(ProcessKey) -> bool,
) -> Vec<ProcessKey> {
    let mut members = vec![root];
    let mut seen = HashSet::from([root]);
    let mut index = 0;
    while index < members.len() {
        let parent = members[index];
        index += 1;
        let Some(kids) = children.get(&parent) else {
            continue;
        };
        for key in kids {
            if seen.contains(key) || !take(*key) {
                continue;
            }
            seen.insert(*key);
            members.push(*key);
        }
    }
    members
}

fn build_session(
    id: SessionId,
    kind: SessionKind,
    members: &[ProcessKey],
    by_key: &HashMap<ProcessKey, &ProcessSnapshot>,
) -> LiveSession {
    let snapshots: Vec<&&ProcessSnapshot> =
        members.iter().filter_map(|key| by_key.get(key)).collect();
    let rss_bytes = snapshots.iter().map(|item| item.rss_bytes).sum();
    let cpu_percent = snapshots.iter().map(|item| item.cpu_percent).sum();
    let started_at = snapshots.iter().filter_map(|item| item.started_at).min();
    let project = snapshots.iter().find_map(|item| {
        item.project.as_ref().and_then(|attribution| {
            if attribution.confidence == sweeploom_core::Confidence::Exact
                || attribution.confidence == sweeploom_core::Confidence::Strong
            {
                Some(attribution.project.clone())
            } else {
                None
            }
        })
    });
    let safety = snapshots
        .iter()
        .map(|item| safety_from_class(item.safety_class))
        .find(|item| item.terminate_disabled)
        .unwrap_or_else(SessionSafety::user);
    let listening_ports = snapshots
        .iter()
        .flat_map(|item| item.network.listening_ports.iter().copied())
        .collect();
    let disk_busy = snapshots
        .iter()
        .any(|item| item.disk_read_delta > 0 || item.disk_write_delta > 0);
    let observed_last_activity = if cpu_percent > 0.5 || disk_busy {
        Some(SystemTime::now())
    } else {
        None
    };
    LiveSession {
        id,
        kind,
        project,
        processes: members.to_vec(),
        started_at,
        observed_last_activity,
        rss_bytes,
        cpu_percent,
        disk: SessionDiskUsage {
            read_bytes: snapshots.iter().map(|item| item.disk_read_delta).sum(),
            write_bytes: snapshots.iter().map(|item| item.disk_write_delta).sum(),
        },
        network: SessionNetworkUsage {
            connections_available: snapshots
                .iter()
                .any(|item| item.network.connections_available),
            byte_rate_available: snapshots
                .iter()
                .any(|item| item.network.byte_rate_available),
            observed_rx_bytes: snapshots
                .iter()
                .map(|item| item.network.observed_rx_bytes)
                .sum(),
            observed_tx_bytes: snapshots
                .iter()
                .map(|item| item.network.observed_tx_bytes)
                .sum(),
            listening_ports,
        },
        activity: SessionActivity::Unknown,
        safety,
        recommendation: SessionRecommendation {
            recommendation: Recommendation::Keep,
            estimated_reclaimable_rss: 0,
        },
    }
}
