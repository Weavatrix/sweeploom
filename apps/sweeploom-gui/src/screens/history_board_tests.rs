use std::collections::HashSet;
use std::time::{Duration, SystemTime};

use sweeploom_core::{NetworkSnapshot, ProcessKey, ProcessSafetyClass, ProcessSnapshot};
use sweeploom_history::HistoryStore;

use super::history_board::{HistoryBoard, View};
use super::history_rows::Line;
use crate::sort::{Col, Sort};

#[test]
fn scrolling_reuses_rows_until_the_sample_changes() {
    let key = ProcessKey::new(7, Some(SystemTime::UNIX_EPOCH));
    let mut process = process(key, "demo", 4.0, 1_000);
    let mut history = HistoryStore::default();
    let captured = SystemTime::UNIX_EPOCH + Duration::from_secs(10);
    history.record(std::slice::from_ref(&process), captured);
    let sessions = Vec::new();
    let expanded = HashSet::new();
    let mut board = HistoryBoard::default();
    ensure_at(
        &mut board,
        &process,
        &history,
        &sessions,
        &expanded,
        captured,
        Sort::size_desc(),
    );
    assert_eq!(board.row_builds, 1);
    assert_eq!(cpu_of(&board.lines[0]), 4.0);
    ensure_at(
        &mut board,
        &process,
        &history,
        &sessions,
        &expanded,
        captured,
        Sort::size_desc(),
    );
    assert_eq!(board.row_builds, 1, "scroll must not rebuild rows");
    ensure_at(
        &mut board,
        &process,
        &history,
        &sessions,
        &expanded,
        captured,
        Sort {
            col: Col::Name,
            desc: false,
        },
    );
    assert_eq!(board.row_builds, 1, "sort reuses the cached rows");
    process.cpu_percent = 9.0;
    let later = captured + Duration::from_secs(1);
    history.record(std::slice::from_ref(&process), later);
    ensure_at(
        &mut board,
        &process,
        &history,
        &sessions,
        &expanded,
        later,
        Sort {
            col: Col::Name,
            desc: false,
        },
    );
    assert_eq!(board.row_builds, 2);
    assert_eq!(cpu_of(&board.lines[0]), 9.0);
}

fn ensure_at(
    board: &mut HistoryBoard,
    process: &ProcessSnapshot,
    history: &HistoryStore,
    sessions: &[sweeploom_core::LiveSession],
    expanded: &HashSet<String>,
    captured: SystemTime,
    sort: Sort,
) {
    board.ensure(&View {
        captured,
        processes: std::slice::from_ref(process),
        history,
        sessions,
        sort,
        expanded,
    });
}

fn cpu_of(line: &Line) -> f32 {
    match line {
        Line::Group { cpu, .. } => *cpu,
        Line::Item(item) => item.cpu,
    }
}

fn process(key: ProcessKey, name: &str, cpu: f32, rss: u64) -> ProcessSnapshot {
    ProcessSnapshot {
        key,
        pid: key.pid,
        parent: None,
        name: name.to_owned(),
        exe: None,
        cwd: None,
        command: vec![name.to_owned()],
        started_at: Some(SystemTime::UNIX_EPOCH),
        runtime: Duration::from_secs(3),
        rss_bytes: rss,
        virtual_bytes: rss,
        cpu_percent: cpu,
        accumulated_cpu_ms: 0,
        disk_read_delta: 0,
        disk_write_delta: 0,
        network: NetworkSnapshot::default(),
        project: None,
        session: None,
        safety_class: ProcessSafetyClass::UserApp,
    }
}
