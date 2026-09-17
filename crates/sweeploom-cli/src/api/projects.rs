//! Project heat and git-safety listing.

use std::path::Path;
use std::time::SystemTime;

use serde::Serialize;
use sweeploom_dev::{classify_project, inspect};
use sweeploom_storage::{scan_inventory, InventoryLimits};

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
