//! What an embedding application needs to tell a person how loaded this computer is
//! and where its disk space went, without the desktop app.
//!
//! - [`host_load`] samples memory, swap, CPU, volumes and the heaviest live sessions.
//!   It walks the process table once and never reads files.
//! - [`space_summary`] measures coding-agent stores, the [`catalog`] of known caches
//!   and user data, and the build output of the projects the caller names. It stops
//!   at the caller's deadline and says so; it never deletes anything.
//!
//! Sizes are allocated disk blocks. Chat history, secrets and databases are reported,
//! never offered as regenerable.

pub mod catalog;
mod load;
mod space;
mod space_agents;
mod space_measure;

pub use load::{HostLoad, SessionLoad, VolumeSpace, host_load};
pub use space::{
    SpaceGroup, SpaceItem, SpaceItemKind, SpaceOptions, SpaceSection, SpaceSummary, space_summary,
};

#[cfg(test)]
mod tests;
