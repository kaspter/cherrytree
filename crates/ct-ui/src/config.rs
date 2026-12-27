//! Shell-facing configuration loaded from `config.cfg`.
//!
//! T2.6 owns the GKeyFile parser and typed accessors (`ct-storage::config`).
//! This module reads only the keys the shell needs at boot, aligned with
//! `docs/rust/spec/config-keys.md` §3: window geometry, visibility flags,
//! font descriptions, active style-scheme id, and the tree text colors.
//!
//! Missing file → upstream defaults; a missing or illegal value keeps the
//! Linux GA default (upstream `_populate_*` keeps the member default on
//! `KeyFileError`). The shell never writes the user config in T4.1.

use crate::error::UiError;
use crate::theme::Color;
use ct_storage::config::{ConfigError, ConfigFile};
use std::path::Path;

/// Window geometry persisted in `[state]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        // Upstream defaults: win_position_x/y=10, win_size_w=963, win_size_h=630
        // (config-keys §3.1), win_is_maximized=false.
        Self {
            x: 10,
            y: 10,
            width: 963,
            height: 630,
            maximized: false,
        }
    }
}

/// Visibility toggles persisted in `[state]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visibility {
    pub menubar: bool,
    pub toolbar: bool,
    pub statusbar: bool,
    pub tree: bool,
    pub tree_lines: bool,
    pub terminal: bool,
}

impl Default for Visibility {
    fn default() -> Self {
        Self {
            menubar: true,
            toolbar: true,
            statusbar: true,
            tree: true,
            tree_lines: false,
            terminal: false,
        }
    }
}

/// Pango font descriptions from `[fonts]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fonts {
    pub rich_text: String,
    pub plain_text: String,
    pub tree: String,
    pub code: String,
    pub terminal: String,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            rich_text: "Sans 11".to_string(),
            plain_text: "Sans 11".to_string(),
            tree: "Sans 10".to_string(),
            code: "Monospace 11".to_string(),
            terminal: "Monospace 10".to_string(),
        }
    }
}

/// Shell configuration resolved at startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiConfig {
    pub geometry: WindowGeometry,
    pub visibility: Visibility,
    pub fonts: Fonts,
    /// Active style-scheme id (`[editor] rt_style_scheme`).
    pub theme_id: String,
    /// Explicit tree foreground/override colors (`[colors] tt_def_fg/tt_def_bg`).
    pub fallback_fg: Option<Color>,
    pub fallback_bg: Option<Color>,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            geometry: WindowGeometry::default(),
            visibility: Visibility::default(),
            fonts: Fonts::default(),
            theme_id: "user-1".to_string(),
            fallback_fg: Some(Color::DEFAULT_FG),
            fallback_bg: Some(Color::DEFAULT_BG),
        }
    }
}

impl UiConfig {
    /// Build defaults without touching disk.
    pub fn defaults() -> Self {
        Self::default()
    }

    /// Load from an explicit config path.
    ///
    /// A missing file resolves to defaults (matching upstream load behavior,
    /// config-keys §5). A read/parse failure is returned as [`UiError::Config`].
    pub fn load(path: Option<&Path>) -> Result<Self, UiError> {
        let Some(path) = path else {
            return Ok(Self::default());
        };
        let file = ConfigFile::load(path).map_err(|source| UiError::Config {
            path: Some(path.to_path_buf()),
            source,
        })?;
        Ok(Self::from_file(&file))
    }

    /// Parse from an in-memory `config.cfg` document (tests / headless entry).
    pub fn parse_str(input: &str) -> Result<Self, UiError> {
        let file = ConfigFile::parse_str(input)
            .map_err(|source| UiError::Config { path: None, source })?;
        Ok(Self::from_file(&file))
    }

    fn from_file(file: &ConfigFile) -> Self {
        let raw = file.raw();

        let geometry = WindowGeometry {
            x: i32_or(raw, "state", "win_position_x", 10),
            y: i32_or(raw, "state", "win_position_y", 10),
            width: i32_or(raw, "state", "win_size_w", 963),
            height: i32_or(raw, "state", "win_size_h", 630),
            maximized: raw.get_bool_or("state", "win_is_maximized", false),
        };

        let visibility = Visibility {
            menubar: raw.get_bool_or("state", "menubar_visible", true),
            toolbar: raw.get_bool_or("state", "toolbar_visible", true),
            statusbar: raw.get_bool_or("state", "statusbar_visible", true),
            tree: raw.get_bool_or("state", "tree_visible", true),
            tree_lines: raw.get_bool_or("state", "tree_lines_visible", false),
            terminal: raw.get_bool_or("state", "vte_visible", false),
        };

        let fonts = Fonts {
            rich_text: raw
                .get_string("fonts", "rt_font")
                .map(str::to_string)
                .unwrap_or_else(|| "Sans 11".to_string()),
            plain_text: raw
                .get_string("fonts", "pt_font")
                .map(str::to_string)
                .unwrap_or_else(|| "Sans 11".to_string()),
            tree: raw
                .get_string("fonts", "tree_font")
                .map(str::to_string)
                .unwrap_or_else(|| "Sans 10".to_string()),
            code: raw
                .get_string("fonts", "code_font")
                .map(str::to_string)
                .unwrap_or_else(|| "Monospace 11".to_string()),
            terminal: raw
                .get_string("fonts", "vte_font")
                .map(str::to_string)
                .unwrap_or_else(|| "Monospace 10".to_string()),
        };

        let theme_id = raw
            .get_string("editor", "rt_style_scheme")
            .map(str::to_string)
            .unwrap_or_else(|| "user-1".to_string());

        let fallback_fg = raw.get_string("colors", "tt_def_fg").and_then(Color::parse);
        let fallback_bg = raw.get_string("colors", "tt_def_bg").and_then(Color::parse);

        Self {
            geometry,
            visibility,
            fonts,
            theme_id,
            fallback_fg,
            fallback_bg,
        }
    }
}

/// Convenience alias re-exported so shell code can match storage failures.
pub type StorageConfigError = ConfigError;

fn i32_or(raw: &ct_storage::config::KeyValueConfig, group: &str, key: &str, default: i32) -> i32 {
    raw.get_int_or(group, key, default as i64)
        .map(|value| i32::try_from(value).unwrap_or(default))
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_yields_defaults() {
        let config = UiConfig::parse_str("").unwrap();
        assert_eq!(config.geometry.width, 963);
        assert_eq!(config.geometry.height, 630);
        assert!(config.visibility.menubar);
        assert_eq!(config.theme_id, "user-1");
    }

    #[test]
    fn reads_persisted_keys() {
        let input = "\
[state]
win_position_x=24
win_position_y=18
win_size_w=1024
win_size_h=768
menubar_visible=false
tree_visible=false
[fonts]
tree_font=Sans 12
[editor]
rt_style_scheme=cobalt-darkened
[colors]
tt_def_fg=#ffffff
tt_def_bg=#101010
";
        let config = UiConfig::parse_str(input).unwrap();
        assert_eq!(config.geometry.x, 24);
        assert_eq!(config.geometry.y, 18);
        assert_eq!(config.geometry.width, 1024);
        assert_eq!(config.geometry.height, 768);
        assert!(!config.visibility.menubar);
        assert!(!config.visibility.tree);
        assert_eq!(config.fonts.tree, "Sans 12");
        assert_eq!(config.theme_id, "cobalt-darkened");
        assert_eq!(
            config.fallback_fg,
            Some(Color {
                r: 0xff,
                g: 0xff,
                b: 0xff
            })
        );
        assert_eq!(
            config.fallback_bg,
            Some(Color {
                r: 0x10,
                g: 0x10,
                b: 0x10
            })
        );
    }

    #[test]
    fn illegal_int_falls_back_to_default() {
        let input = "[state]\nwin_size_w=not-a-number\n";
        let config = UiConfig::parse_str(input).unwrap();
        assert_eq!(config.geometry.width, 963);
    }

    #[test]
    fn missing_path_yields_defaults() {
        let config = UiConfig::load(None).unwrap();
        assert_eq!(config, UiConfig::default());
    }
}
