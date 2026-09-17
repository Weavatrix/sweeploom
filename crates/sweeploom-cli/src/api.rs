//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.

mod ai_store;
mod browser;
mod cleanup;
mod disk;
mod projects;
mod sessions;

pub use ai_store::{advise_one, list_ai_stores, AiChildView, AiStoreView};
pub use browser::{list_browser, BrowserView};
pub use cleanup::{
    apply_cleanup, cleanup_candidates, explain_candidate, ApplyReport, ApplyRequest, CandidateView,
};
pub use disk::{disk_inventory, DiskChild, DiskInventory};
pub use projects::{list_projects, ProjectView};
pub use sessions::{list_sessions, list_sessions_plan, SessionView};
