//! `sweeploom browser` — process-level pressure, no fake tab counts.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sweeploom_browser::{BrowserPressure, StoredCompanion, load_snapshot};
use sweeploom_network::enrich_network;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;
use sweeploom_session::{AttributionRoots, sessions_from_snapshot};

use crate::bytes::format_bytes;

pub fn run() {
    let mut sampler = ProcessSampler::new();
    let mut snapshot = sampler.refresh(Duration::from_millis(200));
    snapshot.resolve_parents();
    let _capability = enrich_network(&mut snapshot.processes);
    let locations = UserLocations::current();
    let roots = AttributionRoots {
        projects: vec![locations.home.clone()],
        current_project: None,
    };
    let sessions = sessions_from_snapshot(&mut snapshot, &roots);
    let mut pressure = BrowserPressure::from_live(&sessions, &snapshot.processes);
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|item| u64::try_from(item.as_millis()).unwrap_or(0))
        .unwrap_or(0);
    let stored = load_snapshot(&locations.app_data).ok().flatten();
    pressure.companion_connected = stored.as_ref().is_some_and(|item| item.is_fresh(now_ms));
    println!(
        "companion={} hosts={} rss={}",
        if pressure.companion_connected {
            "connected"
        } else if stored.is_some() {
            "stale"
        } else {
            "disconnected"
        },
        pressure.hosts.len(),
        format_bytes(pressure.rss_bytes())
    );
    println!("{}", tab_detail_line(stored.as_ref(), now_ms));
    if pressure.hosts.is_empty() {
        println!("no browser process trees");
        return;
    }
    for host in &pressure.hosts {
        println!(
            "{:<8} sessions={:<3} proc={:<4} rss={:<10} cpu={:>5.1}%",
            host.family,
            host.sessions,
            host.processes,
            format_bytes(host.rss_bytes),
            host.cpu_percent
        );
    }
}

fn tab_detail_line(stored: Option<&StoredCompanion>, now_ms: u64) -> String {
    match stored {
        Some(item) if item.is_fresh(now_ms) => format!(
            "tabs={} discard_suggestions={} written_ms={}",
            item.tabs.tabs.len(),
            item.tabs.discard_count(now_ms),
            item.written_unix_ms
        ),
        Some(_) => {
            "tab lastAccessed unavailable from stale companion snapshot; not shown as current"
                .to_owned()
        }
        None => "tab lastAccessed unavailable without the companion; not shown as zero".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sweeploom_browser::{CompanionTabs, FRESH_MS};

    #[test]
    fn stale_snapshot_does_not_report_tab_details() {
        let stored = StoredCompanion {
            written_unix_ms: 0,
            tabs: CompanionTabs::default(),
            instance_id: String::new(),
            epoch: 0,
        };

        let line = tab_detail_line(Some(&stored), FRESH_MS + 1);

        assert_eq!(
            line,
            "tab lastAccessed unavailable from stale companion snapshot; not shown as current"
        );
    }
}
