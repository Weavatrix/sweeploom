//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.

mod ai_store;
mod browser;
mod cleanup;
mod inventory;
mod sessions;
mod types;

pub use ai_store::{advise_one, list_ai_stores};
pub use browser::list_browser;
pub use cleanup::{apply_cleanup, cleanup_candidates, explain_candidate};
pub use inventory::{disk_inventory, list_projects};
pub use sessions::{list_sessions, list_sessions_plan};
pub use types::{
    AiChildView, AiStoreView, ApplyReport, ApplyRequest, BrowserView, CandidateView, DiskChild,
    DiskInventory, ProjectView, SessionView,
};

#[cfg(test)]
mod tests;
