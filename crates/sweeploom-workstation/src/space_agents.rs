//! Coding-agent stores and project build output.

use std::path::{Path, PathBuf};
use std::time::Duration;

use sweeploom_ai::{AiClass, discover_stores, inspect_store};
use sweeploom_core::DeletionStrategy;
use sweeploom_dev::collect_review;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;

use crate::space::{SpaceGroup, SpaceItem, SpaceItemKind, SpaceOptions, SpaceSection, group, past};

/// One group per discovered agent store, children classified by name only.
pub(crate) fn agent_groups(locations: &UserLocations, options: &SpaceOptions) -> Vec<SpaceGroup> {
    let mut groups: Vec<SpaceGroup> = Vec::new();
    for (id, store) in (20_000_u64..).zip(discover_stores(locations)) {
        if past(options.deadline) {
            break;
        }
        let offer = inspect_store(id, store);
        let tool = match &offer.candidate.owner {
            sweeploom_core::CandidateOwner::Application(tool) => tool.clone(),
            _ => "agent".to_owned(),
        };
        let items = offer
            .entries
            .iter()
            .map(|entry| SpaceItem {
                title: entry.relative.clone(),
                path: entry.candidate.path.clone(),
                bytes: entry
                    .candidate
                    .allocated_bytes
                    .unwrap_or(entry.candidate.logical_bytes),
                kind: agent_kind(entry.class),
                partial: offer.capped,
            })
            .collect();
        let mut next = group(
            format!("agent:{tool}"),
            agent_title(&tool).to_owned(),
            SpaceSection::Agents,
            items,
            options,
        );
        // A tool with two stores (Claude Code and its server commander) stays one row.
        if let Some(existing) = groups.iter_mut().find(|item| item.id == next.id) {
            existing.bytes = existing.bytes.saturating_add(next.bytes);
            existing.regenerable_bytes = existing
                .regenerable_bytes
                .saturating_add(next.regenerable_bytes);
            existing.partial |= next.partial;
            existing.items.append(&mut next.items);
            existing
                .items
                .sort_by_key(|item| std::cmp::Reverse(item.bytes));
            existing.items.truncate(options.max_items);
        } else {
            groups.push(next);
        }
    }
    groups
}

const fn agent_kind(class: AiClass) -> SpaceItemKind {
    match class {
        AiClass::Cache | AiClass::Log => SpaceItemKind::Regenerable,
        AiClass::History => SpaceItemKind::History,
        AiClass::Secret | AiClass::Sqlite => SpaceItemKind::Protected,
        AiClass::Context => SpaceItemKind::Context,
        AiClass::Settings | AiClass::Other => SpaceItemKind::Inspect,
    }
}

fn agent_title(tool: &str) -> &str {
    match tool {
        "claude" => "Claude Code",
        "claude-desktop" => "Claude Desktop",
        "codex" => "Codex",
        "cursor" => "Cursor",
        "opencode" => "OpenCode",
        "gemini" => "Gemini",
        "grok" => "Grok",
        "weavatrix" => "Weavatrix",
        other => other,
    }
}

/// Build output (Cargo targets, `node_modules`, Python caches) of the named projects.
/// Output a live process uses, or whose project has uncommitted work, is listed as
/// inspect-only rather than regenerable.
pub(crate) fn project_group(options: &SpaceOptions) -> Option<SpaceGroup> {
    if options.project_roots.is_empty() {
        return None;
    }
    let processes = ProcessSampler::new()
        .refresh(Duration::from_millis(80))
        .processes;
    let items: Vec<SpaceItem> = collect_review(&options.project_roots, &processes)
        .into_iter()
        .map(|row| {
            let regenerable = !row.candidate.safety.is_blocked()
                && row.candidate.deletion == DeletionStrategy::PermanentGenerated;
            SpaceItem {
                title: project_title(&options.project_roots, &row.candidate.path),
                bytes: row
                    .candidate
                    .allocated_bytes
                    .unwrap_or(row.candidate.logical_bytes),
                path: row.candidate.path,
                kind: if regenerable {
                    SpaceItemKind::Regenerable
                } else {
                    SpaceItemKind::Inspect
                },
                partial: false,
            }
        })
        .collect();
    (!items.is_empty()).then(|| {
        group(
            "projects".to_owned(),
            "Project build output".to_owned(),
            SpaceSection::Projects,
            items,
            options,
        )
    })
}

/// `project/relative/output`, short enough for a phone row.
fn project_title(roots: &[PathBuf], path: &Path) -> String {
    roots
        .iter()
        .filter_map(|root| {
            let relative = path.strip_prefix(root).ok()?;
            let name = root.file_name()?.to_string_lossy();
            Some(format!("{name}/{}", relative.display()))
        })
        .min_by_key(String::len)
        .unwrap_or_else(|| path.display().to_string())
}
