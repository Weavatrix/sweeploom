//! Installed packages from Alpine's `/lib/apk/db/installed` database.

use crate::model::{Package, push};

pub(crate) fn push_installed(text: &str, ecosystem: &str, out: &mut Vec<Package>) {
    let mut name = String::new();
    let mut version = String::new();
    for line in text.lines() {
        if line.is_empty() {
            push(out, &name, &version, ecosystem, "apk");
            name.clear();
            version.clear();
            continue;
        }
        if let Some(rest) = line.strip_prefix("P:") {
            name = rest.trim().to_owned();
        } else if let Some(rest) = line.strip_prefix("V:") {
            version = rest.trim().to_owned();
        }
    }
    push(out, &name, &version, ecosystem, "apk");
}

#[cfg(test)]
mod tests {
    use super::push_installed;

    #[test]
    fn package_and_version_lines_become_one_package() {
        let text = "P:busybox\nV:1.36.1-r29\nT:size\n\nP:openssl\nV:3.3.2-r0\n";
        let mut out = Vec::new();
        push_installed(text, "Alpine:v3.20", &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out[1].name, "openssl");
        assert_eq!(out[1].version, "3.3.2-r0");
        assert_eq!(out[1].source, "apk");
    }
}
