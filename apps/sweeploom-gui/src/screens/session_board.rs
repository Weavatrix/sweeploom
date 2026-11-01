//! Cached Sessions table. A scroll frame reuses the last built rows.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

use sweeploom_core::{LiveSession, ProcessSnapshot};

use super::session_label;
use super::session_lookup::ProcessIndex;
use super::session_rows::{self, Line, SessionRow};
use crate::node_versions::NodeVersions;
use crate::sort::Sort;

#[derive(Clone, PartialEq, Eq)]
struct RowsKey {
    captured: Option<SystemTime>,
    processes: u64,
    sessions: u64,
    search: String,
    show_all: bool,
    versions: u64,
    sampled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct LinesKey {
    sort: Sort,
    expanded: u64,
}

/// Inputs for one Sessions frame. Rows are rebuilt only when the sample changes.
pub(super) struct BoardView<'a> {
    /// Live sessions.
    pub sessions: &'a [LiveSession],
    /// Processes from the current sample.
    pub processes: &'a [ProcessSnapshot],
    /// Sample time. `None` before the first sample.
    pub captured_at: Option<SystemTime>,
    /// True once a process sample exists.
    pub sampled: bool,
    /// Queried Node versions.
    pub versions: &'a NodeVersions,
    /// Toolbar filter.
    pub search: &'a str,
    /// Dev sessions or every app.
    pub show_all: bool,
    /// Column sort.
    pub sort: Sort,
    /// Open group keys.
    pub expanded: &'a HashSet<String>,
}

/// Rows, grouped lines and the header counts for the Sessions screen.
#[derive(Default)]
pub struct SessionBoard {
    rows_key: Option<RowsKey>,
    lines_key: Option<LinesKey>,
    /// Filtered session rows. Indexes point into the live session list.
    pub rows: Vec<SessionRow>,
    /// Grouped lines in the current sort.
    pub lines: Vec<Line>,
    /// Header under the page title.
    pub caption: String,
    /// Sessions hidden by the dev-sessions filter.
    pub hidden: usize,
    /// How many times the row list was rebuilt. Scroll frames must not bump this.
    pub(crate) row_builds: u32,
}

impl SessionBoard {
    /// Rebuild rows only when the sample, filter or Node versions change.
    ///
    /// Sort and expanded groups reuse the same rows.
    pub(super) fn ensure(&mut self, view: &BoardView<'_>) {
        let search = search_key(view.search);
        // Scroll frames keep the same sample. Skip hashing every session.
        let unchanged = self.rows_key.as_ref().is_some_and(|key| {
            key.captured == view.captured_at
                && key.search == search
                && key.show_all == view.show_all
                && key.versions == view.versions.revision()
                && key.sampled == view.sampled
        });
        if !unchanged {
            let rows_key = RowsKey {
                captured: view.captured_at,
                processes: process_fp(view.processes),
                sessions: session_fp(view.sessions),
                search,
                show_all: view.show_all,
                versions: view.versions.revision(),
                sampled: view.sampled,
            };
            if self.rows_key.as_ref() != Some(&rows_key) {
                self.rebuild_rows(view, &rows_key);
                self.rows_key = Some(rows_key);
                self.lines_key = None;
            }
        }
        let lines_key = LinesKey {
            sort: view.sort,
            expanded: set_fp(view.expanded),
        };
        if self.lines_key != Some(lines_key) {
            self.lines = session_rows::table_lines(&self.rows, view.sort, view.expanded);
            self.lines_key = Some(lines_key);
        }
    }

    fn rebuild_rows(&mut self, view: &BoardView<'_>, key: &RowsKey) {
        self.row_builds = self.row_builds.saturating_add(1);
        if !key.sampled {
            self.caption = "Waiting for the first process sample…".into();
            self.hidden = 0;
            self.rows.clear();
            return;
        }
        let index = ProcessIndex::new(view.processes);
        let now = view.captured_at.unwrap_or_else(SystemTime::now);
        self.hidden = view
            .sessions
            .iter()
            .filter(|session| !session_label::is_spotlight(session, &index))
            .count();
        self.caption = node_caption(view.sessions, view.processes, &index);
        let query = key.search.as_str();
        self.rows = view
            .sessions
            .iter()
            .enumerate()
            .filter(|(_, session)| key.show_all || session_label::is_spotlight(session, &index))
            .map(|(index_in_list, session)| {
                session_label::row(index_in_list, session, &index, view.versions, now)
            })
            .filter(|row| {
                query.is_empty()
                    || format!(
                        "{} {} {} {}",
                        row.title, row.subtitle, row.project, row.source_tip
                    )
                    .to_lowercase()
                    .contains(query)
            })
            .collect();
    }
}

fn node_caption(
    sessions: &[LiveSession],
    processes: &[ProcessSnapshot],
    index: &ProcessIndex<'_>,
) -> String {
    let nodes = processes
        .iter()
        .filter(|item| sweeploom_session::is_node(item))
        .count();
    let launches = sessions
        .iter()
        .filter(|session| {
            session
                .processes
                .iter()
                .any(|key| index.get(*key).is_some_and(sweeploom_session::is_node))
        })
        .count();
    format!(
        "{} sessions · {nodes} Node processes in {launches} trees · counts include children. Select a row for script, runtime, parent and idle evidence.",
        sessions.len()
    )
}

fn search_key(search: &str) -> String {
    let trimmed = search.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        trimmed.to_lowercase()
    }
}

fn session_fp(sessions: &[LiveSession]) -> u64 {
    let mut hash = sessions.len() as u64;
    for session in sessions {
        hash = mix(hash, session.id.0);
        hash = mix(hash, session.rss_bytes);
        hash = mix(hash, u64::from(session.cpu_percent.to_bits()));
        hash = mix(hash, session.processes.len() as u64);
        if let Some(key) = session.processes.first() {
            hash = mix(hash, u64::from(key.pid));
            hash = mix(hash, key.started_at_unix_ms);
        }
        hash = mix(hash, tag(&session.kind));
        hash = mix(hash, tag(&session.activity));
        hash = mix(hash, time_ms(session.observed_last_activity));
        for port in &session.network.listening_ports {
            hash = mix(hash, u64::from(*port));
        }
        if let Some(project) = &session.project {
            hash = mix(hash, hash_of(&project.0));
        }
    }
    hash
}

fn process_fp(processes: &[ProcessSnapshot]) -> u64 {
    let mut hash = processes.len() as u64;
    for process in processes {
        hash ^= mix(process.rss_bytes, u64::from(process.cpu_percent.to_bits()))
            .wrapping_add(u64::from(process.key.pid));
    }
    hash
}

fn set_fp(items: &HashSet<String>) -> u64 {
    let mut hash = items.len() as u64;
    for item in items {
        hash ^= hash_of(item).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    hash
}

fn tag<T>(value: &T) -> u64 {
    hash_of(&std::mem::discriminant(value))
}

fn hash_of<T: Hash>(value: &T) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn time_ms(time: Option<SystemTime>) -> u64 {
    time.and_then(|item| item.duration_since(UNIX_EPOCH).ok())
        .map(|span| u64::try_from(span.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn mix(hash: u64, value: u64) -> u64 {
    hash.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(value)
}
