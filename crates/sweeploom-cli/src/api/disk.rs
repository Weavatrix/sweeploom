use std::path::Path;
use std::time::SystemTime;

use sweeploom_dev::{classify_project, collect_review_from, ReviewRow, inspect};
use sweeploom_general::collect_offers;
use sweeploom_platform::UserLocations;
use sweeploom_storage::{scan_inventory, InventoryLimits};

use super::models::{DiskInventory, DiskChild, ProjectView};
use super::process::sample_processes;

/// Scan a disk tree. Metadata only.
pub fn disk_inventory(root: &Path) -> Result<DiskInventory, String> {
    let report = scan_inventory(root, InventoryLimits::default()).map_err(|error| error.to_string())?;
    Ok(DiskInventory {
        root: report.root.display().to_string(),
        entries: report.entries,
        projects: report.projects.len(),
        capped: report.capped,
        logical_bytes: report.tree.logical_bytes,
        children: report
            .tree
            .children
            .iter()
            .take(32)
            .map(|child| DiskChild {
                path: child.path.display().to_string(),
                logical_bytes: child.logical_bytes,
                category: format!("{:?}", child.category),
            })
            .collect(),
    })
}

/// Project heat and git safety under `root`.
pub fn list_projects(root: &Path) -> Result<Vec<ProjectView>, String> {
    let report = scan_inventory(root, InventoryLimits::default()).map_err(|error| error.to_string())?;
    let now = SystemTime::now();
    Ok(report
        .projects
        .iter()
        .map(|project| {
            let (source, artifact) = report.project_heat(project, now);
            ProjectView {
                path: project.display().to_string(),
                kind: classify_project(project)
                    .into_iter()
                    .map(|item| item.label())
                    .collect::<Vec<_>>()
                    .join(","),
                source: source.label().to_owned(),
                artifact: artifact.label().to_owned(),
                git: inspect(project).label().to_owned(),
            }
        })
        .collect())
}

pub(super) fn review_rows(root: &Path) -> Vec<ReviewRow> {
    let processes = sample_processes();
    let mut rows = collect_review_from(root, &processes, 128);
    let locations = UserLocations::current();
    if root == locations.home || root == locations.temp {
        for offer in collect_offers(&locations) {
            rows.push(ReviewRow {
                candidate: offer.candidate,
                selected: offer.selected,
                title: offer.title,
            });
        }
    }
    rows
}
