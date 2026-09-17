//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.

mod ai_stores;
mod browser;
mod cleanup;
mod disk;
mod models;
mod process;
mod sessions;

pub use ai_stores::{advise_one, cleanup_candidates, explain_candidate, list_ai_stores};
pub use browser::list_browser;
pub use cleanup::apply_cleanup;
pub use disk::{disk_inventory, list_projects};
pub use models::{
    AiChildView, AiStoreView, ApplyReport, ApplyRequest, BrowserView, CandidateView, DiskChild,
    DiskInventory, ProjectView, SessionView,
};
pub use sessions::{list_sessions, list_sessions_plan};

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
        use sweeploom_ai::AiClass;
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
