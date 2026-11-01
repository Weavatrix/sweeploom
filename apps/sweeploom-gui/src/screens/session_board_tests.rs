use std::collections::HashSet;
use std::time::{Duration, SystemTime};

use sweeploom_core::{
    LiveSession, ProcessKey, ProcessSafetyClass, ProcessSnapshot, Recommendation, SessionActivity,
    SessionDiskUsage, SessionId, SessionKind, SessionNetworkUsage, SessionRecommendation,
    SessionSafety,
};

use super::session_board::{BoardView, SessionBoard};
use super::session_label;
use super::session_lookup::ProcessIndex;
use super::session_rows::Line;
use crate::node_versions::NodeVersions;
use crate::sort::{Col, Sort};

fn process(pid: u32, parent: Option<u32>, name: &str) -> ProcessSnapshot {
    let started = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000));
    ProcessSnapshot {
        key: ProcessKey::new(pid, started),
        pid,
        parent: parent.map(|item| ProcessKey::new(item, started)),
        name: name.to_owned(),
        exe: None,
        cwd: None,
        command: vec![name.to_owned()],
        started_at: started,
        runtime: Duration::from_secs(90),
        rss_bytes: 1_000,
        virtual_bytes: 1_000,
        cpu_percent: 0.0,
        accumulated_cpu_ms: 0,
        disk_read_delta: 0,
        disk_write_delta: 0,
        network: sweeploom_core::NetworkSnapshot::default(),
        project: None,
        session: None,
        safety_class: ProcessSafetyClass::Unknown,
    }
}

fn session(id: u64, rss: u64, key: ProcessKey) -> LiveSession {
    LiveSession {
        id: SessionId(id),
        kind: SessionKind::GenericApp,
        project: None,
        processes: vec![key],
        started_at: Some(SystemTime::UNIX_EPOCH),
        observed_last_activity: None,
        rss_bytes: rss,
        cpu_percent: 0.2,
        disk: SessionDiskUsage::default(),
        network: SessionNetworkUsage::default(),
        activity: SessionActivity::Active,
        safety: SessionSafety::user(),
        recommendation: SessionRecommendation {
            recommendation: Recommendation::Keep,
            estimated_reclaimable_rss: 0,
        },
    }
}

#[test]
fn memory_line_names_a_process_that_holds_most_of_the_session() {
    let mut big = process(4, None, "SpringBoard");
    big.rss_bytes = 2_000_000_000;
    let mut small = process(5, Some(4), "logd");
    small.rss_bytes = 10_000_000;
    let mut live = session(3, big.rss_bytes + small.rss_bytes, big.key);
    live.processes.push(small.key);
    let processes = [big, small];
    let index = ProcessIndex::new(&processes);
    let row = session_label::row(
        0,
        &live,
        &index,
        &NodeVersions::default(),
        SystemTime::UNIX_EPOCH,
    );
    assert_eq!(row.memory_hold, "SpringBoard 2.0 GB");
    assert!(row.memory_tip.contains("Shared pages"));
    assert!(row.memory_tip.contains("logd  10.0 MB"));
}

#[test]
fn memory_line_says_when_no_single_process_holds_the_sum() {
    let mut processes = Vec::new();
    for pid in 1..=8 {
        let mut item = process(pid, None, "helper");
        item.rss_bytes = 500_000_000;
        processes.push(item);
    }
    let mut live = session(1, 4_000_000_000, processes[0].key);
    live.processes = processes.iter().map(|item| item.key).collect();
    let index = ProcessIndex::new(&processes);
    let row = session_label::row(
        0,
        &live,
        &index,
        &NodeVersions::default(),
        SystemTime::UNIX_EPOCH,
    );
    assert_eq!(row.memory_hold, "8 processes");
    assert!(row.memory_tip.contains("Largest:"));
    assert!(row.memory_tip.contains("helper  500.0 MB"));
}

fn title_of(line: &Line) -> &str {
    match line {
        Line::Group { title, .. } | Line::Session { title, .. } => title,
    }
}

#[test]
fn node_at_the_end_of_a_long_sample_is_still_one_lookup() {
    let mut processes: Vec<_> = (3..80).map(|pid| process(pid, None, "helper")).collect();
    processes.insert(0, process(1, None, "launchd"));
    processes.push(process(2, Some(1), "node"));
    let index = ProcessIndex::new(&processes);
    let live = session(7, 8_000, processes.last().unwrap().key);
    let row = session_label::row(
        0,
        &live,
        &index,
        &NodeVersions::default(),
        SystemTime::UNIX_EPOCH,
    );
    assert_eq!(row.node_procs, 1);
    assert!(row.source_tip.contains("launchd (PID 1)"));
}

#[test]
fn scrolling_reuses_rows_until_the_sample_or_filter_changes() {
    let heavy = process(10, None, "Zebra");
    let light = process(11, None, "Apple");
    let processes = vec![heavy.clone(), light.clone()];
    let sessions = vec![
        session(1, 90_000_000, heavy.key),
        session(2, 80_000_000, light.key),
    ];
    let versions = NodeVersions::default();
    let expanded = HashSet::new();
    let mut board = SessionBoard::default();
    let mut view = BoardView {
        sessions: &sessions,
        processes: &processes,
        captured_at: Some(SystemTime::UNIX_EPOCH),
        sampled: true,
        versions: &versions,
        search: "",
        show_all: false,
        sort: Sort::size_desc(),
        expanded: &expanded,
    };
    board.ensure(&view);
    assert_eq!(board.row_builds, 1);
    assert_eq!(title_of(&board.lines[0]), "Zebra");
    board.ensure(&view);
    assert_eq!(board.row_builds, 1, "scroll must not rebuild rows");
    view.sort = Sort {
        col: Col::Name,
        desc: false,
    };
    board.ensure(&view);
    assert_eq!(board.row_builds, 1, "sort reuses the cached rows");
    assert_eq!(title_of(&board.lines[0]), "Apple");
    view.search = "apple";
    board.ensure(&view);
    assert_eq!(board.row_builds, 2);
    assert_eq!(board.rows.len(), 1);
    assert_eq!(board.rows[0].title, "Apple");
}
