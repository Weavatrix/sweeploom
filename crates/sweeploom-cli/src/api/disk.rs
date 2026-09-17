//! Disk inventory scanning.

use std::path::Path;

use serde::Serialize;
use sweeploom_storage::{scan_inventory, InventoryLimits};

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
