//! Where one Explorer path sits relative to Git.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use weavatrix_git::Repository;

use crate::ignore_rules::IgnoreRules;

/// Git relationship shown in Explorer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitMark {
    /// Not inside a repository.
    Outside,
    /// Matched by `.gitignore`.
    Ignored,
    /// Inside a repository, neither tracked nor ignored.
    Untracked,
    /// Tracked file, or a directory that contains tracked files.
    Tracked,
    /// The repository root, or Git metadata that could not be classified.
    Repository,
}

impl GitMark {
    /// Short Explorer label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Outside => "Not in Git",
            Self::Ignored => "Ignored",
            Self::Untracked => "Untracked",
            Self::Tracked => "In Git",
            Self::Repository => "Git repo",
        }
    }

    /// Why this mark matters before a delete.
    #[must_use]
    pub const fn tip(self) -> &'static str {
        match self {
            Self::Outside => "Not inside a Git repository. Think twice before deleting it.",
            Self::Ignored => "Matched by .gitignore. Git is not keeping it, so it can be deleted.",
            Self::Untracked => {
                "Inside a repository, but not ignored and not tracked. Think twice before deleting it."
            }
            Self::Tracked => "Tracked by Git. Deleting it would remove committed work.",
            Self::Repository => "This folder is a Git repository. Think twice before deleting it.",
        }
    }

    /// True when deletion deserves a second look.
    #[must_use]
    pub const fn cautious(self) -> bool {
        matches!(self, Self::Outside | Self::Untracked | Self::Repository)
    }
}

/// Classify `path` for the Explorer. Results are cached for the process.
#[must_use]
pub fn git_mark(path: &Path, is_dir: bool) -> GitMark {
    let Some(root) = repo_root(path) else {
        return GitMark::Outside;
    };
    if path == root {
        return GitMark::Repository;
    }
    let Some(relative) = relative(&root, path) else {
        return GitMark::Repository;
    };
    if relative == ".git" || relative.starts_with(".git/") {
        return GitMark::Repository;
    }
    let Some(repo) = repo(&root) else {
        return GitMark::Repository;
    };
    if repo.tracked.contains(&relative) {
        return GitMark::Tracked;
    }
    if ignores(&repo, &root, &relative, is_dir) {
        GitMark::Ignored
    } else {
        GitMark::Untracked
    }
}

struct Repo {
    tracked: HashSet<String>,
    files: Mutex<HashMap<PathBuf, String>>,
}

fn repo_root(path: &Path) -> Option<PathBuf> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Option<PathBuf>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Mutex::default);
    if let Some(known) = cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(path)
    {
        return known.clone();
    }
    let found = path
        .ancestors()
        .take(24)
        .find(|dir| {
            std::fs::symlink_metadata(dir.join(".git"))
                .is_ok_and(|meta| meta.is_dir() || meta.is_file())
        })
        .map(Path::to_path_buf);
    cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(path.to_path_buf(), found.clone());
    found
}

fn repo(root: &Path) -> Option<std::sync::Arc<Repo>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Option<std::sync::Arc<Repo>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Mutex::default);
    if let Some(known) = cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(root)
    {
        return known.clone();
    }
    let loaded = load_repo(root).map(std::sync::Arc::new);
    cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(root.to_path_buf(), loaded.clone());
    loaded
}

fn load_repo(root: &Path) -> Option<Repo> {
    let repository = Repository::open(root).ok()?;
    let mut tracked = HashSet::new();
    for entry in repository.index().ok()?.entries() {
        let Ok(text) = std::str::from_utf8(&entry.path) else {
            continue;
        };
        let text = text.replace('\\', "/");
        let mut cursor = text.as_str();
        while let Some((parent, _)) = cursor.rsplit_once('/') {
            if !tracked.insert(parent.to_owned()) {
                break;
            }
            cursor = parent;
        }
        tracked.insert(text);
    }
    Some(Repo {
        tracked,
        files: Mutex::new(HashMap::new()),
    })
}

fn ignores(repo: &Repo, root: &Path, relative: &str, is_dir: bool) -> bool {
    let mut rules = IgnoreRules::default();
    if let Some(text) = read_cached(repo, &root.join(".git").join("info").join("exclude")) {
        rules.push("", &text);
    }
    let parent = relative.rsplit_once('/').map_or("", |(dir, _)| dir);
    push_tree(&mut rules, repo, root, parent);
    rules.ignores(relative, is_dir)
}

fn push_tree(rules: &mut IgnoreRules, repo: &Repo, root: &Path, parent: &str) {
    if let Some(text) = read_cached(repo, &root.join(".gitignore")) {
        rules.push("", &text);
    }
    if parent.is_empty() {
        return;
    }
    let mut prefix = String::new();
    for part in parent.split('/') {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(part);
        let file = root.join(&prefix).join(".gitignore");
        if let Some(text) = read_cached(repo, &file) {
            rules.push(&prefix, &text);
        }
    }
}

fn read_cached(repo: &Repo, path: &Path) -> Option<String> {
    let mut files = repo.files.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(text) = files.get(path) {
        return (!text.is_empty()).then(|| text.clone());
    }
    let text = std::fs::read_to_string(path).unwrap_or_default();
    files.insert(path.to_path_buf(), text.clone());
    (!text.is_empty()).then_some(text)
}

fn relative(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root)
        .ok()
        .map(|rel| rel.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(root: &Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .status()
            .expect("git");
        assert!(status.success());
    }

    #[test]
    fn ignored_paths_can_go_and_untracked_ones_stay_cautious() {
        let root = std::env::temp_dir().join(format!("sweeploom-git-mark-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("target").join("debug")).unwrap();
        std::fs::write(root.join("src").join("lib.rs"), "fn main() {}\n").unwrap();
        std::fs::write(root.join(".gitignore"), "target/\n").unwrap();
        std::fs::write(root.join("notes.txt"), "local\n").unwrap();
        git(&root, &["init", "-q"]);
        git(&root, &["config", "user.email", "test@sweeploom.local"]);
        git(&root, &["config", "user.name", "SweepLoom Test"]);
        git(&root, &["add", "src/lib.rs", ".gitignore"]);
        git(&root, &["commit", "-q", "-m", "init"]);
        assert_eq!(git_mark(&root, true), GitMark::Repository);
        assert_eq!(git_mark(&root.join("src"), true), GitMark::Tracked);
        assert_eq!(
            git_mark(&root.join("src").join("lib.rs"), false),
            GitMark::Tracked
        );
        assert_eq!(git_mark(&root.join("target"), true), GitMark::Ignored);
        assert_eq!(
            git_mark(&root.join("target").join("debug"), true),
            GitMark::Ignored
        );
        assert_eq!(git_mark(&root.join("notes.txt"), false), GitMark::Untracked);
        assert_eq!(
            git_mark(&std::env::temp_dir().join("sweeploom-not-a-repo"), true),
            GitMark::Outside
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
