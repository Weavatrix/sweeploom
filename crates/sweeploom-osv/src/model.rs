//! A package SweepLoom can name, and an OSV advisory for one of its versions.

/// One installed package whose ecosystem OSV understands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// Package name as that ecosystem spells it.
    pub name: String,
    /// Installed version. Never a path.
    pub version: String,
    /// OSV ecosystem, for example `PyPI` or `Ubuntu:24.04:LTS`.
    pub ecosystem: String,
    /// Where the name was read: `dpkg`, `apk`, `rpm`, `pip`, `npm`, `cargo`, `gem`, `composer`.
    pub source: String,
}

/// One advisory OSV returned for an installed version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Package name.
    pub package: String,
    /// Installed version that OSV matched.
    pub version: String,
    /// OSV ecosystem sent with the query.
    pub ecosystem: String,
    /// Local source, such as `pip` or `dpkg`.
    pub source: String,
    /// OSV id, such as `GHSA-...` or `UBUNTU-CVE-...`.
    pub id: String,
    /// Short summary. Empty when the advisory body was not fetched.
    pub summary: String,
    /// Database severity word when OSV provides one. Empty otherwise.
    pub severity: String,
}

/// Result of one check. `hits` is empty when OSV reports no advisory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Packages whose name and version were sent.
    pub checked: usize,
    /// Advisories for those exact versions.
    pub hits: Vec<Hit>,
    /// What was sent, what was skipped, and any cap.
    pub notes: Vec<String>,
}

pub(crate) fn push(
    out: &mut Vec<Package>,
    name: &str,
    version: &str,
    ecosystem: &str,
    source: &str,
) {
    let name = name.trim();
    let version = version.trim();
    if !name_ok(name) || !version_ok(version) || ecosystem.is_empty() {
        return;
    }
    out.push(Package {
        name: name.to_owned(),
        version: version.to_owned(),
        ecosystem: ecosystem.to_owned(),
        source: source.to_owned(),
    });
}

fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.chars().any(char::is_control)
        && !name.starts_with('.')
}

pub(crate) fn version_ok(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 80
        && !version.contains([' ', '/', '\\'])
        && !version.starts_with("dev-")
}

/// OSV ids are placed in a URL path, so only a short safe token is fetched.
pub(crate) fn id_ok(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && id.len() <= 80
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | ':'))
}

#[cfg(test)]
mod tests {
    use super::{id_ok, push, version_ok};

    #[test]
    fn paths_and_dev_versions_are_not_packages() {
        let mut out = Vec::new();
        push(&mut out, "requests", "../local", "PyPI", "pip");
        push(&mut out, "requests", "dev-main", "PyPI", "pip");
        push(&mut out, "vendor/pkg", "1.2.3", "Packagist", "composer");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "vendor/pkg");
        assert!(version_ok("3.0.13-0ubuntu3.1"));
        assert!(!version_ok("file:../local"));
    }

    #[test]
    fn advisory_ids_stay_url_safe() {
        assert!(id_ok("GHSA-462w-v97r-4m45"));
        assert!(id_ok("ALSA-2026:89757"));
        assert!(!id_ok("../etc/passwd"));
        assert!(!id_ok(""));
    }
}
