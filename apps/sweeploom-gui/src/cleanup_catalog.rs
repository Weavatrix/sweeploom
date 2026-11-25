//! The storage catalog lives in `sweeploom-workstation`, shared with library callers.
//! Each catalog section is one Cleanup tab here.
use super::super::Pane;
use sweeploom_workstation::catalog::Section;
pub(super) use sweeploom_workstation::catalog::{Policy, RULES, Rule};

/// The Cleanup tab that lists a catalog location.
pub(super) fn pane(rule: &Rule) -> Pane {
    match rule.section {
        Section::Caches => Pane::Caches,
        Section::Models => Pane::Models,
        Section::Data => Pane::Data,
    }
}
