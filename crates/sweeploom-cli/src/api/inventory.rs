use std::path::Path;
use std::time::SystemTime;

use serde::Serialize;
use sweeploom_dev::{classify_project, inspect};
use sweeploom_storage::{InventoryLimits, scan_inventory};

/// Disk inventory child.
#[derive(Clone, Debug, Serialize)]
pub struct DiskChild {
    /// Path.
    pub path: String,
    /// Logical bytes.
    pub logical_bytes: u64,
    /// Category.
    pub category: String,
}

/// Disk inventory summary.
#[derive(Clone, Debug, Serialize)]
pub struct DiskInventory {
    /// Scan root.
    pub root: String,
    /// Entries visited.
    pub entries: u64,
    /// Project count.
    pub projects: usize,
    /// Walk hit a cap.
    pub capped: bool,
    /// Root logical bytes.
    pub logical_bytes: u64,
    /// First children.
    pub children: Vec<DiskChild>,
}

/// Project heat + git safety.
#[derive(Clone, Debug, Serialize)]
pub struct ProjectView {
    /// Project path.
    pub path: String,
    /// Detected kind.
    pub kind: String,
    /// Source heat.
    pub source: String,
    /// Artifact heat.
    pub artifact: String,
    /// Git safety label.
    pub git: String,
}

/// Scan a disk tree. Metadata only.
pub fn disk_inventory(root: &Path) -> Result<DiskInventory, String> {
    let report =
        scan_inventory(root, InventoryLimits::default()).map_err(|error| error.to_string())?;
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
    let report =
        scan_inventory(root, InventoryLimits::default()).map_err(|error| error.to_string())?;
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
