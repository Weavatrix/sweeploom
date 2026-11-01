//! Persisted appearance, power and tray preferences.

use std::fs;
use std::path::Path;
use std::time::Duration;

/// Color theme selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// Follow the OS light/dark setting.
    Auto,
    /// Dark palette.
    Dark,
    /// Light palette.
    Light,
    /// Night City: near-black canvas and the red 2077 accent.
    Cyberpunk,
}

impl ThemeMode {
    /// Short label for settings.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Cyberpunk => "Cyberpunk",
        }
    }
}

/// How hard SweepLoom works while the window is open.
///
/// Balanced is the default. A missing or unknown value stays Balanced, so an
/// older `prefs.json` does not reset the theme or the tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerMode {
    /// Slow samples, and project folders only while Projects is open.
    Low,
    /// Sample every second and measure project folders on any screen.
    High,
    /// A few samples a minute. Project folders only while Projects is open.
    ///
    /// Last, so an unknown saved value lands here instead of wiping prefs.
    #[default]
    #[serde(other)]
    Balanced,
}

impl PowerMode {
    /// Short label for settings.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Balanced => "Balanced",
            Self::High => "High",
        }
    }

    /// How often the process table is refreshed.
    #[must_use]
    pub const fn sample_interval(self) -> Duration {
        match self {
            Self::Low => Duration::from_secs(8),
            Self::Balanced => Duration::from_secs(3),
            Self::High => Duration::from_secs(1),
        }
    }

    /// How often the open window redraws when nothing is scanning.
    #[must_use]
    pub const fn repaint_interval(self) -> Duration {
        match self {
            Self::Low => Duration::from_secs(2),
            Self::Balanced => Duration::from_secs(1),
            Self::High => Duration::from_millis(200),
        }
    }

    /// Project folders measured at once.
    #[must_use]
    pub const fn measure_batch(self) -> usize {
        match self {
            Self::Low | Self::Balanced => 1,
            Self::High => 8,
        }
    }

    /// Low and Balanced walk project folders only on the Projects screen.
    #[must_use]
    pub const fn measures_on_projects_only(self) -> bool {
        !matches!(self, Self::High)
    }

    /// One line under the Settings control.
    #[must_use]
    pub const fn summary(self) -> &'static str {
        match self {
            Self::Low => {
                "Samples every 8 seconds. Project folders are measured one at a time, and only while Projects is open."
            }
            Self::Balanced => {
                "Samples every 3 seconds. Project folders are measured one at a time, and only while Projects is open."
            }
            Self::High => {
                "Samples every second and redraws quickly. Project folders are measured in batches on any screen."
            }
        }
    }
}

/// User-tunable GUI preferences.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Prefs {
    /// Theme.
    pub theme: ThemeMode,
    /// `egui` pixels-per-point. `1.0` is the default size.
    pub ui_scale: f32,
    /// Close hides to the tray instead of quitting.
    pub tray_enabled: bool,
    /// CPU and disk-walk cap. Missing in older files, so it defaults.
    #[serde(default)]
    pub power: PowerMode,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Auto,
            ui_scale: 1.0,
            tray_enabled: true,
            power: PowerMode::Balanced,
        }
    }
}

impl Prefs {
    /// Clamp scale to a supported range.
    pub fn sanitize(&mut self) {
        if !self.ui_scale.is_finite() {
            self.ui_scale = 1.0;
        }
        self.ui_scale = self.ui_scale.clamp(0.8, 1.6);
        self.ui_scale = (self.ui_scale * 20.0).round() / 20.0;
    }

    /// Load JSON. Missing or invalid files become defaults.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut prefs: Prefs = serde_json::from_str(&text).unwrap_or_default();
        prefs.sanitize();
        prefs
    }

    /// Write JSON, creating parent directories.
    pub fn save(&self, path: &Path) {
        let mut prefs = self.clone();
        prefs.sanitize();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(&prefs) {
            let _ = fs::write(path, text);
        }
    }
}

/// Supported UI scale choices.
pub const SCALE_CHOICES: &[(&str, f32)] = &[
    ("Small", 0.85),
    ("Default", 1.0),
    ("Large", 1.15),
    ("Larger", 1.3),
    ("Huge", 1.5),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_json() {
        let root = std::env::temp_dir().join(format!("sweeploom-prefs-{}", std::process::id()));
        let _ = fs::create_dir_all(&root);
        let path = root.join("prefs.json");
        let prefs = Prefs {
            theme: ThemeMode::Light,
            ui_scale: 1.15,
            tray_enabled: false,
            power: PowerMode::Low,
        };
        prefs.save(&path);
        let loaded = Prefs::load(&path);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(loaded.theme, ThemeMode::Light);
        assert!((loaded.ui_scale - 1.15).abs() < f32::EPSILON);
        assert!(!loaded.tray_enabled);
        assert_eq!(loaded.power, PowerMode::Low);
    }

    #[test]
    fn missing_power_keeps_theme_and_defaults_to_balanced() {
        let json = r#"{"theme":"light","ui_scale":1.3,"tray_enabled":false}"#;
        let prefs: Prefs = serde_json::from_str(json).unwrap();
        assert_eq!(prefs.theme, ThemeMode::Light);
        assert!(!prefs.tray_enabled);
        assert_eq!(prefs.power, PowerMode::Balanced);
    }

    #[test]
    fn unknown_power_does_not_reset_prefs() {
        let json = r#"{"theme":"dark","ui_scale":1.0,"tray_enabled":true,"power":"turbo"}"#;
        let prefs: Prefs = serde_json::from_str(json).unwrap();
        assert_eq!(prefs.theme, ThemeMode::Dark);
        assert!(prefs.tray_enabled);
        assert_eq!(prefs.power, PowerMode::Balanced);
    }

    #[test]
    fn cyberpunk_round_trips_without_resetting_power() {
        let json = r#"{"theme":"cyberpunk","ui_scale":1.0,"tray_enabled":true,"power":"low"}"#;
        let prefs: Prefs = serde_json::from_str(json).unwrap();
        assert_eq!(prefs.theme, ThemeMode::Cyberpunk);
        assert_eq!(prefs.theme.label(), "Cyberpunk");
        assert_eq!(prefs.power, PowerMode::Low);
    }

    #[test]
    fn power_modes_cap_sampling_repaints_and_folder_walks() {
        assert_eq!(PowerMode::Low.sample_interval(), Duration::from_secs(8));
        assert_eq!(PowerMode::Low.repaint_interval(), Duration::from_secs(2));
        assert_eq!(PowerMode::Low.measure_batch(), 1);
        assert!(PowerMode::Low.measures_on_projects_only());
        assert_eq!(
            PowerMode::Balanced.sample_interval(),
            Duration::from_secs(3)
        );
        assert_eq!(
            PowerMode::Balanced.repaint_interval(),
            Duration::from_secs(1)
        );
        assert_eq!(PowerMode::Balanced.measure_batch(), 1);
        assert!(PowerMode::Balanced.measures_on_projects_only());
        assert_eq!(PowerMode::High.sample_interval(), Duration::from_secs(1));
        assert_eq!(
            PowerMode::High.repaint_interval(),
            Duration::from_millis(200)
        );
        assert_eq!(PowerMode::High.measure_batch(), 8);
        assert!(!PowerMode::High.measures_on_projects_only());
    }
}
