//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.

mod ops;
mod types;

pub use ops::{
    advise_one, apply_cleanup, cleanup_candidates, disk_inventory, explain_candidate,
    list_ai_stores, list_browser, list_projects, list_sessions, list_sessions_plan,
};
pub use types::{
    AiChildView, AiStoreView, ApplyReport, ApplyRequest, BrowserView, CandidateView, DiskChild,
    DiskInventory, ProjectView, SessionView,
};

#[cfg(test)]
mod tests {
    use sweeploom_ai::AiClass;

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
        assert!(
            report
                .error
                .as_deref()
                .unwrap_or("")
                .contains("confirm=true")
        );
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
