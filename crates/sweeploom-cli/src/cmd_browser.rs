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
    println!("{}", tabs_line(stored.as_ref(), now_ms));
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

/// Format the `tabs=` status line for a possibly-stale stored snapshot.
fn tabs_line(stored: Option<&StoredCompanion>, now_ms: u64) -> String {
    match stored.filter(|item| item.is_fresh(now_ms)) {
        Some(item) => format!(
            "tabs={} discard_suggestions={} written_ms={}",
            item.tabs.tabs.len(),
            item.tabs.discard_count(now_ms),
            item.written_unix_ms
        ),
        None => "tab lastAccessed unavailable without the companion; not shown as zero".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sweeploom_browser::{CompanionTabs, TabSnapshot};

    fn tabs_payload(count: usize) -> CompanionTabs {
        CompanionTabs {
            tabs: (0..count)
                .map(|id| TabSnapshot {
                    tab_id: id as i64,
                    window_id: 1,
                    title: "t".into(),
                    url: "https://example.com".into(),
                    last_accessed_ms: Some(0),
                    pinned: false,
                    audible: false,
                    discarded: false,
                    incognito: false,
                })
                .collect(),
            active_tab_id: None,
        }
    }

    /// `sweeploom browser` prints "companion=stale" once the native host has
    /// not refreshed the snapshot within `StoredCompanion::is_fresh`'s window,
    /// but the module's own header promises "no fake tab counts". A stale
    /// snapshot is stdout stale data (the browser may have closed those tabs
    /// long ago), so the `tabs=`/`discard_suggestions=` line must not be
    /// derived from it — it must fall back to the "unavailable" message, the
    /// same way `api::list_browser` already filters on `is_fresh` before
    /// reporting a tab count.
    #[test]
    fn stale_companion_snapshot_does_not_report_a_tab_count() {
        let stored = StoredCompanion {
            written_unix_ms: 0,
            tabs: tabs_payload(3),
            instance_id: String::new(),
            epoch: 0,
        };
        let now_ms = sweeploom_browser::FRESH_MS + 1;
        assert!(!stored.is_fresh(now_ms), "test setup must use a stale snapshot");

        let line = tabs_line(Some(&stored), now_ms);
        assert!(
            !line.contains("tabs="),
            "a stale companion snapshot must not report a tab count: {line}"
        );
        assert!(line.contains("unavailable"));
    }

    #[test]
    fn fresh_companion_snapshot_reports_tab_count() {
        let stored = StoredCompanion {
            written_unix_ms: 1_000,
            tabs: tabs_payload(2),
            instance_id: String::new(),
            epoch: 0,
        };
        let now_ms = 1_000;
        assert!(stored.is_fresh(now_ms), "test setup must use a fresh snapshot");

        let line = tabs_line(Some(&stored), now_ms);
        assert!(line.contains("tabs=2"), "{line}");
    }

    #[test]
    fn no_snapshot_reports_unavailable() {
        let line = tabs_line(None, 0);
        assert!(line.contains("unavailable"));
    }
}
