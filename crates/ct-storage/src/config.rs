//! T2.6 GKeyFile reader/writer for CherryTree `config.cfg` and `print.cfg`.
//!
//! The frozen contract lives in `docs/rust/spec/config-keys.md`:
//!
//! - [`KeyValueConfig`] is the generic ordered key/value container that keeps
//!   unknown groups, unknown keys, comments and input order intact;
//! - [`ConfigFile`] wraps the container for typed `config.cfg` access;
//! - [`PrintConfigFile`] keeps `print.cfg` at container level only (GTK print
//!   parameter interpretation is deferred to T5.x);
//! - [`ConfigError`] covers every parse / IO / type error without panicking on
//!   untrusted input.
//!
//! The implementation is a hand-written GKeyFile-compatible parser/serializer.
//! It deliberately does not read environment variables, resolve the user home
//! directory or locate the config directory itself (that belongs to the CLI /
//! T4.1 caller); all paths are passed explicitly.

#[path = "config_keys.rs"]
pub mod config_keys;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use thiserror::Error;

/// Typed access target kind, carried by [`ConfigError::InvalidValue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// Boolean target.
    Bool,
    /// Decimal integer target.
    Int,
    /// Floating point target.
    Double,
    /// UTF-8 string target.
    String,
    /// String list target.
    StringList,
}

impl ValueKind {
    /// Human-readable kind name for error messages.
    pub fn as_str(self) -> &'static str {
        match self {
            ValueKind::Bool => "bool",
            ValueKind::Int => "int",
            ValueKind::Double => "double",
            ValueKind::String => "string",
            ValueKind::StringList => "string-list",
        }
    }
}

impl std::fmt::Display for ValueKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Errors returned while reading, writing or validating a config file.
///
/// All variants are `Clone + Send + Sync + 'static`; untrusted input is
/// reported through this type rather than panicking. `PartialEq`/`Eq` compare
/// by discriminant and the typed payload; the boxed IO source is compared by
/// error kind only.
#[derive(Debug, Clone, Error)]
pub enum ConfigError {
    /// File IO failure (read, write, flush, sync or rename).
    #[error("config io error: {source}")]
    Io {
        /// Underlying IO error, boxed in an `Arc` so the type stays `Clone`.
        #[source]
        source: Arc<io::Error>,
    },

    /// Physical format parse error (ungrouped key, invalid group/key name,
    /// invalid encoding, malformed escape placement).
    #[error("config parse error at line {line:?}: {message}")]
    Parse {
        /// 1-based line number; `None` when the error cannot be located.
        line: Option<u32>,
        /// Human-readable description.
        message: String,
    },

    /// A stored value cannot be interpreted as the requested type.
    #[error("invalid value for [{group}]{key}: {raw:?} expected {expected}")]
    InvalidValue {
        /// Owning group.
        group: String,
        /// Owning key.
        key: String,
        /// Raw value as stored.
        raw: String,
        /// Target type.
        expected: ValueKind,
    },

    /// Referenced group does not exist.
    #[error("config group not found: {0:?}")]
    GroupNotFound(String),

    /// Referenced key does not exist.
    #[error("config key not found: [{group}]{key}")]
    KeyNotFound {
        /// Owning group.
        group: String,
        /// Missing key.
        key: String,
    },

    /// Group name violates the GLib rules.
    #[error("invalid config group name: {0:?}")]
    InvalidGroupName(String),

    /// Key name violates the GLib rules.
    #[error("invalid config key name: {0:?}")]
    InvalidKeyName(String),

    /// Save precondition failed: parent directory missing or not a directory.
    #[error("config save path invalid: {path}: {message}")]
    InvalidSavePath {
        /// Target path.
        path: PathBuf,
        /// Human-readable description.
        message: String,
    },
}

impl PartialEq for ConfigError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ConfigError::Io { source: a }, ConfigError::Io { source: b }) => a.kind() == b.kind(),
            (
                ConfigError::Parse {
                    line: l1,
                    message: m1,
                },
                ConfigError::Parse {
                    line: l2,
                    message: m2,
                },
            ) => l1 == l2 && m1 == m2,
            (
                ConfigError::InvalidValue {
                    group: g1,
                    key: k1,
                    raw: r1,
                    expected: e1,
                },
                ConfigError::InvalidValue {
                    group: g2,
                    key: k2,
                    raw: r2,
                    expected: e2,
                },
            ) => g1 == g2 && k1 == k2 && r1 == r2 && e1 == e2,
            (ConfigError::GroupNotFound(a), ConfigError::GroupNotFound(b)) => a == b,
            (
                ConfigError::KeyNotFound { group: g1, key: k1 },
                ConfigError::KeyNotFound { group: g2, key: k2 },
            ) => g1 == g2 && k1 == k2,
            (ConfigError::InvalidGroupName(a), ConfigError::InvalidGroupName(b)) => a == b,
            (ConfigError::InvalidKeyName(a), ConfigError::InvalidKeyName(b)) => a == b,
            (
                ConfigError::InvalidSavePath {
                    path: p1,
                    message: m1,
                },
                ConfigError::InvalidSavePath {
                    path: p2,
                    message: m2,
                },
            ) => p1 == p2 && m1 == m2,
            _ => false,
        }
    }
}

impl Eq for ConfigError {}

fn io_err(source: io::Error) -> ConfigError {
    ConfigError::Io {
        source: Arc::new(source),
    }
}

/// One key/value pair with its attached comment/blank lines.
///
/// `raw` retains the encoded form exactly as read (or as produced by the
/// encoder on write); it is serialized verbatim and drives list reload
/// roundtrip. `value` is the decoded in-memory string (for list entries,
/// decoded elements joined with `;`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct KeyEntry {
    key: String,
    raw: String,
    value: String,
    comments: Vec<String>,
    is_list: bool,
}

/// One group header with its attached comment lines and ordered keys.
#[derive(Debug, Clone, PartialEq, Eq)]
struct GroupEntry {
    name: String,
    comments: Vec<String>,
    keys: Vec<KeyEntry>,
}

/// Ordered GKeyFile model: groups and keys keep input order; unknown entries
/// are retained together with the comments preceding them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyValueConfig {
    groups: Vec<GroupEntry>,
    trailing_comments: Vec<String>,
}

// ---------------------------------------------------------------------------
// Name validation (GLib 2.72.4 rules, spec §2.2)
// ---------------------------------------------------------------------------

fn is_valid_group_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('[')
        && !name.contains(']')
        && !name.chars().any(|c| c.is_control())
}

fn is_valid_key_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    if bytes[0] == b' ' || bytes[bytes.len() - 1] == b' ' {
        return false;
    }
    let mut base = name;
    if let Some(open) = name.find('[') {
        let Some(close) = name.find(']') else {
            return false;
        };
        if close <= open || close + 1 != name.len() {
            return false;
        }
        let locale = &name[open + 1..close];
        if locale.is_empty()
            || !locale
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        {
            return false;
        }
        base = &name[..open];
    }
    !base.is_empty() && !base.contains('=') && !base.contains('[') && !base.contains(']')
}

// ---------------------------------------------------------------------------
// Value escape / unescape (GLib gkeyfile.c rules, spec §2.5 / §2.6)
// ---------------------------------------------------------------------------

fn decode_inner(
    raw: &str,
    group: &str,
    key: &str,
    allow_separator_escape: bool,
) -> Result<String, ConfigError> {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            if i + 1 >= bytes.len() {
                return Err(ConfigError::InvalidValue {
                    group: group.to_string(),
                    key: key.to_string(),
                    raw: raw.to_string(),
                    expected: ValueKind::String,
                });
            }
            let esc = bytes[i + 1];
            match esc {
                b's' => out.push(' '),
                b'n' => out.push('\n'),
                b't' => out.push('\t'),
                b'r' => out.push('\r'),
                b'\\' => out.push('\\'),
                // The list separator escape `\;` is only valid inside a list
                // element; `\,` is not a recognized escape in GLib 2.72.4.
                b';' if allow_separator_escape => out.push(';'),
                _ => {
                    return Err(ConfigError::InvalidValue {
                        group: group.to_string(),
                        key: key.to_string(),
                        raw: raw.to_string(),
                        expected: ValueKind::String,
                    });
                }
            }
            i += 2;
        } else {
            let ch = raw[i..].chars().next().unwrap_or('\0');
            if ch == '\0' {
                return Err(ConfigError::InvalidValue {
                    group: group.to_string(),
                    key: key.to_string(),
                    raw: raw.to_string(),
                    expected: ValueKind::String,
                });
            }
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    Ok(out)
}

/// Decode one list element; separator escape `\;` is honored.
fn decode_list_element(raw: &str, group: &str, key: &str) -> Result<String, ConfigError> {
    decode_inner(raw, group, key, true)
}

fn encode_value(value: &str, escape_separator: bool) -> String {
    let mut out = String::with_capacity(value.len() * 2);
    let mut leading = true;
    for ch in value.chars() {
        match ch {
            ' ' if leading => out.push_str("\\s"),
            '\t' if leading => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\\' => {
                out.push_str("\\\\");
                leading = false;
            }
            ';' if escape_separator => {
                out.push('\\');
                out.push(';');
                leading = true;
            }
            other => {
                out.push(other);
                leading = false;
            }
        }
    }
    out
}

/// Split an encoded list value on unescaped `;` separators (GLib list
/// semantics; the active separator is `;`).
fn split_encoded_list(encoded: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    let bytes = encoded.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b';' {
            parts.push(&encoded[start..i]);
            start = i + 1;
        }
        i += 1;
    }
    parts.push(&encoded[start..]);
    parts
}

// ---------------------------------------------------------------------------
// Typed scalar parsing (spec §2.4 / §5)
// ---------------------------------------------------------------------------

fn parse_int(raw: &str, group: &str, key: &str) -> Result<i64, ConfigError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ConfigError::InvalidValue {
            group: group.to_string(),
            key: key.to_string(),
            raw: raw.to_string(),
            expected: ValueKind::Int,
        });
    }
    let (sign, rest) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1i64, rest),
        None => match trimmed.strip_prefix('+') {
            Some(rest) => (1i64, rest),
            None => (1i64, trimmed),
        },
    };
    let digits = rest;
    // strtol tolerates leading whitespace; the sign already consumed it.
    let mut end = 0usize;
    let mut value: i64 = 0;
    let mut overflow = false;
    for b in digits.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        let digit = (b - b'0') as i64;
        match value
            .checked_mul(10)
            .and_then(|v| v.checked_add(sign * digit))
        {
            Some(v) => value = v,
            None => {
                overflow = true;
                break;
            }
        }
        end += 1;
    }
    if end == 0 || overflow {
        return Err(ConfigError::InvalidValue {
            group: group.to_string(),
            key: key.to_string(),
            raw: raw.to_string(),
            expected: ValueKind::Int,
        });
    }
    if !digits[end..].trim().is_empty() {
        return Err(ConfigError::InvalidValue {
            group: group.to_string(),
            key: key.to_string(),
            raw: raw.to_string(),
            expected: ValueKind::Int,
        });
    }
    Ok(value)
}

fn parse_double(raw: &str, group: &str, key: &str) -> Result<f64, ConfigError> {
    // g_ascii_strtod tolerates leading whitespace only; trailing whitespace
    // or any non-numeric remainder is rejected (GLib 2.72.4 probe P2).
    let rest = raw.trim_start_matches([' ', '\t']);
    if rest.is_empty() {
        return Err(ConfigError::InvalidValue {
            group: group.to_string(),
            key: key.to_string(),
            raw: raw.to_string(),
            expected: ValueKind::Double,
        });
    }
    rest.parse::<f64>().map_err(|_| ConfigError::InvalidValue {
        group: group.to_string(),
        key: key.to_string(),
        raw: raw.to_string(),
        expected: ValueKind::Double,
    })
}

// ---------------------------------------------------------------------------
// Construction
// ---------------------------------------------------------------------------

impl KeyValueConfig {
    /// Create an empty model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse a GKeyFile from an owned string.
    pub fn parse_str(input: &str) -> Result<Self, ConfigError> {
        let mut groups: Vec<GroupEntry> = Vec::new();
        let mut pending: Vec<String> = Vec::new();
        let mut current: Option<usize> = None;
        let mut line_no: u32 = 0;

        for raw_line in input.split('\n') {
            line_no += 1;
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            let trimmed = line.trim_start_matches([' ', '\t']);

            // Blank lines are cosmetic (GLib ignores them); serialization
            // regenerates a blank line between groups, so they are not part of
            // the retained model.
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.starts_with('#') {
                pending.push(line.to_string());
                continue;
            }

            if let Some(inner) = trimmed.strip_prefix('[') {
                let Some(close) = inner.find(']') else {
                    return Err(ConfigError::Parse {
                        line: Some(line_no),
                        message: "unterminated group header".to_string(),
                    });
                };
                // GLib preserves surrounding whitespace in the group name;
                // only trailing junk after `]` is rejected.
                let name = &inner[..close];
                let after = inner[close + 1..].trim_matches([' ', '\t']);
                if !after.is_empty() {
                    return Err(ConfigError::Parse {
                        line: Some(line_no),
                        message: "trailing content after group header".to_string(),
                    });
                }
                if !is_valid_group_name(name) {
                    return Err(ConfigError::InvalidGroupName(name.to_string()));
                }
                let comments = std::mem::take(&mut pending);
                groups.push(GroupEntry {
                    name: name.to_string(),
                    comments,
                    keys: Vec::new(),
                });
                current = Some(groups.len() - 1);
                continue;
            }

            let Some(eq) = trimmed.find('=') else {
                return Err(ConfigError::Parse {
                    line: Some(line_no),
                    message: "expected '=' in key/value pair".to_string(),
                });
            };
            let key_raw = &trimmed[..eq];
            let value_raw = trimmed[eq + 1..].trim_start_matches([' ', '\t']);
            let key = key_raw.trim_end_matches([' ', '\t']);
            let Some(group_idx) = current else {
                return Err(ConfigError::GroupNotFound(
                    "key/value pair outside any group".to_string(),
                ));
            };
            if !is_valid_key_name(key) {
                return Err(ConfigError::InvalidKeyName(key.to_string()));
            }
            let group_name = groups[group_idx].name.clone();
            // Load is permissive the way GLib `g_key_file_load_from_data` is:
            // escapes are resolved lazily; list separator escapes are allowed
            // here so a serialized list survives reload.
            let decoded = decode_inner(value_raw, &group_name, key, true)?;
            let comments = std::mem::take(&mut pending);
            match groups[group_idx]
                .keys
                .iter_mut()
                .find(|entry| entry.key == key)
            {
                Some(existing) => {
                    // Duplicate key: the latter wins (GLib replace semantics).
                    existing.raw = value_raw.to_string();
                    existing.value = decoded;
                    existing.is_list = false;
                }
                None => groups[group_idx].keys.push(KeyEntry {
                    key: key.to_string(),
                    raw: value_raw.to_string(),
                    value: decoded,
                    comments,
                    is_list: false,
                }),
            }
        }

        Ok(Self {
            groups,
            trailing_comments: pending,
        })
    }

    /// Parse a GKeyFile from raw bytes; non-UTF-8 input is rejected.
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, ConfigError> {
        let text = std::str::from_utf8(bytes).map_err(|_| ConfigError::Parse {
            line: None,
            message: "config file is not valid UTF-8".to_string(),
        })?;
        Self::parse_str(text)
    }

    /// Read a config file from disk. A missing file yields an empty model;
    /// other IO failures are reported as [`ConfigError::Io`].
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match fs::read(path) {
            Ok(bytes) => Self::parse_bytes(&bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::new()),
            Err(e) => Err(io_err(e)),
        }
    }

    /// Serialize the model to GKeyFile text with `\n` line endings.
    #[allow(clippy::inherent_to_string)]
    pub fn to_string(&self) -> String {
        let mut out = String::new();
        let mut first_group = true;
        for group in &self.groups {
            if !first_group {
                out.push('\n');
            }
            first_group = false;
            for comment in &group.comments {
                out.push_str(comment);
                out.push('\n');
            }
            out.push('[');
            out.push_str(&group.name);
            out.push_str("]\n");
            for entry in &group.keys {
                for comment in &entry.comments {
                    out.push_str(comment);
                    out.push('\n');
                }
                out.push_str(&entry.key);
                out.push('=');
                // The retained encoded form is serialized verbatim.
                out.push_str(&entry.raw);
                out.push('\n');
            }
        }
        for comment in &self.trailing_comments {
            out.push_str(comment);
            out.push('\n');
        }
        out
    }

    // -- raw key/value access ------------------------------------------------

    /// Iterator over group names in input order.
    pub fn groups(&self) -> impl Iterator<Item = &str> {
        self.groups.iter().map(|g| g.name.as_str())
    }

    /// Iterator over key names in one group, in input order.
    pub fn keys(&self, group: &str) -> Result<impl Iterator<Item = &str>, ConfigError> {
        let idx = self
            .groups
            .iter()
            .position(|g| g.name == group)
            .ok_or_else(|| ConfigError::GroupNotFound(group.to_string()))?;
        Ok(self.groups[idx].keys.iter().map(|e| e.key.as_str()))
    }

    /// Read the raw decoded value of a key, if present.
    pub fn get_raw(&self, group: &str, key: &str) -> Option<&str> {
        let idx = self.groups.iter().position(|g| g.name == group)?;
        self.groups[idx]
            .keys
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.value.as_str())
    }

    /// Internal upsert: validates names, creates group/key when absent, and
    /// records the encoded form, decoded value and list flag.
    fn upsert(
        &mut self,
        group: &str,
        key: &str,
        raw: &str,
        value: &str,
        is_list: bool,
    ) -> Result<(), ConfigError> {
        if !is_valid_group_name(group) {
            return Err(ConfigError::InvalidGroupName(group.to_string()));
        }
        if !is_valid_key_name(key) {
            return Err(ConfigError::InvalidKeyName(key.to_string()));
        }
        let idx = match self.groups.iter().position(|g| g.name == group) {
            Some(idx) => idx,
            None => {
                self.groups.push(GroupEntry {
                    name: group.to_string(),
                    comments: Vec::new(),
                    keys: Vec::new(),
                });
                self.groups.len() - 1
            }
        };
        match self.groups[idx].keys.iter_mut().find(|e| e.key == key) {
            Some(existing) => {
                existing.raw = raw.to_string();
                existing.value = value.to_string();
                existing.is_list = is_list;
            }
            None => self.groups[idx].keys.push(KeyEntry {
                key: key.to_string(),
                raw: raw.to_string(),
                value: value.to_string(),
                comments: Vec::new(),
                is_list,
            }),
        }
        Ok(())
    }

    /// Set a raw decoded value, creating the group/key when absent.
    ///
    /// Per the frozen contract this setter returns no value; an invalid group
    /// or key name is rejected by the internal upsert and the write is a
    /// no-op (registry keys are valid by construction).
    pub fn set_raw(&mut self, group: &str, key: &str, value: &str) {
        let raw = encode_value(value, false);
        let _ = self.upsert(group, key, &raw, value, false);
    }

    /// Runtime list hint: `true` only for an entry written through
    /// [`set_string_list`] in this process. The on-disk GKeyFile has no list
    /// marker, so a reloaded entry reports `false`; the list itself is still
    /// readable via [`get_string_list`] because the serialized raw value keeps
    /// the `;` encoding.
    pub fn is_list(&self, group: &str, key: &str) -> bool {
        let Some(idx) = self.groups.iter().position(|g| g.name == group) else {
            return false;
        };
        self.groups[idx]
            .keys
            .iter()
            .find(|e| e.key == key)
            .is_some_and(|e| e.is_list)
    }

    /// Remove a key. Works on both scalar and list entries; returns `Ok(false)`
    /// when the group or key is absent.
    pub fn remove_raw(&mut self, group: &str, key: &str) -> Result<bool, ConfigError> {
        let Some(idx) = self.groups.iter().position(|g| g.name == group) else {
            return Ok(false);
        };
        let key_idx = self.groups[idx].keys.iter().position(|e| e.key == key);
        match key_idx {
            Some(key_idx) => {
                self.groups[idx].keys.remove(key_idx);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    // -- typed access ---------------------------------------------------------

    /// Boolean read. A missing key returns `default`; an invalid value follows
    /// the pygtk2 compat rule: the exact string `True` means true, otherwise
    /// `default` (upstream `bool_str == "True"` raw comparison, no trim).
    pub fn get_bool_or(&self, group: &str, key: &str, default: bool) -> bool {
        match self.get_raw(group, key) {
            None => default,
            Some(raw) => match raw {
                "true" | "1" => true,
                "false" | "0" => false,
                "True" => true,
                _ => default,
            },
        }
    }

    /// Boolean write (`true`/`false`).
    pub fn set_bool(&mut self, group: &str, key: &str, value: bool) {
        self.set_raw(group, key, if value { "true" } else { "false" })
    }

    /// Integer read. A missing key returns `default`; an unparseable value
    /// raises [`ConfigError::InvalidValue`].
    pub fn get_int_or(&self, group: &str, key: &str, default: i64) -> Result<i64, ConfigError> {
        match self.get_raw(group, key) {
            None => Ok(default),
            Some(raw) => parse_int(raw, group, key),
        }
    }

    /// Integer write.
    pub fn set_int(&mut self, group: &str, key: &str, value: i64) {
        let encoded = value.to_string();
        self.set_raw(group, key, &encoded)
    }

    /// Double read. A missing key returns `default`; an unparseable value
    /// raises [`ConfigError::InvalidValue`].
    pub fn get_double_or(&self, group: &str, key: &str, default: f64) -> Result<f64, ConfigError> {
        match self.get_raw(group, key) {
            None => Ok(default),
            Some(raw) => parse_double(raw, group, key),
        }
    }

    /// Double write.
    pub fn set_double(&mut self, group: &str, key: &str, value: f64) {
        let encoded = format!("{value}");
        self.set_raw(group, key, &encoded)
    }

    /// String read.
    pub fn get_string(&self, group: &str, key: &str) -> Option<&str> {
        self.get_raw(group, key)
    }

    /// String write.
    pub fn set_string(&mut self, group: &str, key: &str, value: &str) {
        self.set_raw(group, key, value)
    }

    /// String list read: split the retained encoded value on unescaped `;`
    /// separators first, then decode each element (GLib
    /// `g_key_file_get_string_list` semantics); an escaped `\;` inside an
    /// element does not split.
    pub fn get_string_list(&self, group: &str, key: &str) -> Result<Vec<String>, ConfigError> {
        let Some(idx) = self.groups.iter().position(|g| g.name == group) else {
            return Ok(Vec::new());
        };
        let Some(entry) = self.groups[idx].keys.iter().find(|e| e.key == key) else {
            return Ok(Vec::new());
        };
        if entry.raw.is_empty() {
            return Ok(Vec::new());
        }
        split_encoded_list(&entry.raw)
            .iter()
            .map(|part| decode_list_element(part, group, key))
            .collect()
    }

    /// String list write: each element escapes its own `;` and control
    /// characters, elements are joined with `;`; the encoded joined value is
    /// retained as the list entry's encoded form.
    pub fn set_string_list(&mut self, group: &str, key: &str, values: &[String]) {
        let encoded: Vec<String> = values.iter().map(|v| encode_value(v, true)).collect();
        let raw = encoded.join(";");
        let decoded = values.join(";");
        let _ = self.upsert(group, key, &raw, &decoded, true);
    }

    // -- atomic save (spec §6.5) ---------------------------------------------

    /// Atomically write the model to `path`: a sibling `<target>.tmp` file is
    /// written, flushed and synced, then renamed over the target. Any failure
    /// removes the temporary file and leaves the original untouched.
    pub fn save_atomic(&self, path: &Path) -> Result<(), ConfigError> {
        let parent = match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => {
                return Err(ConfigError::InvalidSavePath {
                    path: path.to_path_buf(),
                    message: "missing parent directory".to_string(),
                });
            }
        };
        if !parent.is_dir() {
            return Err(ConfigError::InvalidSavePath {
                path: path.to_path_buf(),
                message: "parent directory does not exist".to_string(),
            });
        }
        let Some(file_name) = path.file_name() else {
            return Err(ConfigError::InvalidSavePath {
                path: path.to_path_buf(),
                message: "target has no file name".to_string(),
            });
        };
        let tmp = parent.join(format!("{}.tmp", file_name.to_string_lossy()));
        let bytes = self.to_string().into_bytes();

        let write_result = (|| -> Result<(), io::Error> {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(&bytes)?;
            file.flush()?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(e) = write_result {
            let _ = fs::remove_file(&tmp);
            return Err(io_err(e));
        }

        if let Err(e) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(io_err(e));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Typed shells
// ---------------------------------------------------------------------------

/// Typed wrapper for `config.cfg`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigFile(KeyValueConfig);

impl ConfigFile {
    /// Parse from an owned string.
    pub fn parse_str(input: &str) -> Result<Self, ConfigError> {
        KeyValueConfig::parse_str(input).map(Self)
    }

    /// Parse from raw bytes.
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, ConfigError> {
        KeyValueConfig::parse_bytes(bytes).map(Self)
    }

    /// Read from disk (missing file yields an empty config).
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        KeyValueConfig::load(path).map(Self)
    }

    /// Serialize to text.
    #[allow(clippy::inherent_to_string)]
    pub fn to_string(&self) -> String {
        self.0.to_string()
    }

    /// Atomic save to disk.
    pub fn save_atomic(&self, path: &Path) -> Result<(), ConfigError> {
        self.0.save_atomic(path)
    }

    /// Access the underlying generic container.
    pub fn raw(&self) -> &KeyValueConfig {
        &self.0
    }

    /// Mutable access to the underlying generic container.
    pub fn raw_mut(&mut self) -> &mut KeyValueConfig {
        &mut self.0
    }
}

/// Container-level wrapper for `print.cfg`. GTK print parameters are not
/// interpreted here (T5.x); this type only preserves and round-trips entries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrintConfigFile(KeyValueConfig);

impl PrintConfigFile {
    /// Parse from an owned string.
    pub fn parse_str(input: &str) -> Result<Self, ConfigError> {
        KeyValueConfig::parse_str(input).map(Self)
    }

    /// Parse from raw bytes.
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, ConfigError> {
        KeyValueConfig::parse_bytes(bytes).map(Self)
    }

    /// Read from disk (missing file yields an empty container).
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        KeyValueConfig::load(path).map(Self)
    }

    /// Serialize to text.
    #[allow(clippy::inherent_to_string)]
    pub fn to_string(&self) -> String {
        self.0.to_string()
    }

    /// Atomic save to disk.
    pub fn save_atomic(&self, path: &Path) -> Result<(), ConfigError> {
        self.0.save_atomic(path)
    }

    /// Access the underlying generic container.
    pub fn raw(&self) -> &KeyValueConfig {
        &self.0
    }

    /// Mutable access to the underlying generic container.
    pub fn raw_mut(&mut self) -> &mut KeyValueConfig {
        &mut self.0
    }
}

// ---------------------------------------------------------------------------
// Tests (spec §8 matrix, namespaced `config_*`)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::config_keys::{
        FIXED_KEYS, KeyKind, MAP_GROUPS, STYLE_DEFAULTS, STYLE_NUMBERS, STYLE_SUFFIXES,
    };
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_tmp_dir(prefix: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut dir = std::env::temp_dir();
        dir.push(format!("{prefix}-{nanos}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    // --- §8 #1: key-table driven roundtrip with non-default values ----------

    #[test]
    fn config_registry_all_keys_roundtrip_non_default() {
        let mut model = KeyValueConfig::new();
        for def in FIXED_KEYS {
            let value = match def.kind {
                KeyKind::Bool => "false",
                KeyKind::Int => "42",
                KeyKind::Double => "3.5",
                KeyKind::String => "roundtrip value",
            };
            model.set_raw(def.group, def.key, value);
        }
        let text = model.to_string();
        let parsed = KeyValueConfig::parse_str(&text).expect("roundtrip parse");
        for def in FIXED_KEYS {
            let expected = match def.kind {
                KeyKind::Bool => "false",
                KeyKind::Int => "42",
                KeyKind::Double => "3.5",
                KeyKind::String => "roundtrip value",
            };
            assert_eq!(
                parsed.get_raw(def.group, def.key),
                Some(expected),
                "lost key [{}/{}]",
                def.group,
                def.key
            );
        }
    }

    // --- §8 #1: every default value parses without typed error ----------------

    #[test]
    fn config_registry_defaults_parse() {
        for def in FIXED_KEYS {
            let model = KeyValueConfig::parse_str(&format!(
                "[{}]\n{}={}\n",
                def.group, def.key, def.default
            ))
            .expect("default value parses");
            match def.kind {
                KeyKind::Bool => {
                    let _ = model.get_bool_or(def.group, def.key, false);
                }
                KeyKind::Int => {
                    let v = model.get_int_or(def.group, def.key, 0);
                    assert!(
                        v.is_ok(),
                        "int default {}/{} = {:?}",
                        def.group,
                        def.key,
                        def.default
                    );
                }
                KeyKind::Double => {
                    let v = model.get_double_or(def.group, def.key, 0.0);
                    assert!(
                        v.is_ok(),
                        "double default {}/{} = {:?}",
                        def.group,
                        def.key,
                        def.default
                    );
                }
                KeyKind::String => {
                    assert_eq!(model.get_string(def.group, def.key), Some(def.default));
                }
            }
        }
    }

    // --- §8 #2: illegal values surface through typed accessors, raw kept -----

    #[test]
    fn config_illegal_values_rejected_by_typed_getters() {
        let raw = KeyValueConfig::parse_str(
            "[state]\nwin_position_x=abc\nflag=notabool\ncompat=True\n[codebox]\ncodebox_width=xyz\n",
        )
        .expect("parse raw");
        assert_eq!(raw.get_raw("state", "win_position_x"), Some("abc"));
        assert!(raw.get_int_or("state", "win_position_x", 10).is_err());
        assert!(
            raw.get_double_or("codebox", "codebox_width", 500.0)
                .is_err()
        );
        // Bool: invalid string falls back to default, raw retained.
        assert!(!raw.get_bool_or("state", "flag", false));
        assert_eq!(raw.get_raw("state", "flag"), Some("notabool"));
        // pygtk2 compat: legacy `True` is read as true.
        assert!(raw.get_bool_or("state", "compat", false));

        // Empty and out-of-range integers are rejected.
        let model =
            KeyValueConfig::parse_str("[state]\na=\n b=99999999999999999999999\n").expect("parse");
        assert!(model.get_int_or("state", "a", 0).is_err());
        assert!(model.get_int_or("state", "b", 0).is_err());
    }

    // --- §8 #3: 16 user-style keys, `cusor` spelling preserved ----------------

    #[test]
    fn config_style_keys_roundtrip_all_sixteen() {
        let mut model = KeyValueConfig::new();
        for (n, number) in STYLE_NUMBERS.iter().enumerate() {
            for (suffix_idx, suffix) in STYLE_SUFFIXES.iter().enumerate() {
                let key = format!("style_{number}{suffix}");
                model.set_raw("colors", &key, STYLE_DEFAULTS[n][suffix_idx]);
            }
        }
        let text = model.to_string();
        let parsed = KeyValueConfig::parse_str(&text).expect("parse");
        for (n, number) in STYLE_NUMBERS.iter().enumerate() {
            for (suffix_idx, suffix) in STYLE_SUFFIXES.iter().enumerate() {
                let key = format!("style_{number}{suffix}");
                assert_eq!(
                    parsed.get_raw("colors", &key),
                    Some(STYLE_DEFAULTS[n][suffix_idx]),
                    "style key {key} lost"
                );
            }
        }
        // The upstream misspelling `cusor` must roundtrip verbatim.
        assert!(parsed.get_raw("colors", "style_1_cusor").is_some());
        assert!(parsed.get_raw("colors", "style_1_cursor").is_none());
    }

    // --- §8 #4: dynamic index keys -------------------------------------------

    #[test]
    fn config_dynamic_index_keys_roundtrip() {
        let mut text = String::from("[state]\n");
        for i in 0..10 {
            text.push_str(&format!("doc_{i}=/home/user/doc {i}.ctb\n"));
            text.push_str(&format!("visit_{i}=node {i}\n"));
            text.push_str(&format!("expcol_{i}=exp {i}\n"));
            text.push_str(&format!("nodep_{i}=root/node {i}\n"));
            text.push_str(&format!("curs_{i}=25\n"));
            text.push_str(&format!("vscr_{i}=100\n"));
            text.push_str(&format!("search_{i}=needle {i}\n"));
            text.push_str(&format!("replace_{i}=replacement {i}\n"));
        }
        let model = KeyValueConfig::parse_str(&text).expect("parse");
        for i in 0..10 {
            assert_eq!(
                model.get_raw("state", &format!("doc_{i}")),
                Some(format!("/home/user/doc {i}.ctb").as_str())
            );
            assert_eq!(
                model.get_int_or("state", &format!("curs_{i}"), 0).ok(),
                Some(25)
            );
            assert_eq!(
                model.get_raw("state", &format!("search_{i}")),
                Some(format!("needle {i}").as_str())
            );
        }
        let back = KeyValueConfig::parse_str(&model.to_string()).expect("reserialize");
        assert_eq!(back.get_raw("state", "doc_9"), Some("/home/user/doc 9.ctb"));
    }

    // --- §8 #5: free-form map groups keep arbitrary keys ---------------------

    #[test]
    fn config_map_groups_keep_arbitrary_keys() {
        let mut input = String::new();
        for group in MAP_GROUPS {
            input.push_str(&format!("[{group}]\n"));
            input.push_str("action one=Ctrl+Shift+N\n");
            input.push_str("action-two=Alt+E\n");
            input.push_str("action.three=F12\n");
        }
        let model = KeyValueConfig::parse_str(&input).expect("parse");
        let back = KeyValueConfig::parse_str(&model.to_string()).expect("reserialize");
        for group in MAP_GROUPS {
            assert_eq!(back.keys(group).expect("group").count(), 3);
            assert_eq!(back.get_raw(group, "action one"), Some("Ctrl+Shift+N"));
            assert_eq!(back.get_raw(group, "action-two"), Some("Alt+E"));
            assert_eq!(back.get_raw(group, "action.three"), Some("F12"));
        }
    }

    // --- §8 #6: comments, blank lines, unknown group/key preserved ---------

    #[test]
    fn config_comments_blank_and_unknown_entries_preserved() {
        let input = "\
# leading file comment

[state]
# toolbar comment
toolbar_visible=true
unknown_state_key=keep me

[Unknown Group]
# inside unknown group
mystery=value 123
";
        let model = KeyValueConfig::parse_str(input).expect("parse");
        let text = model.to_string();
        let back = KeyValueConfig::parse_str(&text).expect("reserialize");
        assert_eq!(back.get_raw("state", "toolbar_visible"), Some("true"));
        assert_eq!(back.get_raw("state", "unknown_state_key"), Some("keep me"));
        assert_eq!(back.get_raw("Unknown Group", "mystery"), Some("value 123"));
        assert!(text.contains("# toolbar comment"));
        assert!(text.contains("# leading file comment"));
        assert!(text.contains("# inside unknown group"));
    }

    // --- §8 #7: escapes and UTF-8 roundtrip ---------------------------------

    #[test]
    fn config_escapes_and_utf8_roundtrip() {
        let cases = [
            ("line1\nline2", "line1\\nline2"),
            ("tab\there", "tab\\there"),
            ("carriage\rreturn", "carriage\\rreturn"),
            ("back\\slash", "back\\\\slash"),
            (" leading space", "\\sleading space"),
            ("中文 俄文 αβγ", "中文 俄文 αβγ"),
            ("emoji ✓♣", "emoji ✓♣"),
        ];
        let mut input = String::from("[editor]\n");
        for (i, (expected, _)) in cases.iter().enumerate() {
            let key = format!("escape_{i}");
            let mut model = KeyValueConfig::new();
            model.set_string("editor", &key, expected);
            let text = model.to_string();
            let parsed = KeyValueConfig::parse_str(&text).expect("parse");
            assert_eq!(
                parsed.get_raw("editor", &key),
                Some(*expected),
                "escape roundtrip {i}"
            );
            input.push_str(&format!("{key}={}\n", encode_value(expected, false)));
        }
        let parsed = KeyValueConfig::parse_str(&input).expect("bulk parse");
        for (i, (expected, _)) in cases.iter().enumerate() {
            let key = format!("escape_{i}");
            assert_eq!(parsed.get_raw("editor", &key), Some(*expected));
        }
    }

    #[test]
    fn config_escaped_separators_roundtrip() {
        let mut model = KeyValueConfig::new();
        model.set_string("state", "semi", "a;b;c");
        model.set_string("state", "comma", "a,b,c");
        let text = model.to_string();
        let parsed = KeyValueConfig::parse_str(&text).expect("parse");
        assert_eq!(parsed.get_raw("state", "semi"), Some("a;b;c"));
        assert_eq!(parsed.get_raw("state", "comma"), Some("a,b,c"));
    }

    // --- §2.6 / §6.3: list path escapes separators; disk reload keeps them ---

    #[test]
    fn config_string_list_disk_reload_roundtrip() {
        let values: Vec<String> = vec![
            "a;b".into(),
            "c,d".into(),
            "plain".into(),
            "x\\y".into(),
            "has space".into(),
            "line1\nline2".into(),
            "tab\tmid".into(),
            "".into(),
            " lead".into(),
            "trail ".into(),
            "semi;comma,end".into(),
        ];
        let mut model = KeyValueConfig::new();
        model.set_string_list("state", "lst", &values);

        // Encoded form escapes separators and control characters.
        let text = model.to_string();
        assert!(text.contains("a\\;b"));
        assert!(text.contains("c,d"));
        assert!(text.contains("x\\\\y"));
        assert!(text.contains("line1\\nline2"));
        assert!(text.contains("\\slead"));

        // In-memory read matches.
        let back = model.get_string_list("state", "lst").expect("read list");
        assert_eq!(back, values);

        // Disk reload: serialize -> parse -> read must preserve every element.
        let reloaded = KeyValueConfig::parse_str(&text).expect("parse reload");
        let reloaded_list = reloaded
            .get_string_list("state", "lst")
            .expect("read reloaded list");
        assert_eq!(reloaded_list, values);

        // Round-trip model equality after reload.
        let reser = KeyValueConfig::parse_str(&reloaded.to_string()).expect("re-reserialize");
        assert_eq!(reser, reloaded);

        // Empty list serializes to an empty value and reloads as empty.
        let mut empty = KeyValueConfig::new();
        empty.set_string_list("state", "empty", &[]);
        let empty_text = empty.to_string();
        let empty_back = KeyValueConfig::parse_str(&empty_text).expect("parse empty");
        assert_eq!(
            empty_back
                .get_string_list("state", "empty")
                .expect("read empty"),
            Vec::<String>::new()
        );
    }

    /// M1 / §6.3 contract on list entries:
    /// - `is_list` is a runtime hint only; reload loses it but the encoded
    ///   raw value survives and `get_string_list` still decodes it.
    /// - `get_raw` returns the decoded scalar (elements joined by `;`).
    /// - `set_raw` overwrites a prior list entry and clears the list flag.
    /// - `remove_raw` removes the entry regardless of kind.
    #[test]
    fn config_list_entry_accessor_contract() {
        let mut model = KeyValueConfig::new();
        model.set_string_list("state", "lst", &["x;y".to_string()]);
        assert!(model.is_list("state", "lst"));
        assert_eq!(model.get_raw("state", "lst"), Some("x;y"));
        assert_eq!(
            model.get_string_list("state", "lst").expect("list"),
            vec!["x;y".to_string()]
        );

        // `set_raw` downgrades the list entry to a scalar.
        model.set_raw("state", "lst", "scalar");
        assert!(!model.is_list("state", "lst"));
        assert_eq!(model.get_raw("state", "lst"), Some("scalar"));

        // Reload keeps the runtime hint clear but the value remains readable.
        let reloaded = KeyValueConfig::parse_str(&model.to_string()).expect("reload");
        assert!(!reloaded.is_list("state", "lst"));
        assert_eq!(reloaded.get_raw("state", "lst"), Some("scalar"));

        // `remove_raw` deletes scalar and list entries alike.
        assert!(model.remove_raw("state", "lst").expect("removed"));
        assert!(!model.is_list("state", "lst"));
        assert!(!model.remove_raw("state", "lst").expect("absent"));
    }

    // --- m1: double tolerates leading whitespace only (GLib probe P2) ------

    #[test]
    fn config_double_rejects_trailing_and_padding_whitespace() {
        let rejected = ["4.2 ", " 4.2 ", "-3.14 ", "  .5  ", "1.5foo"];
        for raw in rejected {
            let one = KeyValueConfig::parse_str(&format!("[g]\nd={raw}\n")).expect("parse");
            assert!(
                one.get_double_or("g", "d", 0.0).is_err(),
                "double rejected: {raw:?}"
            );
        }
        // Leading-only whitespace is tolerated.
        let ok = KeyValueConfig::parse_str("[g]\nd= 4.2\n").expect("parse");
        assert_eq!(ok.get_double_or("g", "d", 0.0).expect("ok"), 4.2);
    }

    // --- m4: boolean compares the exact stored string, no trim ----------------

    #[test]
    fn config_bool_requires_exact_value() {
        let model =
            KeyValueConfig::parse_str("[g]\na=True \nb=True\nc=TRUE\nd=yes\n").expect("parse");
        assert!(!model.get_bool_or("g", "a", false)); // "True " -> default
        assert!(model.get_bool_or("g", "b", false)); // "True" -> true
        assert!(!model.get_bool_or("g", "c", false)); // "TRUE" -> default
        assert!(!model.get_bool_or("g", "d", false)); // "yes" -> default
    }

    // --- m5: group name keeps surrounding whitespace; locale suffix rules --

    #[test]
    fn config_group_name_keeps_surrounding_spaces() {
        let model = KeyValueConfig::parse_str("[ g ]\nk=v\n").expect("parse");
        assert!(model.groups().any(|g| g == " g "));
        assert_eq!(model.get_raw(" g ", "k"), Some("v"));
    }

    #[test]
    fn config_locale_suffix_rejects_at_and_dot() {
        let err = KeyValueConfig::parse_str("[g]\nname[en@italic]=v").expect_err("at dropped");
        assert!(matches!(err, ConfigError::InvalidKeyName(_)));
        let err = KeyValueConfig::parse_str("[g]\nname[en_US@x.y]=v").expect_err("dot dropped");
        assert!(matches!(err, ConfigError::InvalidKeyName(_)));
        let ok = KeyValueConfig::parse_str("[g]\nname[en_US]=v").expect("parse locale");
        assert_eq!(ok.get_raw("g", "name[en_US]"), Some("v"));
    }

    // --- m2: `\;` decodes as list separator; `\,` stays an unknown escape --

    #[test]
    fn config_separator_escape_semantics_align_glib() {
        // `\;` survives load and decodes to `;`; list read keeps it inside one element.
        let model = KeyValueConfig::parse_str("[g]\nk=a\\;b").expect("parse");
        assert_eq!(model.get_raw("g", "k"), Some("a;b"));
        assert_eq!(
            model.get_string_list("g", "k").expect("list read"),
            vec!["a;b".to_string()]
        );
        // `\,` is an unrecognized escape in GLib 2.72.4.
        let err = KeyValueConfig::parse_str("[g]\nk=a\\,b").expect_err("escaped comma rejected");
        assert!(matches!(err, ConfigError::InvalidValue { .. }));
    }

    // --- §8 #8: inline comments are part of the value -------------------------

    #[test]
    fn config_inline_comment_is_value_not_comment() {
        let model =
            KeyValueConfig::parse_str("[state]\npick_dir_import=/home/user/doc # inline comment\n")
                .expect("parse");
        assert_eq!(
            model.get_raw("state", "pick_dir_import"),
            Some("/home/user/doc # inline comment")
        );
    }

    // --- §8 #9: structural parse errors --------------------------------------

    #[test]
    fn config_parse_rejects_structural_errors() {
        // Ungrouped key.
        let err = KeyValueConfig::parse_str("ungrouped=value").expect_err("ungrouped rejected");
        assert!(matches!(err, ConfigError::GroupNotFound(_)));

        // Invalid group name.
        let err = KeyValueConfig::parse_str("[bad[name]\nk=v").expect_err("bad group rejected");
        assert!(matches!(err, ConfigError::InvalidGroupName(_)));

        // Empty key name.
        let err = KeyValueConfig::parse_str("[g]\n=v").expect_err("empty key rejected");
        assert!(matches!(err, ConfigError::InvalidKeyName(_)));
        // Malformed locale suffix in key name.
        let err = KeyValueConfig::parse_str("[g]\nbad[locale=v").expect_err("bad locale rejected");
        assert!(matches!(err, ConfigError::InvalidKeyName(_)));

        // Trailing bare backslash.
        let err = KeyValueConfig::parse_str("[g]\nk=trailing\\").expect_err("trailing slash");
        assert!(matches!(err, ConfigError::InvalidValue { .. }));

        // Unknown escape sequence.
        let err = KeyValueConfig::parse_str("[g]\nk=\\x").expect_err("unknown escape");
        assert!(matches!(err, ConfigError::InvalidValue { .. }));

        // Unterminated group header.
        let err = KeyValueConfig::parse_str("[grouphdr").expect_err("unterminated group");
        assert!(matches!(err, ConfigError::Parse { .. }));
    }

    #[test]
    fn config_empty_and_comment_only_files_parse() {
        assert!(
            KeyValueConfig::parse_str("")
                .unwrap()
                .groups()
                .next()
                .is_none()
        );
        let model = KeyValueConfig::parse_str("# only a comment\n# another\n").expect("parse");
        assert!(model.groups().next().is_none());
    }

    // --- §8 #10: missing file loads as empty ---------------------------------

    #[test]
    fn config_load_missing_file_is_empty() {
        let dir = unique_tmp_dir("ct-config-missing");
        let path = dir.join("config.cfg");
        let model = KeyValueConfig::load(&path).expect("missing not an error");
        assert!(model.groups().next().is_none());
    }

    // --- §8 #11: non-UTF-8 bytes rejected ------------------------------------

    #[test]
    fn config_rejects_non_utf8_bytes() {
        let dir = unique_tmp_dir("ct-config-nonutf8");
        let path = dir.join("config.cfg");
        let mut file = fs::File::create(&path).expect("create");
        std::io::Write::write_all(&mut file, b"[state]\nkey=\xff\xfe\n").expect("write");
        let err = KeyValueConfig::load(&path).expect_err("non-utf8 rejected");
        assert!(matches!(err, ConfigError::Parse { .. }));
    }

    // --- §8 #12: atomic save failure keeps the original -----------------------

    #[test]
    fn config_atomic_save_writes_and_keeps_original_on_failure() {
        let dir = unique_tmp_dir("ct-config-atomic");
        let path = dir.join("config.cfg");
        let original = KeyValueConfig::parse_str("[state]\ntoolbar_visible=true\n").expect("parse");
        original.save_atomic(&path).expect("first save");
        let on_disk = fs::read_to_string(&path).expect("read back");
        assert!(on_disk.contains("toolbar_visible=true"));

        // Save into a missing parent directory -> InvalidSavePath, original kept.
        let broken = dir.join("nested/deeper/config.cfg");
        let err = original.save_atomic(&broken).expect_err("broken path");
        assert!(matches!(err, ConfigError::InvalidSavePath { .. }));
        assert!(path.exists());
        assert!(on_disk == fs::read_to_string(&path).expect("original intact"));
    }

    #[test]
    fn config_atomic_save_leaves_no_tmp_file() {
        let dir = unique_tmp_dir("ct-config-notmp");
        let path = dir.join("config.cfg");
        let mut model = KeyValueConfig::new();
        model.set_string("state", "k", "v");
        model.save_atomic(&path).expect("save");
        assert!(!dir.join("config.cfg.tmp").exists());
    }

    // --- §8 #13: reserialize model equality -----------------------------------

    #[test]
    fn config_reserialize_is_model_equal() {
        let input = "\
[state]
# comment above key
toolbar_visible=true
win_position_x=20
pick_dir_import=/home/user

[colors]
tt_def_fg=#0b0c0c
style_1_text_fg=#ffffff
";
        let first = KeyValueConfig::parse_str(input).expect("first");
        let second = KeyValueConfig::parse_str(&first.to_string()).expect("second");
        assert_eq!(first, second);
    }

    // --- §8 #16: print.cfg container roundtrip -------------------------------

    #[test]
    fn config_print_cfg_roundtrip_preserves_gtk_entries() {
        let input = "\
[Page Setup]
Orientation=portrait
MarginTop=12.7
MarginBottom=12.7
MarginLeft=12.7
MarginRight=12.7

[Print Settings]
printer=
use-color=true
number-of-copies=1
duplex=none
";
        let print = PrintConfigFile::parse_str(input).expect("parse");
        let text = print.to_string();
        let back = PrintConfigFile::parse_str(&text).expect("reserialize");
        assert_eq!(
            back.raw().get_raw("Page Setup", "Orientation"),
            Some("portrait")
        );
        assert_eq!(back.raw().get_raw("Page Setup", "MarginTop"), Some("12.7"));
        assert_eq!(
            back.raw().get_raw("Print Settings", "use-color"),
            Some("true")
        );
        assert_eq!(
            back.raw().get_raw("Print Settings", "number-of-copies"),
            Some("1")
        );
        // Unknown print keys are retained without GTK interpretation.
        let mut with_unknown = PrintConfigFile::parse_str(input).expect("parse");
        with_unknown
            .raw_mut()
            .set_string("Print Settings", "future-key", "x");
        let back = PrintConfigFile::parse_str(&with_unknown.to_string()).expect("reserialize");
        assert_eq!(
            back.raw().get_raw("Print Settings", "future-key"),
            Some("x")
        );
    }

    // --- §3.14: legacy pygtk2 aliases retained on read -----------------------

    #[test]
    fn config_legacy_aliases_are_retained() {
        let input = "\
[state]
file_name=old.ctb
file_dir=/home/user
node_path=root:old
cursor_position=42

[tree]
expanded_collapsed_string=abc
expcollnam1=old.ctb
";
        let model = KeyValueConfig::parse_str(input).expect("parse");
        assert_eq!(model.get_raw("state", "file_name"), Some("old.ctb"));
        assert_eq!(model.get_raw("state", "cursor_position"), Some("42"));
        assert_eq!(model.get_raw("tree", "expcollnam1"), Some("old.ctb"));
        let back = KeyValueConfig::parse_str(&model.to_string()).expect("reserialize");
        assert_eq!(
            back.get_raw("tree", "expanded_collapsed_string"),
            Some("abc")
        );
    }

    // --- shell delegation ------------------------------------------------------

    #[test]
    fn config_shells_delegate_to_container() {
        let mut cfg = ConfigFile::parse_str("[state]\ntoolbar_visible=true\n").expect("parse");
        assert!(cfg.raw().get_bool_or("state", "toolbar_visible", false));
        cfg.raw_mut().set_bool("state", "vte_visible", true);
        let text = cfg.to_string();
        assert!(text.contains("vte_visible=true"));

        let print = PrintConfigFile::parse_str("[Page Setup]\nName=iso_a4\n").expect("parse");
        assert_eq!(print.raw().get_raw("Page Setup", "Name"), Some("iso_a4"));
    }

    // --- duplicate key: latter wins ------------------------------------------

    #[test]
    fn config_duplicate_key_latter_wins() {
        let model = KeyValueConfig::parse_str("[g]\nk=first\nk=second\n").expect("parse");
        assert_eq!(model.get_raw("g", "k"), Some("second"));
        assert_eq!(model.keys("g").expect("group").count(), 1);
    }

    // --- Oracle smoke sample dump (gated by CT_ORACLE_SAMPLE_DIR) -------------

    #[test]
    fn config_oracle_sample_dump() {
        let Some(dir) = std::env::var_os("CT_ORACLE_SAMPLE_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        fs::create_dir_all(&dir).expect("sample dir");

        let mut cfg = ConfigFile::default();
        for def in FIXED_KEYS {
            if super::config_keys::is_conditional(def.group, def.key) {
                continue;
            }
            cfg.raw_mut().set_raw(def.group, def.key, def.default);
        }
        // Representative non-default values exercising typed scalars and escapes.
        cfg.raw_mut().set_bool("state", "toolbar_visible", false);
        cfg.raw_mut().set_int("state", "win_position_x", 24);
        cfg.raw_mut().set_double("codebox", "codebox_width", 480.0);
        cfg.raw_mut()
            .set_string("state", "pick_dir_import", "/tmp/样例 目录;含分号");
        cfg.raw_mut().set_string("editor", "vte_shell", "/bin/bash");
        for (n, number) in STYLE_NUMBERS.iter().enumerate() {
            for (suffix_idx, suffix) in STYLE_SUFFIXES.iter().enumerate() {
                let key = format!("style_{number}{suffix}");
                cfg.raw_mut()
                    .set_string("colors", &key, STYLE_DEFAULTS[n][suffix_idx]);
            }
        }
        cfg.save_atomic(&dir.join("config.cfg"))
            .expect("save sample config");

        let print = PrintConfigFile::parse_str(
            "[Page Setup]\nOrientation=portrait\nMarginTop=12.7\nMarginBottom=12.7\nMarginLeft=12.7\nMarginRight=12.7\n\n[Print Settings]\nprinter=\nuse-color=true\nnumber-of-copies=1\nduplex=none\n",
        )
        .expect("parse sample print");
        print
            .save_atomic(&dir.join("print.cfg"))
            .expect("save sample print");
    }

    // --- file load/save roundtrip through disk --------------------------------

    #[test]
    fn config_load_save_roundtrip_on_disk() {
        let dir = unique_tmp_dir("ct-config-disk");
        let path = dir.join("config.cfg");
        let mut original = ConfigFile::parse_str(
            "[state]\n# a comment\ntoolbar_visible=true\nwin_position_x=12\n",
        )
        .expect("parse");
        original
            .raw_mut()
            .set_string("proxy", "proxy_username", "user");
        original.save_atomic(&path).expect("save");
        let loaded = ConfigFile::load(&path).expect("load");
        assert_eq!(loaded, original);
    }
}
