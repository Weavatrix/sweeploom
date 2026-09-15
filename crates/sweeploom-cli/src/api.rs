//! Shared SweepLoom CLI / MCP operations. Inspect first; apply is explicit.
//!
//! Submodules by concern:
//! - `views`: serializable rows shared by both surfaces.
//! - `live`: live sessions and browser pressure (never terminates).
//! - `disk`: disk inventory and project heat (metadata only).
//! - `ai`: AI store inspection and context advice.
//! - `cleanup`: cleanup candidates and explicit apply.

mod ai;
mod cleanup;
mod disk;
mod live;
mod views;

pub use ai::{advise_one, list_ai_stores};
pub use cleanup::{apply_cleanup, cleanup_candidates, explain_candidate};
pub use disk::{disk_inventory, list_projects};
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
