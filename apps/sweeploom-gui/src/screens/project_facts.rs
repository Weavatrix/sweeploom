//! Artifact size and Cargo unit labels for the Projects table.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::format::format_bytes;

#[derive(Clone)]
pub(crate) struct Bit {
    pub path: PathBuf,
    pub bytes: u64,
    pub title: String,
}

pub(super) struct Acc {
    pub path: PathBuf,
    pub bits: Vec<Bit>,
}

impl Acc {
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            bits: Vec::new(),
        }
    }
}

/// Outermost discovered project that contains `path`.
///
/// A directory that only holds repositories (`~/dev`, `GolandProjects`, the
/// home folder) is not a group and is not offered as something to delete.
pub(super) fn cluster_parent(path: &Path, projects: &HashSet<PathBuf>) -> PathBuf {
    projects
        .iter()
        .filter(|project| path.starts_with(project))
        .min_by_key(|project| project.components().count())
        .cloned()
        .unwrap_or_else(|| path.to_path_buf())
}

pub(super) fn cluster_title(parent: &Path) -> String {
    parent
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("root")
        .to_owned()
}

/// `cargo` is the cached Cargo unit label from [`crate::project_sizes::ProjectFacts`].
pub(super) fn artifact_label(cargo: Option<String>, bits: &[Bit]) -> String {
    let offers = offer_summary(bits);
    match (cargo, bits.is_empty()) {
        (Some(units), true) => units,
        (Some(units), false) => format!("{units} · {offers}"),
        (None, _) => offers,
    }
}

fn offer_summary(bits: &[Bit]) -> String {
    match bits {
        [] => "No generated output yet".to_owned(),
        [bit] => format!("{} · {}", bit.title, format_bytes(bit.bytes)),
        rest => {
            let names = rest
                .iter()
                .take(3)
                .map(|bit| bit.title.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let extra = rest.len().saturating_sub(3);
            if extra == 0 {
                names
            } else {
                format!("{names}, +{extra}")
            }
        }
    }
}

/// Top-level generated folders. A parent `target` already covers `target/debug`.
pub(super) fn top_bits(bits: &[Bit]) -> Vec<Bit> {
    let mut items: Vec<&Bit> = bits.iter().collect();
    items.sort_by_key(|bit| bit.path.as_os_str().len());
    let mut kept: Vec<&Bit> = Vec::new();
    for bit in items {
        if kept
            .iter()
            .any(|parent| bit.path.starts_with(&parent.path) && bit.path != parent.path)
        {
            continue;
        }
        kept.push(bit);
    }
    kept.sort_by(|left, right| {
        right
            .bytes
            .cmp(&left.bytes)
            .then(left.path.cmp(&right.path))
    });
    kept.into_iter().cloned().collect()
}

/// Parent `target` already includes `target/debug`; do not sum both.
pub(super) fn reclaimable_bytes(bits: &[Bit]) -> u64 {
    let mut items: Vec<(&Path, u64)> = bits
        .iter()
        .map(|bit| (bit.path.as_path(), bit.bytes))
        .collect();
    items.sort_by_key(|(path, _)| path.as_os_str().len());
    let mut kept: Vec<(&Path, u64)> = Vec::new();
    for (path, bytes) in items {
        if kept.iter().any(|(parent, _)| path.starts_with(parent)) {
            continue;
        }
        kept.push((path, bytes));
    }
    kept.iter().map(|(_, bytes)| *bytes).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_target_offers_count_once() {
        let bits = [
            Bit {
                path: PathBuf::from("proj/target"),
                bytes: 10_000,
                title: "full".into(),
            },
            Bit {
                path: PathBuf::from("proj/target/debug"),
                bytes: 8_000,
                title: "debug".into(),
            },
        ];
        assert_eq!(reclaimable_bytes(&bits), 10_000);
        let top = top_bits(&bits);
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].path, PathBuf::from("proj/target"));
    }

    #[test]
    fn nested_project_clusters_under_its_repo_not_the_container() {
        let github = PathBuf::from("Documents/GitHub");
        let frontend = github.join("frontend");
        let e2e = frontend.join("test-e2e");
        let projects = HashSet::from([frontend.clone(), e2e.clone()]);
        assert_eq!(cluster_parent(&frontend, &projects), frontend);
        assert_eq!(cluster_parent(&e2e, &projects), frontend);
        assert_ne!(cluster_parent(&e2e, &projects), github);
        assert_eq!(cluster_title(&frontend), "frontend");
    }

    #[test]
    fn nested_apps_and_workers_share_the_outer_project_group() {
        let repo = PathBuf::from("dev/profi");
        let app = repo.join("apps/web");
        let worker = repo.join("workers/triage");
        let projects = HashSet::from([repo.clone(), app.clone(), worker.clone()]);
        assert_eq!(cluster_parent(&repo, &projects), repo);
        assert_eq!(cluster_parent(&app, &projects), repo);
        assert_eq!(cluster_parent(&worker, &projects), repo);
    }

    #[test]
    fn sibling_repos_do_not_cluster_under_the_parent_folder() {
        let dev = PathBuf::from("/Users/me/dev");
        let home = PathBuf::from("/Users/me");
        let nodvox = dev.join("nodvox");
        let applydjin = dev.join("applydjin");
        let projects = HashSet::from([nodvox.clone(), applydjin.clone()]);
        assert_eq!(cluster_parent(&nodvox, &projects), nodvox);
        assert_eq!(cluster_parent(&applydjin, &projects), applydjin);
        assert_ne!(cluster_parent(&nodvox, &projects), dev);
        assert_ne!(cluster_parent(&nodvox, &projects), home);
    }
}
