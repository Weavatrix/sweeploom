//! A bounded where-did-the-space-go summary. Measures; never deletes.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use sweeploom_platform::UserLocations;

use crate::catalog::Section;
use crate::{space_agents, space_measure};

/// Where a group of measured locations belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpaceSection {
    /// Coding-agent stores: Claude Code, Claude Desktop, Codex, Cursor and others.
    Agents,
    /// Build output inside the caller's projects.
    Projects,
    /// Regenerable package, build and download caches.
    Caches,
    /// Downloaded AI models.
    Models,
    /// User-owned data: archives, backups, logs and toolchains.
    Data,
    /// Simulators, virtual machine disks, Downloads and the Trash.
    System,
}

impl SpaceSection {
    /// Stable lowercase identifier for wire formats.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Agents => "agents",
            Self::Projects => "projects",
            Self::Caches => "caches",
            Self::Models => "models",
            Self::Data => "data",
            Self::System => "system",
        }
    }

    pub(crate) const fn from_catalog(section: Section) -> Self {
        match section {
            Section::Caches => Self::Caches,
            Section::Models => Self::Models,
            Section::Data => Self::Data,
        }
    }
}

/// What a measured location is, as far as removal goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpaceItemKind {
    /// Regenerable cache, log or build output.
    Regenerable,
    /// Chat transcripts and history. Never regenerable.
    History,
    /// Credentials and databases. Never offered.
    Protected,
    /// Always-on agent context (rules, skills, plugins).
    Context,
    /// User data that may only go to the Trash after review.
    UserData,
    /// Measured only; its owning tool removes it.
    Inspect,
}

impl SpaceItemKind {
    /// Stable lowercase identifier for wire formats.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Regenerable => "regenerable",
            Self::History => "history",
            Self::Protected => "protected",
            Self::Context => "context",
            Self::UserData => "user-data",
            Self::Inspect => "inspect",
        }
    }
}

/// One measured location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceItem {
    /// Human label.
    pub title: String,
    /// Absolute path.
    pub path: PathBuf,
    /// Allocated bytes; a lower bound when `partial`.
    pub bytes: u64,
    /// What removal would mean.
    pub kind: SpaceItemKind,
    /// True when some entries could not be read.
    pub partial: bool,
}

/// A titled group of measured locations, largest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceGroup {
    /// Stable identifier, such as `agent:codex` or `caches`.
    pub id: String,
    /// Human title.
    pub title: String,
    /// Section.
    pub section: SpaceSection,
    /// Sum over every measured item, including those beyond `items`.
    pub bytes: u64,
    /// Sum over regenerable items.
    pub regenerable_bytes: u64,
    /// True when some item is a lower bound.
    pub partial: bool,
    /// The largest items, at most [`SpaceOptions::max_items`].
    pub items: Vec<SpaceItem>,
}

/// Bounds of one summary.
#[derive(Clone, Debug)]
pub struct SpaceOptions {
    /// Stop measuring at this moment; the summary then reports `complete: false`.
    pub deadline: Option<Instant>,
    /// Project directories whose build output is measured. Empty skips projects.
    pub project_roots: Vec<PathBuf>,
    /// Items kept per group.
    pub max_items: usize,
    /// Items smaller than this are summed but not listed; groups smaller than
    /// this are dropped.
    pub min_item_bytes: u64,
}

impl Default for SpaceOptions {
    fn default() -> Self {
        Self {
            deadline: None,
            project_roots: Vec::new(),
            max_items: 8,
            min_item_bytes: 1024 * 1024,
        }
    }
}

/// The measured groups, nonempty groups only, largest first.
#[derive(Clone, Debug)]
pub struct SpaceSummary {
    /// When measuring began.
    pub started_at: SystemTime,
    /// How long it took.
    pub duration: Duration,
    /// False when the deadline cut measuring short.
    pub complete: bool,
    /// Groups.
    pub groups: Vec<SpaceGroup>,
}

type Step<'a> = dyn Fn(&mut Vec<SpaceGroup>) + 'a;

/// Measure agent stores, system locations, the catalog and project build output,
/// in that order, until `options.deadline`. Reads metadata only.
#[must_use]
pub fn space_summary(locations: &UserLocations, options: &SpaceOptions) -> SpaceSummary {
    let started_at = SystemTime::now();
    let clock = Instant::now();
    let mut groups = Vec::new();
    let mut complete = true;
    let steps: [&Step<'_>; 4] = [
        &|groups| groups.extend(space_agents::agent_groups(locations, options)),
        &|groups| groups.extend(space_measure::system_group(&locations.home, options)),
        &|groups| groups.extend(space_measure::catalog_groups(&locations.home, options)),
        &|groups| groups.extend(space_agents::project_group(options)),
    ];
    for step in steps {
        if past(options.deadline) {
            complete = false;
            break;
        }
        step(&mut groups);
    }
    // A step that met the deadline stopped early inside itself.
    complete &= !past(options.deadline);
    groups.retain(|group| group.bytes > 0 && group.bytes >= options.min_item_bytes);
    groups.sort_by_key(|item| std::cmp::Reverse(item.bytes));
    SpaceSummary {
        started_at,
        duration: clock.elapsed(),
        complete,
        groups,
    }
}

pub(crate) fn past(deadline: Option<Instant>) -> bool {
    deadline.is_some_and(|deadline| Instant::now() >= deadline)
}

/// Build a group from measured items: sums everything, lists the largest.
pub(crate) fn group(
    id: String,
    title: String,
    section: SpaceSection,
    mut items: Vec<SpaceItem>,
    options: &SpaceOptions,
) -> SpaceGroup {
    let bytes = items.iter().map(|item| item.bytes).sum();
    let regenerable_bytes = items
        .iter()
        .filter(|item| item.kind == SpaceItemKind::Regenerable)
        .map(|item| item.bytes)
        .sum();
    let partial = items.iter().any(|item| item.partial);
    items.retain(|item| item.bytes >= options.min_item_bytes);
    items.sort_by_key(|item| std::cmp::Reverse(item.bytes));
    items.truncate(options.max_items);
    SpaceGroup {
        id,
        title,
        section,
        bytes,
        regenerable_bytes,
        partial,
        items,
    }
}
