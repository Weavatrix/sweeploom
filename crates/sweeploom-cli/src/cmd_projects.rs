//! `sweeploom projects` — heat, git safety, cargo/node offers.

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use sweeploom_core::ProcessSnapshot;
use sweeploom_dev::{cargo_offers, classify_project, inspect, node_offers, python_offers};
use sweeploom_process::ProcessSampler;
use sweeploom_storage::{InventoryLimits, scan_inventory};

use crate::bytes::format_bytes;

pub fn run(root: &Path) {
    let processes = sample_processes();
    run_with(root, &processes, &mut std::io::stdout());
}

fn sample_processes() -> Vec<ProcessSnapshot> {
    let mut sampler = ProcessSampler::new();
    sampler.refresh(Duration::from_millis(80)).processes
}

fn run_with(root: &Path, processes: &[ProcessSnapshot], out: &mut impl Write) {
    let report = match scan_inventory(root, InventoryLimits::default()) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("scan failed: {error}");
            std::process::exit(1);
        }
    };
    let now = std::time::SystemTime::now();
    for project in &report.projects {
        let (source, artifact) = report.project_heat(project, now);
        let _ = writeln!(
            out,
            "{}\tkind={:?}\tsource={:?}\tartifact={:?}\tgit={}",
            project.display(),
            classify_project(project),
            source,
            artifact,
            inspect(project).label()
        );
        for offer in cargo_offers(project, processes) {
            let _ = writeln!(
                out,
                "  cargo {:?}\t{}\trebuild={:?}{}",
                offer.mode,
                format_bytes(offer.logical_bytes),
                offer.rebuild,
                if offer.blocked { "\tBLOCKED" } else { "" }
            );
        }
        for offer in node_offers(project, processes) {
            let _ = writeln!(
                out,
                "  {}\t{}\trebuild={:?}{}",
                offer.label,
                format_bytes(offer.logical_bytes),
                offer.rebuild,
                if offer.blocked { "\tBLOCKED" } else { "" }
            );
        }
        for offer in python_offers(project, processes) {
            let _ = writeln!(
                out,
                "  python {}\t{}\trebuild={:?}{}",
                offer.label,
                format_bytes(offer.logical_bytes),
                offer.rebuild,
                if offer.blocked { "\tBLOCKED" } else { "" }
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sweeploom_core::{NetworkSnapshot, ProcessKey, ProcessSafetyClass};

    fn fake_process(cwd: &Path, name: &str) -> ProcessSnapshot {
        ProcessSnapshot {
            key: ProcessKey::new(4_242, None),
            pid: 4_242,
            parent: None,
            name: name.to_owned(),
            exe: None,
            cwd: Some(cwd.to_path_buf()),
            command: Vec::new(),
            started_at: None,
            runtime: Duration::ZERO,
            rss_bytes: 0,
            virtual_bytes: 0,
            cpu_percent: 0.0,
            accumulated_cpu_ms: 0,
            disk_read_delta: 0,
            disk_write_delta: 0,
            network: NetworkSnapshot::default(),
            project: None,
            session: None,
            safety_class: ProcessSafetyClass::Unknown,
        }
    }

    /// `sweeploom projects` used to hard-code `&[]` for its cargo/node/python
    /// offer calls, so a live `npm install` in the very project being listed
    /// could never be reported as BLOCKED. Without live processes, this
    /// project must not be misreported as BLOCKED either.
    #[test]
    fn active_npm_process_is_reported_as_blocked() {
        let root = std::env::temp_dir().join(format!("sweeploom-cmd-projects-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("node_modules")).unwrap();
        std::fs::write(root.join("package.json"), "{}").unwrap();
        std::fs::write(root.join("node_modules").join("marker.js"), "x").unwrap();
        // `scan_inventory` canonicalizes and strips the `\\?\` verbatim prefix
        // Windows adds; match that exactly or `cwd.starts_with(project)` never
        // matches and the test can't tell a live process from an idle one.
        let canonical = std::fs::canonicalize(&root).unwrap();
        let text = canonical.to_string_lossy();
        let root = std::path::PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text.as_ref()));

        let npm = fake_process(&root, "npm");

        let mut idle = Vec::new();
        run_with(&root, &[], &mut idle);
        let idle = String::from_utf8(idle).unwrap();

        let mut busy = Vec::new();
        run_with(&root, std::slice::from_ref(&npm), &mut busy);
        let busy = String::from_utf8(busy).unwrap();

        std::fs::remove_dir_all(&root).ok();

        assert!(
            !idle.contains("BLOCKED"),
            "sanity check: an idle project should not show BLOCKED: {idle}"
        );
        assert!(
            busy.contains("BLOCKED"),
            "a live npm process inside the project must be reported as BLOCKED: {busy}"
        );
    }
}
