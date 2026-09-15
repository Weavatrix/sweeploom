//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.
//!
//! Split by concern:
//! - [`views`]: serializable rows returned to the CLI and MCP.
//! - [`live`]: live sessions (with dry-run plans) and browser pressure.
//! - [`inventory`]: disk trees, project heat, and AI stores (metadata only).
//! - [`cleanup`]: cleanup candidates, explanations, and the explicit apply.

mod cleanup;
mod inventory;
mod live;
mod views;

pub use cleanup::{apply_cleanup, cleanup_candidates, explain_candidate};
pub use inventory::{advise_one, disk_inventory, list_ai_stores, list_projects};
pub use live::{list_browser, list_sessions, list_sessions_plan};
pub use views::{
    AiChildView, AiStoreView, ApplyReport, ApplyRequest, BrowserView, CandidateView, DiskChild,
    DiskInventory, ProjectView, SessionView,
};

#[cfg(test)]
mod tests {
    use super::*;
    use sweeploom_ai::AiClass;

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
