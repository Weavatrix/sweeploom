//! One module per primary surface.

mod advisories;
mod ai;
mod ai_rows;
mod browser;
mod browser_later;
mod browser_state;
mod browser_tab_close;
mod browser_tab_info;
mod browser_tabs;
mod browser_tree_detail;
mod browser_trees;
mod disk_map;
mod disk_map_geom;
mod disk_map_paint;
mod explorer_rows;
mod history;
mod history_board;
mod history_rows;
mod network;
mod network_detail;
mod overview;
mod project_facts;
mod project_rows;
mod projects;
mod review;
mod session_actions;
mod session_board;
mod session_detail;
mod session_fills;
mod session_git;
mod session_label;
mod session_lookup;
mod session_members;
mod session_memory;
mod session_observe;
mod session_plan;
mod session_pressure;
mod session_raw;
mod session_rows;
mod sessions;
mod settings;
mod settings_about;
#[path = "../cleanup_ios_session.rs"]
mod simulator;
mod storage;
mod vault;
mod vault_work;

pub use advisories::ui_advisories;
pub use ai::ui_ai;
pub use ai_rows::AiGroup;
pub use browser::ui_browser;
pub use browser_state::BrowserUi;
pub use history::{HistoryView, ui_history};
pub(crate) use history_board::HistoryBoard;
pub use network::ui_network;
pub use overview::ui_overview;
pub use project_rows::ProjectGroup;
pub(crate) use project_rows::{ProjectCard, refresh_cards};
pub use projects::ui_projects;
pub(crate) use review::review_bytes;
pub use review::ui_review;
pub(crate) use session_board::SessionBoard;
pub use sessions::ui_sessions;
pub use settings::ui_settings;
pub use storage::ui_storage;
pub use vault::ui_vault;
pub use vault_work::VaultScreen;

#[cfg(test)]
mod history_board_tests;
#[cfg(test)]
mod history_rows_tests;
#[cfg(test)]
mod project_rows_tests;
#[cfg(test)]
mod session_board_tests;
#[cfg(test)]
mod session_rows_tests;
