//! Close rules for one browser process on the Tabs pane.

use sweeploom_browser::{can_stop_helper, process_caption, process_role};
use sweeploom_core::{BrowserPart, ProcessSafetyClass, ProcessSnapshot, browser_identity};

use crate::app::SweepLoomApp;
use crate::widgets::{self, pointer};
use eframe::egui;

pub(super) fn bar(app: &mut SweepLoomApp, ui: &mut egui::Ui, process: &ProcessSnapshot) {
    ui.add_space(8.0);
    match close_of(process) {
        Close::Stay => {
            widgets::caption(
                ui,
                "This process stays. Close a Renderer, Content, Utility, or Extension row, or quit the browser itself.",
            );
        }
        Close::Gpu => {
            widgets::caption(
                ui,
                "The GPU process stays. Closing it can blank every window.",
            );
        }
        Close::Page => confirm(
            app,
            ui,
            process,
            "Close process",
            &format!(
                "Close {} ({})? The page it serves may go away.",
                process_caption(&process.command),
                process.pid
            ),
        ),
        Close::Quit => confirm(
            app,
            ui,
            process,
            "Quit browser",
            &format!(
                "Quit {} ({})? This closes the whole browser, not one page.",
                family(process),
                process.pid
            ),
        ),
    }
}

fn confirm(
    app: &mut SweepLoomApp,
    ui: &mut egui::Ui,
    process: &ProcessSnapshot,
    label: &str,
    message: &str,
) {
    if !app.browser.confirm_tab {
        if widgets::danger_button(ui, label, true).clicked() {
            app.browser.confirm_tab = true;
        }
        return;
    }
    ui.label(message);
    ui.horizontal(|ui| {
        if pointer(ui.button("Cancel")).clicked() {
            app.browser.confirm_tab = false;
        }
        if widgets::danger_button(ui, "Close", true).clicked() {
            let key = process.key;
            app.browser.confirm_tab = false;
            app.browser.selected_tab = None;
            super::session_actions::apply_stop(app, &[key], false);
        }
    });
}

fn family(process: &ProcessSnapshot) -> &'static str {
    browser_identity(process)
        .map(|item| item.family)
        .unwrap_or("Browser")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Close {
    Page,
    Quit,
    Gpu,
    Stay,
}

fn close_of(process: &ProcessSnapshot) -> Close {
    if process.key.started_at_unix_ms == 0
        || matches!(
            process.safety_class,
            ProcessSafetyClass::SystemCritical | ProcessSafetyClass::SystemService
        )
    {
        return Close::Stay;
    }
    let role = process_role(&process.command);
    if role == "GPU" {
        return Close::Gpu;
    }
    let extension = process
        .command
        .iter()
        .any(|part| part.eq_ignore_ascii_case("--extension-process"));
    if extension || can_stop_helper(role) {
        return Close::Page;
    }
    let main = browser_identity(process).is_some_and(|item| item.part == BrowserPart::Main);
    if main && role == "Browser" {
        Close::Quit
    } else {
        Close::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};
    use sweeploom_core::{NetworkSnapshot, ProcessKey};

    fn process(command: &[&str], class: ProcessSafetyClass) -> ProcessSnapshot {
        ProcessSnapshot {
            key: ProcessKey::new(4, Some(UNIX_EPOCH + Duration::from_secs(30))),
            pid: 4,
            parent: None,
            name: "Google Chrome".into(),
            exe: Some(std::path::PathBuf::from(
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            )),
            cwd: None,
            command: command.iter().map(|arg| (*arg).to_owned()).collect(),
            started_at: None,
            runtime: Duration::from_secs(90),
            rss_bytes: 0,
            virtual_bytes: 0,
            cpu_percent: 0.0,
            accumulated_cpu_ms: 0,
            disk_read_delta: 0,
            disk_write_delta: 0,
            network: NetworkSnapshot::default(),
            project: None,
            session: None,
            safety_class: class,
        }
    }

    #[test]
    fn close_follows_role() {
        let renderer = process(
            &["Google Chrome Helper", "--type=renderer"],
            ProcessSafetyClass::UserApp,
        );
        assert_eq!(close_of(&renderer), Close::Page);
        let gpu = process(
            &["Google Chrome Helper", "--type=gpu-process"],
            ProcessSafetyClass::UserApp,
        );
        assert_eq!(close_of(&gpu), Close::Gpu);
        let browser = process(&["Google Chrome"], ProcessSafetyClass::UserApp);
        assert_eq!(close_of(&browser), Close::Quit);
        let system = process(
            &["Google Chrome Helper", "--type=renderer"],
            ProcessSafetyClass::SystemService,
        );
        assert_eq!(close_of(&system), Close::Stay);
        let mut unknown = renderer;
        unknown.key = ProcessKey::new(4, None);
        assert_eq!(close_of(&unknown), Close::Stay);
    }
}
