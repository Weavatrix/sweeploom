//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.

mod views;
mod session;
mod disk;
mod ai;
mod cleanup;

pub use views::{
    SessionView, DiskChild, DiskInventory, ProjectView, AiChildView, AiStoreView,
    CandidateView, BrowserView, ApplyReport, ApplyRequest,
};
pub use session::{list_sessions, list_sessions_plan, list_browser};
pub use disk::{disk_inventory, list_projects};
pub use ai::{list_ai_stores, advise_one, cleanup_candidates, explain_candidate};
pub use cleanup::apply_cleanup;
