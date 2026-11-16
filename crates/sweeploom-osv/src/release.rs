//! Map `/etc/os-release` onto an OSV ecosystem string. Unknown releases stay unnamed.

pub(crate) fn ecosystem(text: &str) -> Option<String> {
    let mut id = String::new();
    let mut version_id = String::new();
    let mut version = String::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("ID=") {
            id = unquote(rest);
        } else if let Some(rest) = line.strip_prefix("VERSION_ID=") {
            version_id = unquote(rest);
        } else if let Some(rest) = line.strip_prefix("VERSION=") {
            version = unquote(rest);
        }
    }
    match id.to_ascii_lowercase().as_str() {
        "debian" => dotted(&version_id, 1).map(|n| format!("Debian:{n}")),
        "ubuntu" => ubuntu(&version_id, &version),
        "alpine" => dotted(&version_id, 2).map(|n| format!("Alpine:v{n}")),
        "almalinux" => dotted(&version_id, 1).map(|n| format!("AlmaLinux:{n}")),
        "rocky" => dotted(&version_id, 1).map(|n| format!("Rocky Linux:{n}")),
        _ => None,
    }
}

fn ubuntu(version_id: &str, version: &str) -> Option<String> {
    let id = dotted(version_id, 2)?;
    if version.to_ascii_lowercase().contains("lts") || id.ends_with(".04") {
        Some(format!("Ubuntu:{id}:LTS"))
    } else {
        Some(format!("Ubuntu:{id}"))
    }
}

fn unquote(raw: &str) -> String {
    let raw = raw.trim();
    raw.trim_matches('"').trim().to_owned()
}

/// The first `parts` numeric components. `3.20.1` with 2 is `3.20`.
fn dotted(raw: &str, parts: usize) -> Option<String> {
    let mut out = String::new();
    let mut seen = 0_usize;
    for ch in raw.trim().chars() {
        if ch == '.' {
            seen += 1;
            if seen >= parts {
                break;
            }
            out.push('.');
            continue;
        }
        if !ch.is_ascii_digit() {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() || out.ends_with('.') {
        None
    } else {
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::ecosystem;

    #[test]
    fn release_names_match_osv() {
        assert_eq!(
            ecosystem("ID=debian\nVERSION_ID=\"12\"\n"),
            Some("Debian:12".to_owned())
        );
        assert_eq!(
            ecosystem("ID=ubuntu\nVERSION_ID=\"24.04\"\nVERSION=\"24.04.1 LTS (Noble)\"\n"),
            Some("Ubuntu:24.04:LTS".to_owned())
        );
        assert_eq!(
            ecosystem("ID=ubuntu\nVERSION_ID=24.10\nVERSION=\"24.10 (Oracular)\"\n"),
            Some("Ubuntu:24.10".to_owned())
        );
        assert_eq!(
            ecosystem("ID=alpine\nVERSION_ID=3.20.1\n"),
            Some("Alpine:v3.20".to_owned())
        );
        assert_eq!(
            ecosystem("ID=almalinux\nVERSION_ID=\"9.4\"\n"),
            Some("AlmaLinux:9".to_owned())
        );
        assert_eq!(
            ecosystem("ID=rocky\nVERSION_ID=9.3\n"),
            Some("Rocky Linux:9".to_owned())
        );
        assert_eq!(ecosystem("ID=fedora\nVERSION_ID=40\n"), None);
    }
}
