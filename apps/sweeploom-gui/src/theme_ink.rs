//! Active accent. Gold by default; Cyberpunk switches the whole set to red.

use eframe::egui::Color32;

use crate::prefs::ThemeMode;

const GOLD: Color32 = Color32::from_rgb(196, 140, 48);
const GOLD_SOFT: Color32 = Color32::from_rgb(214, 168, 84);
const INK: Color32 = Color32::from_rgb(17, 18, 22);
/// Night City red. The 2077 mark is red on black, not the yellow HUD.
const RED: Color32 = Color32::from_rgb(255, 0, 60);
const RED_SOFT: Color32 = Color32::from_rgb(255, 92, 122);

struct Ink {
    accent: Color32,
    soft: Color32,
    ink: Color32,
    warn: Color32,
    ok: Color32,
    chrome: Color32,
    cyber: bool,
}

impl Ink {
    fn gold() -> Self {
        Self {
            accent: GOLD,
            soft: GOLD_SOFT,
            ink: INK,
            warn: Color32::from_rgb(196, 72, 48),
            ok: Color32::from_rgb(46, 128, 88),
            chrome: Color32::from_rgb(18, 20, 24),
            cyber: false,
        }
    }

    /// Light rail: the site's warm paper, not a black sidebar.
    fn paper() -> Self {
        Self {
            accent: GOLD,
            soft: GOLD_SOFT,
            ink: INK,
            warn: Color32::from_rgb(166, 61, 39),
            ok: Color32::from_rgb(29, 107, 71),
            chrome: Color32::from_rgb(248, 247, 244),
            cyber: false,
        }
    }

    fn cyber() -> Self {
        Self {
            accent: RED,
            soft: RED_SOFT,
            ink: Color32::from_rgb(16, 4, 8),
            warn: Color32::from_rgb(255, 120, 72),
            ok: Color32::from_rgb(48, 210, 176),
            chrome: Color32::from_rgb(10, 6, 8),
            cyber: true,
        }
    }
}

thread_local! {
    static LIVE: std::cell::RefCell<Ink> = std::cell::RefCell::new(Ink::gold());
}

fn read<T>(pick: impl FnOnce(&Ink) -> T) -> T {
    LIVE.with(|ink| pick(&ink.borrow()))
}

pub(crate) fn is_cyber() -> bool {
    read(|ink| ink.cyber)
}

pub(super) fn install(mode: ThemeMode, dark: bool) {
    LIVE.with(|ink| {
        *ink.borrow_mut() = if mode == ThemeMode::Cyberpunk {
            Ink::cyber()
        } else if dark {
            Ink::gold()
        } else {
            Ink::paper()
        };
    });
}

/// Accent for marks and the selected rail. Gold, or Cyberpunk red.
#[must_use]
pub fn accent() -> Color32 {
    read(|ink| ink.accent)
}

/// Softer accent for chips on dark chrome.
#[must_use]
pub fn accent_soft() -> Color32 {
    read(|ink| ink.soft)
}

/// Link color. Light paper uses the darkened site gold so small text stays readable.
pub(super) fn link(dark: bool) -> Color32 {
    if dark {
        accent_soft()
    } else {
        Color32::from_rgb(133, 86, 15)
    }
}

/// Ink used on accent fills.
#[must_use]
pub fn ink() -> Color32 {
    read(|ink| ink.ink)
}

/// Warning / blocked / critical free space.
#[must_use]
pub fn warn() -> Color32 {
    read(|ink| ink.warn)
}

/// Safe / quiet chip.
#[must_use]
pub fn ok() -> Color32 {
    read(|ink| ink.ok)
}

/// Dark sidebar / header fill.
#[must_use]
pub fn chrome() -> Color32 {
    read(|ink| ink.chrome)
}
