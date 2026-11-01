//! Which macOS `.app` should stand for a process.
//!
//! The nearest bundle is often the wrong one: an iOS app inside CoreSimulator,
//! or a Helper / Renderer nested in the real application. Those files have no
//! usable Mac icon, so NSWorkspace draws a generic or prohibited mark.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use sweeploom_core::ProcessSnapshot;

fn is_app(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "app")
}

/// The Mac application that owns `path`.
///
/// iOS bundles inside the simulator are not Mac apps. For those processes the
/// Simulator application itself is the icon, when the system can see it.
#[must_use]
pub fn source(path: &Path) -> Option<PathBuf> {
    mac_app(path).or_else(|| guest(path).then(simulator_app).flatten())
}

/// First usable Mac application among `paths`.
#[must_use]
pub fn prefer(paths: &[&Path]) -> Option<PathBuf> {
    paths.iter().copied().find_map(mac_app).or_else(|| {
        paths
            .iter()
            .copied()
            .any(guest)
            .then(simulator_app)
            .flatten()
    })
}

fn mac_app(path: &Path) -> Option<PathBuf> {
    if guest(path) {
        return None;
    }
    path.ancestors()
        .filter(|item| is_app(item))
        .find(|app| !helper(app) && !buried(app))
        .map(Path::to_path_buf)
}

/// Icon for this process, or for the app that launched it.
///
/// A terminal is not that app: a shell tool would otherwise wear Terminal's icon.
/// Parent keys only store a pid, so the match is by pid.
#[must_use]
pub fn for_process(process: &ProcessSnapshot, all: &[ProcessSnapshot]) -> Option<PathBuf> {
    let mut parents = [None; 8];
    let mut count = 0;
    let mut pid = process.parent.map(|key| key.pid);
    while count < parents.len() {
        let Some(id) = pid else { break };
        if id == 0 || id == process.pid {
            break;
        }
        let Some(parent) = all.iter().find(|item| item.pid == id) else {
            break;
        };
        parents[count] = parent.exe.as_deref();
        count += 1;
        pid = parent.parent.map(|key| key.pid);
    }
    owning_app(process.exe.as_deref(), &parents[..count])
}

fn owning_app(exe: Option<&Path>, parents: &[Option<&Path>]) -> Option<PathBuf> {
    if let Some(app) = exe.and_then(source) {
        return Some(app);
    }
    for parent in parents.iter().copied().flatten() {
        if let Some(app) = source(parent) {
            return (!terminal(&app)).then_some(app);
        }
    }
    None
}

fn guest(path: &Path) -> bool {
    path.components().any(|component| {
        let text = component.as_os_str().to_string_lossy();
        text.contains("CoreSimulator")
            || text.contains(".simruntime")
            || text.contains("SimulatorRuntime")
            || text == "RuntimeRoot"
    })
}

fn helper(app: &Path) -> bool {
    let Some(name) = app.file_stem().and_then(|stem| stem.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower.contains("helper") || lower.contains("renderer") || lower.contains("plugin")
}

/// A `.app` inside another bundle's private folders has the blank placeholder icon.
/// The application the user installed is the enclosing bundle.
fn buried(app: &Path) -> bool {
    let mut inside = false;
    for dir in app.ancestors().skip(1) {
        if is_app(dir) {
            return inside;
        }
        let name = dir.file_name().and_then(|item| item.to_str()).unwrap_or("");
        if private_dir(name) {
            inside = true;
        }
    }
    inside
}

fn private_dir(name: &str) -> bool {
    matches!(
        name,
        "Frameworks"
            | "Helpers"
            | "Resources"
            | "PlugIns"
            | "Plugins"
            | "XPCServices"
            | "LoginItems"
    ) || name.ends_with(".framework")
}

fn terminal(app: &Path) -> bool {
    let stem = app
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        stem.as_str(),
        "terminal" | "iterm2" | "warp" | "kitty" | "ghostty" | "alacritty" | "wezterm"
    ) || stem.contains("iterm")
}

fn simulator_app() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| sweeploom_macos::app_bundle_path("com.apple.iphonesimulator"))
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_wins_over_a_nested_helper_or_a_bare_binary() {
        let app = Path::new("/Applications/ChatGPT.app");
        let helper = app.join("Contents/Frameworks/Codex (Renderer).app/Contents/MacOS/Codex");
        let node = app.join("Contents/Resources/cua_node/bin/node");
        let chrome = Path::new(
            "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Helper.app/Contents/MacOS/Helper",
        );
        let simulator = Path::new(
            "/Applications/Xcode.app/Contents/Developer/Applications/Simulator.app/Contents/MacOS/Simulator",
        );
        let guest = Path::new(
            "/Library/Developer/CoreSimulator/Volumes/iOS/RuntimeRoot/Applications/SpringBoard.app/SpringBoard",
        );
        assert_eq!(source(&helper).as_deref(), Some(app));
        assert_eq!(source(&node).as_deref(), Some(app));
        assert_eq!(
            source(chrome).as_deref(),
            Some(Path::new("/Applications/Google Chrome.app"))
        );
        assert_eq!(
            source(simulator).as_deref(),
            Some(Path::new(
                "/Applications/Xcode.app/Contents/Developer/Applications/Simulator.app"
            ))
        );
        assert_eq!(source(Path::new("/bin/zsh")), None);
        let guest_icon = source(guest);
        assert!(guest_icon.as_deref().is_none_or(|path| {
            path.ends_with("Simulator.app") && !path.ends_with("SpringBoard.app")
        }));
        assert_eq!(prefer(&[Path::new("/bin/zsh"), app]).as_deref(), Some(app));
        assert_eq!(prefer(&[Path::new("/bin/zsh")]), None);
        assert_eq!(prefer(&[]), None);
        let service = app.join(
            "Contents/Frameworks/Codex Framework.framework/Versions/A/Helpers/Codex (Service).app/Contents/MacOS/Codex",
        );
        let cli = app.join("Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex");
        assert_eq!(source(&service).as_deref(), Some(app));
        assert_eq!(source(&cli).as_deref(), Some(app));
        assert_eq!(
            source(Path::new(
                "/System/Library/PrivateFrameworks/IDS.framework/identityservicesd.app/Contents/MacOS/identityservicesd"
            )),
            None
        );
        let agent = Path::new(
            "/Library/Application Support/Logitech.localized/LogiOptionsPlus/logioptionsplus_agent.app/Contents/MacOS/logioptionsplus_agent",
        );
        assert_eq!(
            source(agent).as_deref(),
            Some(Path::new(
                "/Library/Application Support/Logitech.localized/LogiOptionsPlus/logioptionsplus_agent.app"
            ))
        );
        let node = Path::new("/Users/x/.nvm/versions/node/bin/node");
        let claude = Path::new("/Applications/Claude.app/Contents/MacOS/Claude");
        let shell = Path::new("/bin/zsh");
        let term = Path::new("/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal");
        assert_eq!(
            owning_app(Some(node), &[Some(claude)]).as_deref(),
            Some(Path::new("/Applications/Claude.app"))
        );
        assert_eq!(owning_app(Some(node), &[Some(shell), Some(term)]), None);
        assert_eq!(
            owning_app(Some(term), &[]).as_deref(),
            Some(Path::new("/System/Applications/Utilities/Terminal.app"))
        );
    }
}
