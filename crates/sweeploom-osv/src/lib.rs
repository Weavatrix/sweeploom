//! Known vulnerabilities for packages this machine can name.
//!
//! Queries go to `api.osv.dev` through `curl`. Each query is a package name,
//! an ecosystem, and a version. Paths, Mac applications, and Homebrew formulae
//! are not an OSV ecosystem and are not sent.

use std::path::Path;

mod apk;
mod ask;
mod collect;
mod dpkg;
mod http;
mod lang_parse;
mod langs;
mod model;
mod query;
mod release;
mod rpm;

pub use model::{Hit, Package, Report};

/// Read local package databases and ask OSV which exact versions have advisories.
///
/// An empty `hits` list means OSV reported none for the packages that were sent.
/// A transport failure is an error, not a clean result.
pub fn check(home: &Path) -> Result<Report, String> {
    let (packages, mut notes) = collect::local(home);
    if packages.is_empty() {
        notes.push("SweepLoom found no package it could name in an OSV ecosystem.".to_owned());
        return Ok(Report {
            checked: 0,
            hits: Vec::new(),
            notes,
        });
    }
    let (mut hits, truncated) = ask::resolve(&packages)?;
    if truncated {
        notes.push("Showing the first 400 advisories.".to_owned());
    }
    hits.sort_by(|left, right| (&left.package, &left.id).cmp(&(&right.package, &right.id)));
    notes.insert(0, format!("Named {} packages.", packages.len()));
    Ok(Report {
        checked: packages.len(),
        hits,
        notes,
    })
}
