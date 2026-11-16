//! Installed language packages in well-known directories. Not a disk walk.

use std::path::{Path, PathBuf};

use crate::lang_parse::{cargo_text, composer_doc, gem_dir, npm_doc, pip_metadata};
use crate::model::{Package, push};

const PIP_CAP: usize = 400;
const NPM_CAP: usize = 200;
const GEM_CAP: usize = 200;

pub(crate) fn collect(home: &Path, out: &mut Vec<Package>) {
    cargo(home, out);
    composer(home, out);
    gems(home, out);
    npm(home, out);
    pip(home, out);
}

fn cargo(home: &Path, out: &mut Vec<Package>) {
    for name in [".crates.toml", ".crates2.json"] {
        let Some(text) = read_text(&home.join(".cargo").join(name)) else {
            continue;
        };
        for (pkg, version) in cargo_text(&text) {
            push(out, &pkg, &version, "crates.io", "cargo");
        }
    }
}

fn composer(home: &Path, out: &mut Vec<Package>) {
    for rel in [
        ".composer/vendor/composer/installed.json",
        ".config/composer/vendor/composer/installed.json",
    ] {
        let Some(text) = read_text(&home.join(rel)) else {
            continue;
        };
        for (pkg, version) in composer_doc(&text) {
            push(out, &pkg, &version, "Packagist", "composer");
        }
    }
}

fn gems(home: &Path, out: &mut Vec<Package>) {
    let mut added = 0_usize;
    let mut roots = vec![home.join(".gem/ruby")];
    roots.push(PathBuf::from("/opt/homebrew/lib/ruby/gems"));
    roots.push(PathBuf::from("/usr/lib/ruby/gems"));
    for root in roots {
        for ruby in children(&root) {
            if added >= GEM_CAP {
                return;
            }
            for gem in children(&ruby.join("gems")) {
                if added >= GEM_CAP {
                    return;
                }
                let Some(file_name) = gem.file_name().and_then(|item| item.to_str()) else {
                    continue;
                };
                let Some((name, version)) = gem_dir(file_name) else {
                    continue;
                };
                push(out, &name, &version, "RubyGems", "gem");
                added += 1;
            }
        }
    }
}

fn npm(home: &Path, out: &mut Vec<Package>) {
    let mut roots = vec![
        home.join(".npm-global/lib/node_modules"),
        home.join(".local/lib/node_modules"),
        PathBuf::from("/usr/local/lib/node_modules"),
        PathBuf::from("/usr/lib/node_modules"),
        PathBuf::from("/opt/homebrew/lib/node_modules"),
    ];
    for version in children(&home.join(".nvm/versions/node"))
        .into_iter()
        .take(8)
    {
        roots.push(version.join("lib/node_modules"));
    }
    let mut added = 0_usize;
    for root in roots {
        if added >= NPM_CAP {
            return;
        }
        added += npm_root(&root, out, NPM_CAP - added);
    }
}

fn npm_root(root: &Path, out: &mut Vec<Package>, room: usize) -> usize {
    let mut added = 0_usize;
    for entry in children(root) {
        if added >= room {
            break;
        }
        let name = entry
            .file_name()
            .and_then(|item| item.to_str())
            .unwrap_or("");
        if name.starts_with('@') {
            for scoped in children(&entry) {
                if added >= room {
                    break;
                }
                added += npm_one(&scoped.join("package.json"), out);
            }
            continue;
        }
        added += npm_one(&entry.join("package.json"), out);
    }
    added
}

fn npm_one(path: &Path, out: &mut Vec<Package>) -> usize {
    let Some(text) = read_text(path) else {
        return 0;
    };
    let Some((name, version)) = npm_doc(&text) else {
        return 0;
    };
    let before = out.len();
    push(out, &name, &version, "npm", "npm");
    usize::from(out.len() > before)
}

fn pip(home: &Path, out: &mut Vec<Package>) {
    let mut dirs = vec![PathBuf::from("/usr/lib/python3/dist-packages")];
    for child in children(&home.join("Library/Python")) {
        dirs.push(child.join("lib/python/site-packages"));
    }
    for child in children(&home.join(".local/lib")) {
        if name_starts(&child, "python") {
            dirs.push(child.join("site-packages"));
        }
    }
    for child in children(Path::new("/opt/homebrew/lib")) {
        if name_starts(&child, "python3") {
            dirs.push(child.join("site-packages"));
        }
    }
    for child in children(Path::new("/usr/local/lib")) {
        if name_starts(&child, "python3") {
            dirs.push(child.join("site-packages"));
            dirs.push(child.join("dist-packages"));
        }
    }
    let mut added = 0_usize;
    for dir in dirs {
        if added >= PIP_CAP {
            return;
        }
        for entry in children(&dir) {
            if added >= PIP_CAP {
                return;
            }
            if !name_ends(&entry, ".dist-info") {
                continue;
            }
            let Some(text) = read_text(&entry.join("METADATA")) else {
                continue;
            };
            let Some((name, version)) = pip_metadata(&text) else {
                continue;
            };
            let before = out.len();
            push(out, &name, &version, "PyPI", "pip");
            added += usize::from(out.len() > before);
        }
    }
}

fn name_starts(path: &Path, prefix: &str) -> bool {
    path.file_name()
        .and_then(|item| item.to_str())
        .is_some_and(|name| name.starts_with(prefix))
}

fn name_ends(path: &Path, suffix: &str) -> bool {
    path.file_name()
        .and_then(|item| item.to_str())
        .is_some_and(|name| name.ends_with(suffix))
}

fn children(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect()
}

fn read_text(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    (text.len() <= 1_000_000).then_some(text)
}
