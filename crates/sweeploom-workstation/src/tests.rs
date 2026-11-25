use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sweeploom_platform::UserLocations;

use crate::space_measure::{catalog_groups, system_group};
use crate::{SpaceItemKind, SpaceOptions, SpaceSection, host_load, space_summary};

struct Home(PathBuf);

impl Home {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sweeploom-workstation-{tag}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, relative: &str, bytes: usize) -> PathBuf {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![7_u8; bytes]).unwrap();
        path
    }

    fn locations(&self) -> UserLocations {
        UserLocations {
            downloads: None,
            temp: self.0.join("tmp"),
            cache: None,
            app_config: self.0.join("cfg"),
            app_data: self.0.join("data"),
            home: self.0.clone(),
        }
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn listed() -> SpaceOptions {
    SpaceOptions {
        min_item_bytes: 0,
        ..SpaceOptions::default()
    }
}

#[test]
fn host_load_reports_memory_cores_and_bounds_sessions() {
    let load = host_load(Duration::from_millis(50), &[], 3);
    assert!(load.memory.total_bytes > 0);
    assert!(load.logical_cores >= 1);
    assert!(load.sessions.len() <= 3);
    assert!(load.volumes.iter().all(|volume| volume.total_bytes > 0));
}

#[test]
fn catalog_rules_sharing_a_label_become_one_regenerable_item() {
    let home = Home::new("catalog");
    home.file("Library/Caches/org.swift.swiftpm/a", 20_000);
    home.file(".cache/org.swift.swiftpm/b", 20_000);
    home.file(".npm/_cacache/c", 8_000);
    let groups = catalog_groups(&home.0, &listed());
    let caches = groups.iter().find(|group| group.id == "caches").unwrap();
    let swiftpm: Vec<_> = caches
        .items
        .iter()
        .filter(|item| item.title == "SwiftPM cache")
        .collect();
    assert_eq!(swiftpm.len(), 1);
    assert!(swiftpm[0].bytes >= 40_000);
    assert_eq!(swiftpm[0].kind, SpaceItemKind::Regenerable);
    assert_eq!(caches.regenerable_bytes, caches.bytes);
}

#[cfg(unix)]
#[test]
fn locations_reached_through_a_symlink_are_not_measured() {
    let home = Home::new("symlink");
    let outside = Home::new("outside");
    outside.file("big", 50_000);
    std::os::unix::fs::symlink(&outside.0, home.0.join(".Trash")).unwrap();
    home.file("Downloads/setup.dmg", 9_000);
    let group = system_group(&home.0, &listed()).unwrap();
    assert!(group.items.iter().all(|item| item.title != "Trash"));
    assert!(group.items.iter().any(|item| item.title == "Downloads"));
    assert!(
        group
            .items
            .iter()
            .all(|item| item.kind == SpaceItemKind::Inspect)
    );
}

#[test]
fn agent_history_is_never_regenerable() {
    let home = Home::new("agents");
    home.file(".codex/sessions/2026/rollout.jsonl", 30_000);
    let tmp = home.file(".codex/tmp/scratch", 12_000);
    let summary = space_summary(&home.locations(), &listed());
    let codex = summary
        .groups
        .iter()
        .find(|group| group.id == "agent:codex")
        .unwrap();
    assert_eq!(codex.section, SpaceSection::Agents);
    assert_eq!(codex.title, "Codex");
    let kind = |title: &str| {
        codex
            .items
            .iter()
            .find(|item| item.title == title)
            .unwrap()
            .kind
    };
    assert_eq!(kind("sessions"), SpaceItemKind::History);
    assert_eq!(kind("tmp"), SpaceItemKind::Regenerable);
    assert!(codex.regenerable_bytes >= 12_000 && codex.regenerable_bytes < codex.bytes);
    assert!(tmp.exists(), "measuring never deletes");
    assert!(summary.complete);
}

#[test]
fn an_expired_deadline_measures_nothing_and_says_so() {
    let home = Home::new("deadline");
    home.file(".npm/_cacache/c", 8_000);
    let options = SpaceOptions {
        deadline: Some(Instant::now()),
        ..listed()
    };
    let summary = space_summary(&home.locations(), &options);
    assert!(!summary.complete);
    assert!(summary.groups.is_empty());
}

#[test]
fn named_projects_report_their_build_output() {
    let home = Home::new("projects");
    let project = home.0.join("demo");
    home.file("demo/Cargo.toml", 64);
    home.file("demo/target/debug/demo", 40_000);
    let options = SpaceOptions {
        project_roots: vec![project.clone()],
        ..listed()
    };
    let summary = space_summary(&home.locations(), &options);
    let projects = summary
        .groups
        .iter()
        .find(|group| group.section == SpaceSection::Projects)
        .unwrap();
    assert!(
        projects
            .items
            .iter()
            .any(|item| item.path.starts_with(&project)
                && item.title == "demo/target"
                && item.bytes >= 40_000),
        "{projects:?}"
    );
    assert!(Path::new(&project).join("target").exists());
}

#[test]
fn small_items_are_summed_but_not_listed() {
    let home = Home::new("small");
    home.file(".npm/_logs/a.log", 4_000);
    home.file(".npm/_cacache/c", 2_000_000);
    let groups = catalog_groups(&home.0, &SpaceOptions::default());
    let caches = groups.iter().find(|group| group.id == "caches").unwrap();
    assert!(caches.items.iter().all(|item| item.bytes >= 1024 * 1024));
    assert!(caches.bytes > caches.items.iter().map(|item| item.bytes).sum::<u64>());
}

#[test]
fn sessions_are_named_after_their_app_bundle_or_the_simulator() {
    use std::path::Path;
    assert_eq!(
        crate::load::process_name(Path::new("/Applications/Xcode.app/Contents/MacOS/Xcode")),
        Some("Xcode".to_owned())
    );
    assert_eq!(
        crate::load::process_name(Path::new(
            "/Applications/Cursor.app/Contents/Frameworks/Cursor Helper (Renderer).app/Contents/MacOS/x"
        )),
        Some("Cursor".to_owned())
    );
    assert_eq!(
        crate::load::process_name(Path::new(
            "/Library/Developer/CoreSimulator/Volumes/iOS_23A/RuntimeRoot/System/Library/CoreServices/SpringBoard.app/SpringBoard"
        )),
        Some("iOS Simulator".to_owned())
    );
    assert_eq!(
        crate::load::process_name(Path::new("/opt/homebrew/bin/node")),
        Some("node".to_owned())
    );
}

#[test]
fn groups_smaller_than_the_listing_floor_are_dropped() {
    let home = Home::new("floor");
    home.file(".npm/_logs/a.log", 4_000);
    let summary = space_summary(&home.locations(), &SpaceOptions::default());
    assert!(
        summary
            .groups
            .iter()
            .all(|group| group.bytes >= 1024 * 1024)
    );
}
