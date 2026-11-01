//! Browser screen pane state.

use std::collections::HashSet;

use sweeploom_core::{ProcessKey, SessionId};

use crate::sort::Sort;

/// Sub-view on the Browser screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserPane {
    /// OS process trees.
    Trees,
    /// One row per browser process.
    Tabs,
    /// Saved URLs.
    Later,
}

/// Selection and sort for Browser.
pub struct BrowserUi {
    /// Visible pane.
    pub pane: BrowserPane,
    /// Process table sort.
    pub tree_sort: Sort,
    /// Tab table sort.
    pub tab_sort: Sort,
    /// Stoppable trees checked for helper stop.
    pub tree_ids: HashSet<SessionId>,
    /// Row opened for member details.
    pub selected_tree: Option<SessionId>,
    /// Process opened on the Tabs pane.
    pub selected_tab: Option<ProcessKey>,
    /// Later URLs checked for reopen/remove.
    pub later_urls: HashSet<String>,
    /// Confirm stop helpers.
    pub confirm_helpers: bool,
    /// Confirm close of the selected tab process.
    pub confirm_tab: bool,
}

impl Default for BrowserUi {
    fn default() -> Self {
        Self {
            pane: BrowserPane::Trees,
            tree_sort: Sort::size_desc(),
            tab_sort: Sort::size_desc(),
            tree_ids: HashSet::new(),
            selected_tree: None,
            selected_tab: None,
            later_urls: HashSet::new(),
            confirm_helpers: false,
            confirm_tab: false,
        }
    }
}
