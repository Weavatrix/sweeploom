//! Packages this machine can name. No full-disk walk and no remote host.

use std::collections::HashSet;
use std::path::Path;

use crate::apk;
use crate::dpkg;
use crate::langs;
use crate::model::Package;
use crate::release;
use crate::rpm;

const MAX_PACKAGES: usize = 2000;
const SENT: &str = "Only name, version, and ecosystem were sent to api.osv.dev.";
const NOT_OSV: &str =
    "Homebrew formulae and Mac applications are not an OSV ecosystem and were not sent.";
const UNKNOWN_OS: &str =
    "This OS release is not an OSV ecosystem SweepLoom knows, so system packages were not sent.";

pub(crate) fn local(home: &Path) -> (Vec<Package>, Vec<String>) {
    let mut packages = Vec::new();
    let mut notes = vec![SENT.to_owned(), NOT_OSV.to_owned()];
    langs::collect(home, &mut packages);
    system(&mut packages, &mut notes);
    let mut packages = dedupe(packages);
    if packages.len() > MAX_PACKAGES {
        packages.truncate(MAX_PACKAGES);
        notes.push(format!("Stopped after {MAX_PACKAGES} packages."));
    }
    (packages, notes)
}

fn system(out: &mut Vec<Package>, notes: &mut Vec<String>) {
    let release_text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let Some(ecosystem) = release::ecosystem(&release_text) else {
        if system_db_present() {
            notes.push(UNKNOWN_OS.to_owned());
        }
        return;
    };
    if let Ok(text) = std::fs::read_to_string("/var/lib/dpkg/status") {
        dpkg::push_status(&text, &ecosystem, out);
        return;
    }
    if let Ok(text) = std::fs::read_to_string("/lib/apk/db/installed") {
        apk::push_installed(&text, &ecosystem, out);
        return;
    }
    if (ecosystem.starts_with("AlmaLinux") || ecosystem.starts_with("Rocky Linux"))
        && let Some(text) = rpm::query()
    {
        rpm::push_lines(&text, &ecosystem, out);
    }
}

fn system_db_present() -> bool {
    Path::new("/var/lib/dpkg/status").is_file()
        || Path::new("/lib/apk/db/installed").is_file()
        || Path::new("/var/lib/rpm").is_dir()
}

fn dedupe(packages: Vec<Package>) -> Vec<Package> {
    let mut seen = HashSet::new();
    packages
        .into_iter()
        .filter(|pkg| seen.insert((pkg.ecosystem.clone(), pkg.name.clone(), pkg.version.clone())))
        .collect()
}
