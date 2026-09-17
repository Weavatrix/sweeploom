//! Browser process pressure snapshot.

use std::time::{Duration, SystemTime};

use serde::Serialize;
use sweeploom_browser::{load_snapshot, BrowserPressure};
use sweeploom_network::enrich_network;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;
use sweeploom_session::{sessions_from_snapshot, AttributionRoots};

/// Browser pressure snapshot.
#[derive(Clone, Debug, Serialize)]
pub struct BrowserView {
    /// Companion freshness.
    pub companion: String,
    /// Host count.
    pub hosts: usize,
    /// Combined browser RSS.
    pub rss_bytes: u64,
    /// Tab count when the companion is fresh.
    pub tabs: Option<usize>,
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
