//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.

mod ops;
mod views;

pub use ops::{
    advise_one, apply_cleanup, cleanup_candidates, disk_inventory, explain_candidate,
    list_ai_stores, list_browser, list_projects, list_sessions, list_sessions_plan,
};
pub use views::{
    AiChildView, AiStoreView, ApplyReport, ApplyRequest, BrowserView, CandidateView, DiskChild,
    DiskInventory, ProjectView, SessionView,
};
