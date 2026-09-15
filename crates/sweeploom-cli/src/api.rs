//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.

mod ai;
mod browser;
mod cleanup;
mod inventory;
mod sessions;

pub use ai::{AiChildView, AiStoreView, advise_one, list_ai_stores};
pub use browser::{BrowserView, list_browser};
pub use cleanup::{
    ApplyReport, ApplyRequest, CandidateView, apply_cleanup, cleanup_candidates, explain_candidate,
};
pub use inventory::{DiskChild, DiskInventory, ProjectView, disk_inventory, list_projects};
pub use sessions::{SessionView, list_sessions, list_sessions_plan};
