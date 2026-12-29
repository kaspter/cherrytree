//! Theme style-scheme loading (`styles/*.xml`, GtkSourceView format).
//!
//! Upstream enumerates schemes through `GtkSourceStyleSchemeManager`
//! (`ct_pref_dlg_theme.cc:194-202`); the shipped schemes live in
//! `out/oracle-src/styles/*.xml` and are copied verbatim into
//! `crates/ct-ui/assets/themes/`. Each scheme declares a `style-scheme` root
//! with `id`, `_name` (some legacy files use `name`, e.g. `kate.xml`),
//! optional `<author>` / `<_description>`, and `<style>` entries keyed by
//! style name with `foreground`/`background`/`bold`/`italic`/`underline`.
//!
//! T4.1 parses the scheme metadata and key colors, resolves a small shell
//! background/foreground pair, and keeps the full entry table for the editor
//! rendering layer (T4.3). Missing files and malformed XML are reported as
//! [`ThemeError`]; they never panic.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Failure to load or parse a theme scheme.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ThemeError {
    /// XML is well-formed but the root `style-scheme` is missing or lacks an id.
    #[error("theme scheme invalid: {0}")]
    Invalid(String),

    /// XML parsing failed (quick-xml error message, cloned).
    #[error("theme xml parse error: {0}")]
    Xml(String),

    /// A theme file could not be read from disk.
    #[error("theme io error at {path:?}: {message}")]
    Io { path: PathBuf, message: String },
}

impl From<quick_xml::Error> for ThemeError {
    fn from(value: quick_xml::Error) -> Self {
        Self::Xml(value.to_string())
    }
}

/// An RGB color (`#rrggbb`/`#rgb`/named color); alpha is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    /// Default shell background (upstream `tt_def_bg`, `ct_config.h`).
    pub const DEFAULT_BG: Color = Color {
        r: 0xe0,
        g: 0xe0,
        b: 0xe0,
    };
    /// Default shell foreground (upstream `tt_def_fg`).
    pub const DEFAULT_FG: Color = Color {
        r: 0x0b,
        g: 0x0c,
        b: 0x0c,
    };

    /// Parse a GTK/Pango color: hex `#rgb`, `#rrggbb`, `#rrggbbaa`,
    /// 48-bit `#rrrrggggbbbb`, or a small fixed set of named colors.
    /// Unknown named colors return `None` (caller falls back to default).
    pub fn parse(raw: &str) -> Option<Color> {
        let s = raw.trim().to_ascii_lowercase();
        if s.is_empty() {
            return None;
        }
        if let Some(hex) = s.strip_prefix('#') {
            return parse_hex(hex);
        }
        named_color(&s)
    }

    /// Serialize as `#rrggbb`.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

fn parse_hex(hex: &str) -> Option<Color> {
    let digits: Vec<u8> = hex
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<Vec<_>>>()?;
    match digits.len() {
        3 => Some(Color {
            r: digits[0] * 17,
            g: digits[1] * 17,
            b: digits[2] * 17,
        }),
        6 => Some(Color {
            r: digits[0] * 16 + digits[1],
            g: digits[2] * 16 + digits[3],
            b: digits[4] * 16 + digits[5],
        }),
        8 => Some(Color {
            r: digits[0] * 16 + digits[1],
            g: digits[2] * 16 + digits[3],
            b: digits[4] * 16 + digits[5],
        }),
        // 48-bit color: each channel occupies four hex digits; keep the high byte.
        12 => Some(Color {
            r: digits[0] * 16 + digits[1],
            g: digits[4] * 16 + digits[5],
            b: digits[8] * 16 + digits[9],
        }),
        _ => None,
    }
}

fn named_color(name: &str) -> Option<Color> {
    let map: HashMap<&str, Color> = HashMap::from([
        ("black", Color { r: 0, g: 0, b: 0 }),
        (
            "white",
            Color {
                r: 0xff,
                g: 0xff,
                b: 0xff,
            },
        ),
        (
            "grey",
            Color {
                r: 0x80,
                g: 0x80,
                b: 0x80,
            },
        ),
        (
            "gray",
            Color {
                r: 0x80,
                g: 0x80,
                b: 0x80,
            },
        ),
        (
            "light_grey",
            Color {
                r: 0xc0,
                g: 0xc0,
                b: 0xc0,
            },
        ),
        (
            "light_gray",
            Color {
                r: 0xc0,
                g: 0xc0,
                b: 0xc0,
            },
        ),
        (
            "dark_grey",
            Color {
                r: 0x40,
                g: 0x40,
                b: 0x40,
            },
        ),
        (
            "dark_gray",
            Color {
                r: 0x40,
                g: 0x40,
                b: 0x40,
            },
        ),
        (
            "red",
            Color {
                r: 0xff,
                g: 0,
                b: 0,
            },
        ),
        (
            "green",
            Color {
                r: 0,
                g: 0x80,
                b: 0,
            },
        ),
        (
            "blue",
            Color {
                r: 0,
                g: 0,
                b: 0xff,
            },
        ),
        (
            "sky_blue",
            Color {
                r: 0x87,
                g: 0xce,
                b: 0xeb,
            },
        ),
        (
            "steelblue3",
            Color {
                r: 0x46,
                g: 0x82,
                b: 0xb4,
            },
        ),
    ]);
    map.get(name).copied()
}

/// One `<style>` entry in a scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleEntry {
    /// Style name, e.g. `def:keyword`, `current-line`, `text`.
    pub name: String,
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

/// A parsed GtkSourceView style scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeScheme {
    /// Scheme id, e.g. `cobalt-darkened`.
    pub id: String,
    /// Display name (`_name` or legacy `name`).
    pub name: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub styles: Vec<StyleEntry>,
}

impl ThemeScheme {
    /// Look up a style entry by exact name.
    pub fn style(&self, name: &str) -> Option<&StyleEntry> {
        self.styles.iter().find(|s| s.name == name)
    }

    /// Resolve the shell background/foreground pair for this scheme.
    ///
    /// Resolution order (T4.1 heuristic; final editor mapping lands in T4.3):
    /// background: `text` → `current-line` → `current-line-number` →
    /// `line-numbers` → default. Foreground: `text` → `def:identifier` →
    /// `def:keyword` → default.
    pub fn shell_colors(&self) -> ShellColors {
        let background = [
            ("text", false),
            ("current-line", false),
            ("current-line-number", false),
            ("line-numbers", false),
        ]
        .iter()
        .find_map(|(name, _)| self.style(name).and_then(|s| s.background))
        .unwrap_or(Color::DEFAULT_BG);

        let foreground = ["text", "def:identifier", "def:keyword"]
            .iter()
            .find_map(|name| self.style(name).and_then(|s| s.foreground))
            .unwrap_or(Color::DEFAULT_FG);

        ShellColors {
            background,
            foreground,
        }
    }
}

/// Shell-facing color pair derived from a scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellColors {
    pub background: Color,
    pub foreground: Color,
}

impl Default for ShellColors {
    fn default() -> Self {
        ShellColors {
            background: Color::DEFAULT_BG,
            foreground: Color::DEFAULT_FG,
        }
    }
}

/// Upstream tree-explorer color tokens (`ttDefFg` / `ttDefBg` / `ttSelFg` /
/// `ttSelBg` plus the user-style cursor / current-line / line-number tokens).
///
/// Transcribed from `themes-css.md` §2 and upstream `ct_const.h:111-133`,
/// `ct_config.h:228-231`. `None` marks tokens upstream leaves unset for a
/// given palette (the `—` entries in the spec table); the renderer falls
/// back to the scheme default rather than inventing a color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TreeExplorerColors {
    pub foreground: Color,
    pub background: Color,
    pub selection_foreground: Color,
    pub selection_background: Color,
    pub cursor: Option<Color>,
    pub current_line: Option<Color>,
    pub line_numbers_foreground: Option<Color>,
    pub line_numbers_background: Option<Color>,
}

/// Built-in tree-explorer palettes shipped upstream: the light and dark
/// defaults plus the two editable user styles (`NUM_USER_STYLES = 2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreePalette {
    /// `STYLE_SCHEME_LIGHT = "classic"` (`ct_const.h` light defaults).
    Light,
    /// `STYLE_SCHEME_DARK = "cobalt"` (`ct_const.h` dark defaults).
    Dark,
    /// User style 1 (`user-1`).
    UserStyle1,
    /// User style 2 (`user-2`).
    UserStyle2,
}

impl TreePalette {
    /// Resolve the fixed upstream default palette for this variant.
    ///
    /// Values match `ct_const.h:113-131` and `themes-css.md` §2 exactly;
    /// user-configured overrides live in the shell config layer, not here.
    pub const fn colors(self) -> TreeExplorerColors {
        match self {
            Self::Light => TreeExplorerColors {
                foreground: Color {
                    r: 0x0b,
                    g: 0x0c,
                    b: 0x0c,
                },
                background: Color {
                    r: 0xe0,
                    g: 0xe0,
                    b: 0xe0,
                },
                selection_foreground: Color {
                    r: 0xe0,
                    g: 0xe0,
                    b: 0xe0,
                },
                selection_background: Color {
                    r: 0x52,
                    g: 0x94,
                    b: 0xe2,
                },
                cursor: None,
                current_line: None,
                line_numbers_foreground: None,
                line_numbers_background: None,
            },
            Self::Dark => TreeExplorerColors {
                foreground: Color {
                    r: 0xff,
                    g: 0xff,
                    b: 0xff,
                },
                background: Color {
                    r: 0x00,
                    g: 0x1b,
                    b: 0x33,
                },
                selection_foreground: Color {
                    r: 0x00,
                    g: 0x1b,
                    b: 0x33,
                },
                selection_background: Color {
                    r: 0x52,
                    g: 0x94,
                    b: 0xe2,
                },
                cursor: None,
                current_line: None,
                line_numbers_foreground: None,
                line_numbers_background: None,
            },
            Self::UserStyle1 => TreeExplorerColors {
                foreground: Color {
                    r: 0xff,
                    g: 0xff,
                    b: 0xff,
                },
                background: Color {
                    r: 0x00,
                    g: 0x00,
                    b: 0x00,
                },
                selection_foreground: Color {
                    r: 0xff,
                    g: 0xff,
                    b: 0xff,
                },
                selection_background: Color {
                    r: 0x00,
                    g: 0x88,
                    b: 0xff,
                },
                cursor: Some(Color {
                    r: 0xff,
                    g: 0xff,
                    b: 0xff,
                }),
                current_line: Some(Color {
                    r: 0x00,
                    g: 0x3b,
                    b: 0x70,
                }),
                line_numbers_foreground: Some(Color {
                    r: 0x77,
                    g: 0x77,
                    b: 0x77,
                }),
                line_numbers_background: Some(Color {
                    r: 0x00,
                    g: 0x0d,
                    b: 0x1a,
                }),
            },
            Self::UserStyle2 => TreeExplorerColors {
                foreground: Color {
                    r: 0x00,
                    g: 0x00,
                    b: 0x00,
                },
                background: Color {
                    r: 0xff,
                    g: 0xff,
                    b: 0xff,
                },
                selection_foreground: Color {
                    r: 0xff,
                    g: 0xff,
                    b: 0xff,
                },
                selection_background: Color {
                    r: 0x43,
                    g: 0xac,
                    b: 0xe8,
                },
                cursor: Some(Color {
                    r: 0x00,
                    g: 0x00,
                    b: 0x00,
                }),
                current_line: Some(Color {
                    r: 0xee,
                    g: 0xf6,
                    b: 0xff,
                }),
                line_numbers_foreground: Some(Color {
                    r: 0x00,
                    g: 0x00,
                    b: 0x00,
                }),
                line_numbers_background: Some(Color {
                    r: 0xd6,
                    g: 0xd2,
                    b: 0xd0,
                }),
            },
        }
    }
}

/// Default style-scheme id for the Rich Text view (`ct_config.h:116`).
pub const DEFAULT_SCHEME_RICH_TEXT: &str = "user-1";
/// Default style-scheme id for the Plain Text view (`ct_config.h:117`).
pub const DEFAULT_SCHEME_PLAIN_TEXT: &str = "user-1";
/// Default style-scheme id for the Table view (`ct_config.h:118`).
pub const DEFAULT_SCHEME_TABLE: &str = "user-2";
/// Default style-scheme id for the CodeBox view (`ct_config.h:119`).
pub const DEFAULT_SCHEME_CODEBOX: &str = "cobalt-darkened";

fn attr_value(start: &BytesStart<'_>, local: &str) -> Option<String> {
    for attr in start.attributes().filter_map(|a| a.ok()) {
        if attr.key.into_inner() == local {
            return Some(attr.value.as_ref().to_string());
        }
    }
    None
}

fn parse_style_entry(start: &BytesStart<'_>) -> StyleEntry {
    let mut name = String::new();
    let mut foreground: Option<Color> = None;
    let mut background: Option<Color> = None;
    let mut bold = false;
    let mut italic = false;
    let mut underline = false;

    for attr in start.attributes().filter_map(|a| a.ok()) {
        let key = attr.key.into_inner();
        let value = attr.value.as_ref();
        match key {
            "name" => name = value.to_string(),
            "foreground" => foreground = Color::parse(value),
            "background" => background = Color::parse(value),
            "bold" => bold = value == "true",
            "italic" => italic = value == "true",
            "underline" => underline = value == "true",
            _ => {}
        }
    }

    StyleEntry {
        name,
        foreground,
        background,
        bold,
        italic,
        underline,
    }
}

/// Parse a scheme XML document from bytes.
pub fn parse_scheme(xml: &str) -> Result<ThemeScheme, ThemeError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    reader.config_mut().expand_empty_elements = true;

    let mut scheme: Option<ThemeScheme> = None;
    let mut styles: Vec<StyleEntry> = Vec::new();
    let mut text_target: Option<&mut String> = None;
    let mut author: Option<String> = None;
    let mut description: Option<String> = None;

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(start) => match start.name().into_inner() {
                "style-scheme" => {
                    let id = attr_value(&start, "id")
                        .ok_or_else(|| ThemeError::Invalid("style-scheme missing id".to_string()))?
                        .to_string();
                    let name = attr_value(&start, "_name")
                        .or_else(|| attr_value(&start, "name"))
                        .ok_or_else(|| {
                            ThemeError::Invalid("style-scheme missing _name".to_string())
                        })?
                        .to_string();
                    scheme = Some(ThemeScheme {
                        id,
                        name,
                        author: None,
                        description: None,
                        styles: Vec::new(),
                    });
                }
                "author" => text_target = Some(author.insert(String::new())),
                "_description" => text_target = Some(description.insert(String::new())),
                "style" => styles.push(parse_style_entry(&start)),
                _ => {}
            },
            Event::Empty(start) => {
                if start.name().into_inner() == "style" {
                    styles.push(parse_style_entry(&start));
                }
            }
            Event::Text(text) => {
                if let Some(target) = text_target.as_mut() {
                    let content = text.into_inner();
                    target.push_str(content.trim());
                }
            }
            Event::End(end) => {
                if matches!(end.name().into_inner(), "author" | "_description") {
                    text_target = None;
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    let mut scheme = scheme
        .ok_or_else(|| ThemeError::Invalid("document has no style-scheme root".to_string()))?;
    scheme.styles = styles;
    scheme.author = author;
    scheme.description = description;
    Ok(scheme)
}

/// Registry of available schemes (built-in embedded plus optional on-disk).
#[derive(Debug, Clone, Default)]
pub struct ThemeRegistry {
    schemes: Vec<ThemeScheme>,
}

impl ThemeRegistry {
    /// Load the schemes embedded in the crate assets.
    pub fn builtin() -> Result<Self, ThemeError> {
        let mut registry = Self::default();
        for (file, xml) in EMBEDDED_THEMES {
            let scheme =
                parse_scheme(xml).map_err(|e| ThemeError::Invalid(format!("{file}: {e}")))?;
            registry.schemes.push(scheme);
        }
        Ok(registry)
    }

    /// Load every `*.xml` scheme from a directory (non-recursive).
    pub fn from_dir(dir: &Path) -> Result<Self, ThemeError> {
        let mut registry = Self::default();
        let entries = std::fs::read_dir(dir).map_err(|e| ThemeError::Io {
            path: dir.to_path_buf(),
            message: e.to_string(),
        })?;
        for entry in entries {
            let entry = entry.map_err(|e| ThemeError::Io {
                path: dir.to_path_buf(),
                message: e.to_string(),
            })?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("xml") {
                continue;
            }
            let xml = std::fs::read_to_string(&path).map_err(|e| ThemeError::Io {
                path: path.clone(),
                message: e.to_string(),
            })?;
            let scheme = parse_scheme(&xml)
                .map_err(|e| ThemeError::Invalid(format!("{}: {e}", path.display())))?;
            registry.schemes.push(scheme);
        }
        Ok(registry)
    }

    /// All schemes, load order.
    pub fn schemes(&self) -> &[ThemeScheme] {
        &self.schemes
    }

    /// Scheme ids in load order.
    pub fn ids(&self) -> Vec<&str> {
        self.schemes.iter().map(|s| s.id.as_str()).collect()
    }

    /// Look up a scheme by id.
    pub fn get(&self, id: &str) -> Option<&ThemeScheme> {
        self.schemes.iter().find(|s| s.id == id)
    }

    /// Resolve the shell colors for a scheme id; `UnknownTheme`-style error is
    /// returned by the shell layer, here missing ids fall back to defaults.
    pub fn shell_colors(&self, id: &str) -> ShellColors {
        self.get(id)
            .map(ThemeScheme::shell_colors)
            .unwrap_or_default()
    }
}

/// Embedded scheme assets (copied verbatim from `out/oracle-src/styles/`).
const EMBEDDED_THEMES: [(&str, &str); 12] = [
    ("Amy.xml", include_str!("../assets/themes/Amy.xml")),
    ("classic.xml", include_str!("../assets/themes/classic.xml")),
    (
        "cobalt-darkened.xml",
        include_str!("../assets/themes/cobalt-darkened.xml"),
    ),
    ("cobalt.xml", include_str!("../assets/themes/cobalt.xml")),
    (
        "gruvbox-dark.xml",
        include_str!("../assets/themes/gruvbox-dark.xml"),
    ),
    (
        "gruvbox-light.xml",
        include_str!("../assets/themes/gruvbox-light.xml"),
    ),
    ("kate.xml", include_str!("../assets/themes/kate.xml")),
    (
        "oblivion.xml",
        include_str!("../assets/themes/oblivion.xml"),
    ),
    (
        "solarized-dark.xml",
        include_str!("../assets/themes/solarized-dark.xml"),
    ),
    (
        "solarized-light.xml",
        include_str!("../assets/themes/solarized-light.xml"),
    ),
    ("tango.xml", include_str!("../assets/themes/tango.xml")),
    ("xed.xml", include_str!("../assets/themes/xed.xml")),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colors() {
        assert_eq!(
            Color::parse("#0b0c0c"),
            Some(Color {
                r: 0x0b,
                g: 0x0c,
                b: 0x0c
            })
        );
        assert_eq!(
            Color::parse("#abc"),
            Some(Color {
                r: 0xaa,
                g: 0xbb,
                b: 0xcc
            })
        );
        assert_eq!(
            Color::parse("#11223344"),
            Some(Color {
                r: 0x11,
                g: 0x22,
                b: 0x33
            })
        );
        assert_eq!(Color::parse("not-a-color"), None);
        assert_eq!(Color::parse(""), None);
    }

    #[test]
    fn builtin_registry_loads_all_schemes() {
        let registry = ThemeRegistry::builtin().unwrap();
        assert_eq!(registry.schemes().len(), 12);
        for scheme in registry.schemes() {
            assert!(!scheme.id.is_empty(), "scheme missing id");
            assert!(!scheme.name.is_empty(), "scheme missing name");
            assert!(
                !scheme.styles.is_empty(),
                "scheme {} has no styles",
                scheme.id
            );
        }
    }

    #[test]
    fn kate_legacy_name_attribute_is_accepted() {
        let registry = ThemeRegistry::builtin().unwrap();
        let kate = registry.get("kate").expect("kate scheme embedded");
        assert_eq!(kate.name, "Kate");
    }

    #[test]
    fn unknown_theme_id_falls_back_to_defaults() {
        let registry = ThemeRegistry::builtin().unwrap();
        let colors = registry.shell_colors("does-not-exist");
        assert_eq!(colors.background, Color::DEFAULT_BG);
        assert_eq!(colors.foreground, Color::DEFAULT_FG);
    }

    #[test]
    fn malformed_xml_is_reported_not_panicked() {
        let err = parse_scheme("<?xml version=\"1.0\"?><style-scheme>").unwrap_err();
        assert!(matches!(err, ThemeError::Invalid(_) | ThemeError::Xml(_)));
    }

    #[test]
    fn bad_scheme_missing_id_errors() {
        let err = parse_scheme("<style-scheme name=\"X\"></style-scheme>").unwrap_err();
        assert!(matches!(err, ThemeError::Invalid(_)));
    }
}
