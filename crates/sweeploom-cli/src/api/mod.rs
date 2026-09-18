//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.

/// Public data models for API responses.
pub mod models;
/// Session listing and planning operations.
pub mod sessions;
/// Disk inventory and storage scanning.
pub mod inventory;
/// Cleanup candidate identification and explanation.
pub mod candidates;
/// Cleanup application and execution.
pub mod apply;

pub use models::{
    AiChildView, AiStoreView, ApplyReport, ApplyRequest, BrowserView, CandidateView, DiskChild,
    DiskInventory, ProjectView, SessionView,
};
pub use sessions::{list_browser, list_sessions, list_sessions_plan};
pub use inventory::{advise_one, disk_inventory, list_ai_stores, list_projects};
pub use candidates::{cleanup_candidates, explain_candidate};
pub use apply::apply_cleanup;
pub use sweeploom_ai::AiClass;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_apply_without_confirm_does_not_run() {
        let report = apply_cleanup(ApplyRequest {
            confirm: false,
            root: std::env::temp_dir(),
            ids: Vec::new(),
        });
        assert!(!report.ok);
        assert_eq!(report.deleted, 0);
        assert!(report.error.as_deref().unwrap_or("").contains("confirm=true"));
    }

    #[test]
    fn advise_does_not_claim_history() {
        assert_eq!(
            advise_one("history.jsonl", AiClass::History, None).label(),
            ""
        );
        assert_eq!(
            advise_one("AGENTS.md", AiClass::Context, None).label(),
            "keep"
        );
    }
}
