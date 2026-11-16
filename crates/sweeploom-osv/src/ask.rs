//! Ask OSV about exact package versions, then attach summaries for the first ids.

use std::collections::HashMap;

use crate::http;
use crate::model::{Hit, Package, id_ok};
use crate::query::{self, Slot};

const BATCH: usize = 100;
const PAGES: usize = 4;
const HYDRATE: usize = 40;
const MAX_HITS: usize = 400;
const QUERYBATCH: &str = "https://api.osv.dev/v1/querybatch";

pub(crate) fn resolve(packages: &[Package]) -> Result<(Vec<Hit>, bool), String> {
    let ids_for = fetch_ids(packages)?;
    let details = hydrate(&ids_for);
    let total: usize = ids_for.iter().map(Vec::len).sum();
    Ok((hits(packages, &ids_for, &details), total > MAX_HITS))
}

fn fetch_ids(packages: &[Package]) -> Result<Vec<Vec<String>>, String> {
    let mut found = vec![Vec::new(); packages.len()];
    let mut pending: Vec<(usize, Option<String>)> =
        (0..packages.len()).map(|index| (index, None)).collect();
    for _ in 0..PAGES {
        if pending.is_empty() {
            break;
        }
        pending = one_pass(packages, &pending, &mut found)?;
    }
    Ok(found)
}

fn one_pass(
    packages: &[Package],
    pending: &[(usize, Option<String>)],
    found: &mut [Vec<String>],
) -> Result<Vec<(usize, Option<String>)>, String> {
    let mut next = Vec::new();
    for chunk in pending.chunks(BATCH) {
        let queries: Vec<(&Package, Option<&str>)> = chunk
            .iter()
            .map(|(index, token)| (&packages[*index], token.as_deref()))
            .collect();
        let slots = query::parse_batch(&http::post_json(QUERYBATCH, &query::body(&queries))?)?;
        if slots.len() != chunk.len() {
            return Err("OSV returned a different number of results than queries".to_owned());
        }
        for (slot, (index, _)) in slots.into_iter().zip(chunk.iter()) {
            keep(&slot, &mut found[*index]);
            if let Some(token) = slot.next {
                next.push((*index, Some(token)));
            }
        }
    }
    Ok(next)
}

fn keep(slot: &Slot, into: &mut Vec<String>) {
    for id in &slot.ids {
        if id_ok(id) && !into.iter().any(|have| have == id) {
            into.push(id.clone());
        }
    }
}

fn hydrate(ids_for: &[Vec<String>]) -> HashMap<String, (String, String)> {
    let mut details = HashMap::new();
    for id in ids_for.iter().flatten() {
        if details.len() >= HYDRATE || details.contains_key(id) {
            continue;
        }
        let url = format!("https://api.osv.dev/v1/vulns/{id}");
        if let Ok(body) = http::get(&url) {
            details.insert(id.clone(), query::advisory_text(&body));
        }
    }
    details
}

fn hits(
    packages: &[Package],
    ids_for: &[Vec<String>],
    details: &HashMap<String, (String, String)>,
) -> Vec<Hit> {
    let mut out = Vec::new();
    for (pkg, ids) in packages.iter().zip(ids_for.iter()) {
        for id in ids {
            if out.len() == MAX_HITS {
                return out;
            }
            let (summary, severity) = details.get(id).cloned().unwrap_or_default();
            out.push(Hit {
                package: pkg.name.clone(),
                version: pkg.version.clone(),
                ecosystem: pkg.ecosystem.clone(),
                source: pkg.source.clone(),
                id: id.clone(),
                summary,
                severity,
            });
        }
    }
    out
}
