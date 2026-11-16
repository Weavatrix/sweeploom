//! JSON for `POST /v1/querybatch`, and the small fields we show from an advisory.

use serde_json::Value;

use crate::model::Package;

pub(crate) struct Slot {
    pub ids: Vec<String>,
    pub next: Option<String>,
}

pub(crate) fn body(packages: &[(&Package, Option<&str>)]) -> String {
    let queries: Vec<Value> = packages
        .iter()
        .map(|(pkg, token)| {
            let mut query = serde_json::json!({
                "version": pkg.version,
                "package": {"name": pkg.name, "ecosystem": pkg.ecosystem}
            });
            if let Some(token) = token {
                query["page_token"] = Value::String((*token).to_owned());
            }
            query
        })
        .collect();
    serde_json::json!({"queries": queries}).to_string()
}

pub(crate) fn parse_batch(text: &str) -> Result<Vec<Slot>, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let results = value
        .get("results")
        .and_then(Value::as_array)
        .ok_or_else(|| "OSV returned no results".to_owned())?;
    Ok(results.iter().map(slot_of).collect())
}

fn slot_of(item: &Value) -> Slot {
    let ids = item
        .get("vulns")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|vuln| vuln.get("id").and_then(Value::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let next = item
        .get("next_page_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .map(str::to_owned);
    Slot { ids, next }
}

/// Summary, then a severity word. A CVSS vector is not turned into a number.
pub(crate) fn advisory_text(text: &str) -> (String, String) {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return (String::new(), String::new());
    };
    let summary = value
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    (summary, severity_word(&value))
}

fn severity_word(value: &Value) -> String {
    let Some(text) = value
        .pointer("/database_specific/severity")
        .and_then(Value::as_str)
    else {
        return String::new();
    };
    let text = text.trim();
    if text.is_empty() || text.len() > 24 || text.contains('/') {
        String::new()
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::{advisory_text, body, parse_batch};
    use crate::model::Package;

    fn pkg() -> Package {
        Package {
            name: "jinja2".to_owned(),
            version: "2.4.1".to_owned(),
            ecosystem: "PyPI".to_owned(),
            source: "pip".to_owned(),
        }
    }

    #[test]
    fn query_sends_name_version_and_ecosystem_only() {
        let package = pkg();
        let text = body(&[(&package, None)]);
        assert!(text.contains("\"jinja2\""));
        assert!(text.contains("\"2.4.1\""));
        assert!(text.contains("\"PyPI\""));
        assert!(!text.contains("path"));
        assert!(!text.contains('/'));
    }

    #[test]
    fn batch_ids_keep_query_order() {
        let text = r#"{"results":[{"vulns":[{"id":"GHSA-1","modified":"2024-01-01T00:00:00Z"}]},{"vulns":[]}]}"#;
        let slots = parse_batch(text).expect("batch");
        assert_eq!(slots[0].ids, vec!["GHSA-1".to_owned()]);
        assert!(slots[1].ids.is_empty());
        assert!(slots[0].next.is_none());
    }

    #[test]
    fn summary_is_kept_and_a_cvss_vector_is_not_a_severity_word() {
        let (summary, severity) = advisory_text(
            r#"{"summary":"Jinja sandbox escape","database_specific":{"severity":"CVSS:3.1/AV:N"}}"#,
        );
        assert_eq!(summary, "Jinja sandbox escape");
        assert!(severity.is_empty());
        let (_, word) = advisory_text(r#"{"summary":"x","database_specific":{"severity":"HIGH"}}"#);
        assert_eq!(word, "HIGH");
    }
}
