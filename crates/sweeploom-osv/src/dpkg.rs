//! Installed packages from a Debian or Ubuntu `/var/lib/dpkg/status` file.

use crate::model::{Package, push};

pub(crate) fn push_status(text: &str, ecosystem: &str, out: &mut Vec<Package>) {
    let mut name = String::new();
    let mut version = String::new();
    let mut installed = false;
    for line in text.lines() {
        if line.is_empty() {
            flush(&mut name, &mut version, &mut installed, ecosystem, out);
            continue;
        }
        if let Some(rest) = line.strip_prefix("Package: ") {
            name = rest.trim().to_owned();
        } else if let Some(rest) = line.strip_prefix("Version: ") {
            version = rest.trim().to_owned();
        } else if let Some(rest) = line.strip_prefix("Status: ") {
            installed = rest.split_whitespace().nth(2) == Some("installed");
        }
    }
    flush(&mut name, &mut version, &mut installed, ecosystem, out);
}

fn flush(
    name: &mut String,
    version: &mut String,
    installed: &mut bool,
    ecosystem: &str,
    out: &mut Vec<Package>,
) {
    if *installed {
        push(out, name, version, ecosystem, "dpkg");
    }
    name.clear();
    version.clear();
    *installed = false;
}

#[cfg(test)]
mod tests {
    use super::push_status;

    #[test]
    fn only_installed_packages_are_kept() {
        let text = "\
Package: openssl
Status: install ok installed
Version: 3.0.13-0ubuntu3.1

Package: oldlib
Status: deinstall ok config-files
Version: 1.0
";
        let mut out = Vec::new();
        push_status(text, "Ubuntu:24.04:LTS", &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "openssl");
        assert_eq!(out[0].version, "3.0.13-0ubuntu3.1");
        assert_eq!(out[0].source, "dpkg");
    }
}
