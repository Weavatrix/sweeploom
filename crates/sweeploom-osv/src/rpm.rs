//! Name and version lines from `rpm -qa`.

use std::io::Read;
use std::process::{Command, Stdio};

use crate::model::{Package, push};

pub(crate) fn push_lines(text: &str, ecosystem: &str, out: &mut Vec<Package>) {
    for line in text.lines() {
        let Some((name, version)) = line.split_once('\t') else {
            continue;
        };
        push(out, name, version, ecosystem, "rpm");
    }
}

pub(crate) fn query() -> Option<String> {
    let mut child = Command::new("rpm")
        .args(["-qa", "--qf", "%{NAME}\t%{VERSION}-%{RELEASE}\n"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let mut buf = Vec::new();
    stdout.read_to_end(&mut buf).ok()?;
    let status = child.wait().ok()?;
    status
        .success()
        .then(|| String::from_utf8_lossy(&buf).into_owned())
}

#[cfg(test)]
mod tests {
    use super::push_lines;

    #[test]
    fn tab_separated_rpm_lines_keep_the_release() {
        let mut out = Vec::new();
        push_lines("openssl\t3.0.7-24.el9\n", "AlmaLinux:9", &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].version, "3.0.7-24.el9");
        assert_eq!(out[0].source, "rpm");
    }
}
