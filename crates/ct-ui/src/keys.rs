//! Accelerator (key binding) parsing and normalization.
//!
//! Upstream builds GTK accelerator strings such as `<control>o`,
//! `<shift><alt>i`, `F7`, `comma`, `parenleft` (see `ct_menu_actions.cc`,
//! constants `KB_CONTROL`/`KB_SHIFT`/`KB_ALT`/`KB_META` in `ct_menu.h:94-97`).
//! This module parses those strings into a normalized [`KeyBinding`] that can
//! be matched without a display server, renders a portable display label,
//! and detects duplicate bindings.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Failure to parse an accelerator string.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("could not parse accelerator {raw:?}: {message}")]
pub struct KeyParseError {
    /// Raw accelerator string that failed to parse.
    pub raw: String,
    /// Diagnostic message.
    pub message: String,
}

fn parse_error(raw: &str, message: impl Into<String>) -> KeyParseError {
    KeyParseError {
        raw: raw.to_string(),
        message: message.into(),
    }
}

/// Modifier set carried by an accelerator.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

/// A normalized keyboard accelerator.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyBinding {
    pub modifiers: Modifiers,
    /// Lower-cased, trimmed key name (letters, function keys, `comma`,
    /// `greater`, `less`, `parenleft`, `parenright`, arrows, `tab`).
    pub key: String,
}

impl KeyBinding {
    /// Parse a GTK-style accelerator string.
    ///
    /// Returns [`KeyParseError`] on an empty string, an unclosed `<...>`
    /// modifier block, an unknown modifier name, or a missing key.
    pub fn parse(raw: &str) -> Result<Self, KeyParseError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(parse_error(raw, "empty accelerator"));
        }

        let mut modifiers = Modifiers::default();
        let mut key_parts: Vec<String> = Vec::new();

        let bytes = trimmed.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'<' {
                let end = trimmed[i + 1..]
                    .find('>')
                    .ok_or_else(|| parse_error(raw, "unclosed modifier block '<...>'"))?;
                let modifier = &trimmed[i + 1..i + 1 + end];
                match modifier.trim().to_ascii_lowercase().as_str() {
                    "control" | "ctrl" => modifiers.control = true,
                    "shift" => modifiers.shift = true,
                    "alt" => modifiers.alt = true,
                    "meta" => modifiers.meta = true,
                    // Super/Hyper/ModeShift are accepted and ignored at T4.1;
                    // they are reserved for later window-manager mapping.
                    "super" | "hyper" | "mode-shift" | "mod1" | "mod2" | "mod3" | "mod4"
                    | "mod5" => {}
                    other => {
                        return Err(parse_error(raw, format!("unknown modifier '<{other}>'")));
                    }
                }
                i = i + 1 + end + 1;
            } else {
                // Accumulate the remainder (the key name).
                key_parts.push(trimmed[i..].to_string());
                break;
            }
        }

        let key_raw = key_parts.concat();
        if key_raw.trim().is_empty() {
            return Err(parse_error(raw, "accelerator has no key"));
        }
        let key = normalize_key_name(&key_raw);

        Ok(Self { modifiers, key })
    }

    /// Stable hash used by the command registry for conflict detection.
    pub fn normalized_hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }

    /// Build a binding from already-normalized components.
    ///
    /// The key name is normalized exactly like [`Self::parse`] (GTK keysym
    /// names, see [`normalize_key_name`]); the shell maps a GPUI
    /// [`Keystroke`](gpui_kit::Keystroke) into this constructor.
    pub fn from_parts(
        control: bool,
        shift: bool,
        alt: bool,
        meta: bool,
        key: impl Into<String>,
    ) -> Self {
        Self {
            modifiers: Modifiers {
                control,
                shift,
                alt,
                meta,
            },
            key: normalize_key_name(&key.into()),
        }
    }

    /// Portable display label, e.g. `Ctrl+Shift+O`, `F7`, `Alt+Left`.
    pub fn display(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.modifiers.control {
            parts.push("Ctrl".to_string());
        }
        if self.modifiers.shift {
            parts.push("Shift".to_string());
        }
        if self.modifiers.alt {
            parts.push("Alt".to_string());
        }
        if self.modifiers.meta {
            parts.push("Meta".to_string());
        }

        let key_label = match self.key.as_str() {
            "comma" => ",".to_string(),
            "greater" => ">".to_string(),
            "less" => "<".to_string(),
            "parenleft" => "(".to_string(),
            "parenright" => ")".to_string(),
            "up" => "Up".to_string(),
            "down" => "Down".to_string(),
            "left" => "Left".to_string(),
            "right" => "Right".to_string(),
            "tab" => "Tab".to_string(),
            other => {
                if let Some(letter) = other.chars().next()
                    && other.len() == 1
                    && letter.is_ascii_alphabetic()
                {
                    return format!("{}+{}", parts.join("+"), letter.to_ascii_uppercase());
                }
                other.to_string()
            }
        };
        parts.push(key_label);
        parts.join("+")
    }
}

/// Shared, cheaply cloneable accelerator string kept around for registry
/// lookups that need the original upstream label.
pub type SharedAccel = Arc<str>;

/// Normalize a raw key token onto the canonical GTK keysym name used by the
/// command registry.
///
/// Upstream accelerators are GTK strings (`<control>comma`, `<control>greater`,
/// `<control>less`, `parenleft` ...), while GPUI on Linux reports punctuation
/// by its printable character (`","`, `">"`, `"<"`, `"("` ...). Both
/// [`KeyBinding::parse`] and [`KeyBinding::from_parts`] funnel through this
/// helper so a real keyboard `Ctrl+,` resolves to the registered
/// `table_row_add` accelerator instead of falling through as unbound.
fn normalize_key_name(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    let mapped = match trimmed.as_str() {
        "," => "comma",
        "." => "period",
        "<" => "less",
        ">" => "greater",
        "/" => "slash",
        "?" => "question",
        ";" => "semicolon",
        ":" => "colon",
        "'" => "apostrophe",
        "\"" => "quotedbl",
        "[" => "bracketleft",
        "{" => "braceleft",
        "]" => "bracketright",
        "}" => "braceright",
        "\\" => "backslash",
        "|" => "bar",
        "`" => "grave",
        "~" => "asciitilde",
        "-" => "minus",
        "_" => "underscore",
        "=" => "equal",
        "+" => "plus",
        "(" => "parenleft",
        ")" => "parenright",
        "!" => "exclam",
        "@" => "at",
        "#" => "numbersign",
        "$" => "dollar",
        "%" => "percent",
        "^" => "asciicircum",
        "&" => "ampersand",
        "*" => "asterisk",
        other => return other.to_string(),
    };
    mapped.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_control_letter() {
        let binding = KeyBinding::parse("<control>o").unwrap();
        assert!(binding.modifiers.control);
        assert!(!binding.modifiers.shift);
        assert_eq!(binding.key, "o");
        assert_eq!(binding.display(), "Ctrl+O");
    }

    #[test]
    fn parses_chained_modifiers() {
        let binding = KeyBinding::parse("<shift><alt>i").unwrap();
        assert!(binding.modifiers.shift && binding.modifiers.alt);
        assert_eq!(binding.key, "i");
        assert_eq!(binding.display(), "Shift+Alt+I");
    }

    #[test]
    fn parses_function_and_named_keys() {
        for (raw, key) in [
            ("F7", "f7"),
            ("F1", "f1"),
            ("F12", "f12"),
            ("comma", "comma"),
            ("greater", "greater"),
            ("parenleft", "parenleft"),
            ("Up", "up"),
            ("Tab", "tab"),
        ] {
            let binding = KeyBinding::parse(raw).unwrap();
            assert_eq!(binding.key, key, "{raw}");
        }
    }

    #[test]
    fn rejects_bad_accelerators() {
        assert!(KeyBinding::parse("").is_err());
        assert!(KeyBinding::parse("<control>").is_err());
        assert!(KeyBinding::parse("<bogus>x").is_err());
        assert!(KeyBinding::parse("<control><shift>").is_err());
    }

    #[test]
    fn punctuation_matches_gtk_keysym_names() {
        for (char_key, gtk_name) in [
            (",", "comma"),
            (">", "greater"),
            ("<", "less"),
            ("(", "parenleft"),
            (")", "parenright"),
        ] {
            let from_gpui = KeyBinding::from_parts(true, false, false, false, char_key);
            let from_registry = KeyBinding::parse(&format!("<control>{gtk_name}")).unwrap();
            assert_eq!(from_gpui, from_registry, "{char_key} -> {gtk_name}");
        }
        // The GTK spelling also normalizes when written as a raw accelerator.
        assert_eq!(
            KeyBinding::parse("<control>,").unwrap(),
            KeyBinding::parse("<control>comma").unwrap()
        );
        // Display keeps the human label for the registry spelling.
        assert_eq!(
            KeyBinding::parse("<control>comma").unwrap().display(),
            "Ctrl+,"
        );
    }

    #[test]
    fn bindings_normalize_equal() {
        let a = KeyBinding::parse("<Control><Shift>S").unwrap();
        let b = KeyBinding::parse("<control><shift>s").unwrap();
        assert_eq!(a, b);
        assert_eq!(a.normalized_hash(), b.normalized_hash());
    }
}
