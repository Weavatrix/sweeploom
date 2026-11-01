//! Names the processes inside a session's summed RSS.

use sweeploom_core::{LiveSession, ProcessSnapshot};
use sweeploom_session::node_identity;

use super::session_lookup::ProcessIndex;
use crate::format::format_bytes;

/// Short table line, plus a hover that lists the largest members.
///
/// RSS is a sum. One process that holds at least a quarter of that sum is
/// named. Otherwise the line says how many processes share it.
pub(super) fn note(session: &LiveSession, index: &ProcessIndex<'_>) -> (String, String) {
    let mut ranked: Vec<(u64, String)> = session
        .processes
        .iter()
        .filter_map(|key| index.get(*key))
        .map(|process| (process.rss_bytes, process_label(process)))
        .collect();
    ranked.sort_by_key(|item| std::cmp::Reverse(item.0));
    let total = ranked
        .iter()
        .fold(0_u64, |sum, (bytes, _)| sum.saturating_add(*bytes));
    let hold = short_hold(&ranked, total);
    let largest = ranked
        .iter()
        .take(4)
        .map(|(bytes, name)| format!("{name}  {}", format_bytes(*bytes)))
        .collect::<Vec<_>>()
        .join("\n");
    let tip = format!(
        "Sum of {} processes' resident memory.\nShared pages are counted in each process, so adding sessions can pass the RAM actually in use.\nLargest:\n{largest}",
        ranked.len()
    );
    (hold, tip)
}

fn short_hold(ranked: &[(u64, String)], total: u64) -> String {
    match ranked.first() {
        None => "No sampled process".into(),
        Some((bytes, name)) if total == 0 || bytes.saturating_mul(4) >= total => {
            format!("{name} {}", format_bytes(*bytes))
        }
        Some(_) => format!("{} processes", ranked.len()),
    }
}

fn process_label(process: &ProcessSnapshot) -> String {
    node_identity(process)
        .map(|item| item.workload)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            if process.name.is_empty() {
                format!("PID {}", process.pid)
            } else {
                process.name.clone()
            }
        })
}
