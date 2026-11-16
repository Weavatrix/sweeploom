//! Pure parsers for language-package metadata. No directory walk.

use serde_json::Value;

use crate::model::version_ok;

pub(crate) fn cargo_text(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(start) = line.find('"') else {
            continue;
        };
        let rest = &line[start + 1..];
        let Some(end) = rest.find('"') else {
            continue;
        };
        if let Some(pair) = cargo_spec(&rest[..end]) {
            out.push(pair);
        }
    }
    out
}

pub(crate) fn cargo_spec(spec: &str) -> Option<(String, String)> {
    if !spec.contains("(registry+") {
        return None;
    }
    let head = spec.split(" (").next()?;
    let (name, version) = head.rsplit_once(' ')?;
    version_ok(version).then(|| (name.to_owned(), version.to_owned()))
}

pub(crate) fn npm_doc(text: &str) -> Option<(String, String)> {
    let value: Value = serde_json::from_str(text).ok()?;
    let name = value.get("name")?.as_str()?.trim();
    let version = value.get("version")?.as_str()?.trim();
    (version_ok(version) && !name.is_empty()).then(|| (name.to_owned(), version.to_owned()))
}

pub(crate) fn composer_doc(text: &str) -> Vec<(String, String)> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let Some(packages) = value
        .get("packages")
        .and_then(Value::as_array)
        .or_else(|| value.as_array())
    else {
        return Vec::new();
    };
    packages
        .iter()
        .filter_map(|pkg| {
            let name = pkg.get("name")?.as_str()?.trim();
            let version = pkg.get("version")?.as_str()?.trim().trim_start_matches('v');
            version_ok(version).then(|| (name.to_owned(), version.to_owned()))
        })
        .collect()
}

pub(crate) fn pip_metadata(text: &str) -> Option<(String, String)> {
    let mut name = None;
    let mut version = None;
    for line in text.lines() {
        if line.is_empty() {
            break;
        }
        if let Some(rest) = line.strip_prefix("Name: ") {
            name = Some(pypi_name(rest));
        } else if let Some(rest) = line.strip_prefix("Version: ") {
            version = Some(rest.trim().to_owned());
        }
    }
    let version = version.filter(|item| version_ok(item))?;
    Some((name?, version))
}

fn pypi_name(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace('_', "-")
}

pub(crate) fn gem_dir(file_name: &str) -> Option<(String, String)> {
    let (name, version) = file_name.rsplit_once('-')?;
    if !version.starts_with(|ch: char| ch.is_ascii_digit()) || !version_ok(version) {
        return None;
    }
    (!name.is_empty()).then(|| (name.to_owned(), version.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::{cargo_spec, composer_doc, gem_dir, npm_doc, pip_metadata};

    #[test]
    fn language_metadata_keeps_the_published_version() {
        assert_eq!(
            cargo_spec("ripgrep 14.1.0 (registry+https://github.com/rust-lang/crates.io-index)")
                .as_ref()
                .map(|(n, v)| (n.as_str(), v.as_str())),
            Some(("ripgrep", "14.1.0"))
        );
        assert!(cargo_spec("tool 1.0.0 (path+file:///tmp/tool)").is_none());
        assert_eq!(
            npm_doc(r#"{"name":"lodash","version":"4.17.20"}"#).unwrap(),
            ("lodash".to_owned(), "4.17.20".to_owned())
        );
        let composer =
            composer_doc(r#"{"packages":[{"name":"guzzlehttp/guzzle","version":"v7.4.0"}]}"#);
        assert_eq!(composer[0].1, "7.4.0");
        assert_eq!(
            pip_metadata("Name: Requests\nVersion: 2.31.0\n\nbody\n"),
            Some(("requests".to_owned(), "2.31.0".to_owned()))
        );
        assert_eq!(gem_dir("diff-lcs-1.5.0").unwrap().0, "diff-lcs");
    }
}
