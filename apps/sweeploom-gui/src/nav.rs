//! First-class navigation. Sessions are not buried in Settings.

/// Primary navigation (sidebar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    /// Machine pressure cards.
    Overview,
    /// Logical sessions.
    Sessions,
    /// Process activity and saved disk scans.
    History,
    /// Project output and native tool storage.
    Cleanup,
    /// Project heat. Opens as a Cleanup tab; hidden from the sidebar.
    Projects,
    /// Folder inspector.
    Explorer,
    /// Browser process trees.
    Browser,
    /// Live sockets and per-process traffic.
    Network,
    /// Known vulnerabilities from OSV for named packages.
    Advisories,
    /// Encrypted folder for tokens, passkeys, and pinned files.
    Vault,
    /// AI storage.
    Ai,
    /// Local settings.
    Settings,
}

/// Where a deep link lands: a screen, or a screen plus its sub-view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    /// A screen as last left.
    Screen(Nav),
    /// Cleanup → Project output (the former Review screen).
    ProjectOutput,
    /// Cleanup → Projects.
    Projects,
    /// History → Disk scans (the former Scan history screen).
    DiskScans,
}

impl Nav {
    /// Sidebar order.
    pub const ALL: [Self; 11] = [
        Self::Overview,
        Self::Sessions,
        Self::History,
        Self::Network,
        Self::Advisories,
        Self::Cleanup,
        Self::Explorer,
        Self::Browser,
        Self::Ai,
        Self::Vault,
        Self::Settings,
    ];

    /// Short label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Sessions => "Sessions",
            Self::History => "History",
            Self::Cleanup => "Cleanup",
            Self::Projects => "Projects",
            Self::Explorer => "Explorer",
            Self::Browser => "Browser",
            Self::Network => "Network",
            Self::Advisories => "Advisories",
            Self::Ai => "AI",
            Self::Vault => "Vault",
            Self::Settings => "Settings",
        }
    }

    /// Sidebar section heading.
    #[must_use]
    pub const fn section(self) -> &'static str {
        match self {
            Self::Overview | Self::Sessions | Self::History | Self::Network | Self::Advisories => {
                "LIVE"
            }
            Self::Cleanup | Self::Projects | Self::Explorer => "DISK",
            Self::Browser | Self::Ai => "WORKSPACE",
            Self::Vault | Self::Settings => "APP",
        }
    }

    /// Sidebar glyph.
    #[must_use]
    pub const fn glyph(self) -> crate::icons::Glyph {
        match self {
            Self::Overview => crate::icons::Glyph::Overview,
            Self::Sessions => crate::icons::Glyph::Sessions,
            Self::History => crate::icons::Glyph::History,
            Self::Cleanup => crate::icons::Glyph::Review,
            Self::Projects => crate::icons::Glyph::Projects,
            Self::Explorer => crate::icons::Glyph::Explorer,
            Self::Browser => crate::icons::Glyph::Browser,
            Self::Network => crate::icons::Glyph::Network,
            Self::Advisories => crate::icons::Glyph::Review,
            Self::Ai => crate::icons::Glyph::Ai,
            Self::Vault => crate::icons::Glyph::Disk,
            Self::Settings => crate::icons::Glyph::Settings,
        }
    }

    /// Sidebar entries. The App Store edition has no browser companion.
    #[must_use]
    pub const fn visible(self) -> bool {
        !matches!(self, Self::Projects)
            && !(crate::edition::STORE && matches!(self, Self::Browser | Self::Advisories))
    }

    /// Screens that manage their own scrolling (tables pinned to the window).
    #[must_use]
    pub const fn owns_scroll(self) -> bool {
        !matches!(
            self,
            Self::Overview | Self::Browser | Self::Settings | Self::Vault
        )
    }

    /// Screens that paint the live process table. Other screens keep the last sample.
    #[must_use]
    pub const fn needs_live_sample(self) -> bool {
        matches!(
            self,
            Self::Overview | Self::Sessions | Self::History | Self::Browser | Self::Network
        )
    }
}

impl Dest {
    /// Sidebar item this destination highlights.
    #[must_use]
    pub const fn nav(self) -> Nav {
        match self {
            Self::Screen(nav) => nav,
            Self::ProjectOutput | Self::Projects => Nav::Cleanup,
            Self::DiskScans => Nav::History,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_screens_route_to_their_parent() {
        assert_eq!(Nav::ALL.len(), 11);
        assert_eq!(Dest::ProjectOutput.nav(), Nav::Cleanup);
        assert_eq!(Dest::Projects.nav(), Nav::Cleanup);
        assert_eq!(Dest::DiskScans.nav(), Nav::History);
        assert!(!Nav::Projects.visible());
        assert!(Nav::Network.visible());
        assert!(Nav::Advisories.visible());
        assert!(Nav::Vault.visible());
        assert!(!Nav::Advisories.needs_live_sample());
        assert!(!Nav::Vault.needs_live_sample());
        assert_eq!(Dest::Screen(Nav::Ai).nav(), Nav::Ai);
        let sections: Vec<_> = Nav::ALL.iter().map(|nav| nav.section()).collect();
        assert_eq!(sections.first(), Some(&"LIVE"));
        assert_eq!(sections.last(), Some(&"APP"));
        assert!(Nav::Overview.needs_live_sample());
        assert!(Nav::Sessions.needs_live_sample());
        assert!(Nav::History.needs_live_sample());
        assert!(Nav::Network.needs_live_sample());
        assert!(Nav::Browser.needs_live_sample());
        assert!(!Nav::Cleanup.needs_live_sample());
        assert!(!Nav::Projects.needs_live_sample());
        assert!(!Nav::Explorer.needs_live_sample());
        assert!(!Nav::Ai.needs_live_sample());
        assert!(!Nav::Settings.needs_live_sample());
    }
}
