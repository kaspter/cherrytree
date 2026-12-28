//! Preference model: reads current values from a working [`ConfigFile`],
//! validates writes against the descriptor, and holds the delta until the
//! controller commits. The model never touches disk; persistence is the
//! adapter's job.

use super::registry::{PrefItem, default_value};
use super::value::{PrefError, PrefKind, PrefValue};
use crate::theme::Color;
use ct_storage::config::ConfigFile;

/// Working copy of the user configuration for the preferences dialog.
pub struct PrefModel {
    config: ConfigFile,
}

impl PrefModel {
    /// Wrap an existing config file as the working copy.
    pub fn new(config: ConfigFile) -> Self {
        Self { config }
    }

    /// Documented default for an item (from `config-keys.md` §3).
    pub fn default_of(item: &PrefItem) -> PrefValue {
        default_value(item)
    }

    /// Read the current value; a missing or illegal value falls back to the
    /// documented default (upstream `_populate_*` tolerance).
    pub fn read(&self, item: &PrefItem) -> Result<PrefValue, PrefError> {
        let raw = self.config.raw().get_raw(item.group, item.key);
        let value = match item.kind {
            PrefKind::Bool => {
                let default = default_bool(item.default);
                PrefValue::Bool(self.config.raw().get_bool_or(item.group, item.key, default))
            }
            PrefKind::Int { .. } => {
                let default = item.default.trim().parse().unwrap_or(0);
                let parsed = self
                    .config
                    .raw()
                    .get_int_or(item.group, item.key, default)
                    .unwrap_or(default);
                PrefValue::Int(parsed)
            }
            PrefKind::Double { .. } => {
                let default = item.default.trim().parse().unwrap_or(0.0);
                let parsed = self
                    .config
                    .raw()
                    .get_double_or(item.group, item.key, default)
                    .unwrap_or(default);
                PrefValue::Double(parsed)
            }
            PrefKind::Enum { options } => {
                let raw = raw.unwrap_or("").trim().to_string();
                let valid = options.is_empty() || options.iter().any(|(value, _)| *value == raw);
                if raw.is_empty() || !valid {
                    default_value(item)
                } else {
                    PrefValue::String(raw)
                }
            }
            PrefKind::Color => raw
                .filter(|s| !s.trim().is_empty())
                .and_then(Color::parse)
                .map(PrefValue::Color)
                .unwrap_or_else(|| default_value(item)),
            PrefKind::StringMap => self.read_map(item.group),
            PrefKind::ToolbarList => match raw {
                Some(raw) => PrefValue::List(
                    raw.split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect(),
                ),
                None => PrefValue::List(Vec::new()),
            },
            PrefKind::String { .. }
            | PrefKind::CharSet
            | PrefKind::ActionTemplate
            | PrefKind::ScalableTag => PrefValue::String(raw.unwrap_or(item.default).to_string()),
            PrefKind::Font | PrefKind::DirPath | PrefKind::ExecPath => {
                PrefValue::Font(raw.unwrap_or(item.default).to_string())
            }
        };
        Ok(value)
    }

    /// Validate a value without changing the working copy.
    pub fn validate(&self, item: &PrefItem, value: &PrefValue) -> Result<(), PrefError> {
        match item.kind {
            PrefKind::Bool => expect(value.as_bool().is_some(), item),
            PrefKind::Int { min, max } => {
                let v = value
                    .as_int()
                    .ok_or_else(|| PrefError::KindMismatch(item.id.to_string()))?;
                if v < min || v > max {
                    return Err(PrefError::OutOfRange {
                        item: item.id.to_string(),
                        min: min.to_string(),
                        max: max.to_string(),
                    });
                }
                Ok(())
            }
            PrefKind::Double { min, max } => {
                let v = expect_double(value, item)?;
                if v < min || v > max {
                    return Err(PrefError::OutOfRange {
                        item: item.id.to_string(),
                        min: format!("{min}"),
                        max: format!("{max}"),
                    });
                }
                Ok(())
            }
            PrefKind::Enum { options } => {
                let v = expect_str(value, item)?;
                if !options.is_empty() && !options.iter().any(|(value, _)| *value == v) {
                    return Err(PrefError::InvalidValue(
                        item.id.to_string(),
                        format!(
                            "{v:?} is not one of {:?}",
                            options.iter().map(|(v, _)| *v).collect::<Vec<_>>()
                        ),
                    ));
                }
                Ok(())
            }
            PrefKind::String { rule } => validate_rule(item, value, rule_is_free(&rule)),
            PrefKind::CharSet => {
                // Char sets may be empty upstream; any UTF-8 string accepted.
                expect_str(value, item).map(|_| ())
            }
            PrefKind::ActionTemplate => {
                let v = expect_str(value, item)?;
                if v.trim().is_empty() {
                    return Err(PrefError::InvalidValue(
                        item.id.to_string(),
                        "action template must not be empty".to_string(),
                    ));
                }
                Ok(())
            }
            PrefKind::Color => expect(value.is_color(), item),
            PrefKind::Font => {
                let v = expect_str(value, item)?;
                if v.trim().is_empty() {
                    Err(PrefError::InvalidValue(
                        item.id.to_string(),
                        "font description must not be empty".to_string(),
                    ))
                } else {
                    Ok(())
                }
            }
            PrefKind::DirPath | PrefKind::ExecPath => {
                let v = expect_str(value, item)?;
                if v.trim().is_empty() {
                    Err(PrefError::InvalidValue(
                        item.id.to_string(),
                        "path must not be empty".to_string(),
                    ))
                } else {
                    Ok(())
                }
            }
            PrefKind::ScalableTag => {
                let v = expect_str(value, item)?;
                let fields: Vec<&str> = v.split(';').collect();
                if fields.len() != 6 {
                    return Err(PrefError::InvalidValue(
                        item.id.to_string(),
                        "expected scale;foreground;background;bold;italic;underline".to_string(),
                    ));
                }
                Ok(())
            }
            PrefKind::StringMap => match value {
                PrefValue::Map(entries) => {
                    for (key, value) in entries {
                        if key.trim().is_empty() {
                            return Err(PrefError::InvalidValue(
                                item.id.to_string(),
                                "map key must not be empty".to_string(),
                            ));
                        }
                        if value.trim().is_empty() {
                            return Err(PrefError::InvalidValue(
                                item.id.to_string(),
                                format!("map entry {key:?} must not be empty"),
                            ));
                        }
                    }
                    Ok(())
                }
                _ => Err(PrefError::KindMismatch(item.id.to_string())),
            },
            PrefKind::ToolbarList => match value {
                PrefValue::List(_) => Ok(()),
                _ => Err(PrefError::KindMismatch(item.id.to_string())),
            },
        }
    }

    /// Validate and write the value into the working copy; no disk write.
    pub fn write(&mut self, item: &PrefItem, value: PrefValue) -> Result<(), PrefError> {
        self.validate(item, &value)?;
        match value {
            PrefValue::Bool(v) => self.config.raw_mut().set_bool(item.group, item.key, v),
            PrefValue::Int(v) => self.config.raw_mut().set_int(item.group, item.key, v),
            PrefValue::Double(v) => self.config.raw_mut().set_double(item.group, item.key, v),
            PrefValue::String(v) | PrefValue::Font(v) => {
                self.config.raw_mut().set_string(item.group, item.key, &v);
            }
            PrefValue::Color(color) => {
                self.config
                    .raw_mut()
                    .set_string(item.group, item.key, &color.to_hex());
            }
            PrefValue::List(items) => {
                let joined = items.join(",");
                self.config
                    .raw_mut()
                    .set_string(item.group, item.key, &joined);
            }
            PrefValue::Map(entries) => self.write_map(item.group, entries),
        }
        Ok(())
    }

    /// Remove the persisted key; the next read returns the documented default.
    pub fn reset_item(&mut self, item: &PrefItem) -> Result<(), PrefError> {
        let _ = self
            .config
            .raw_mut()
            .remove_raw(item.group, item.key)
            .map_err(|source| PrefError::Parse(item.id.to_string(), source.to_string()))?;
        Ok(())
    }

    /// Access the underlying working copy (adapter calls `save_atomic`).
    pub fn config(&self) -> &ConfigFile {
        &self.config
    }

    /// Mutable access to the underlying working copy.
    pub fn config_mut(&mut self) -> &mut ConfigFile {
        &mut self.config
    }

    fn read_map(&self, group: &str) -> PrefValue {
        let entries: Vec<(String, String)> = self
            .config
            .raw()
            .keys(group)
            .map(|keys| {
                keys.filter_map(|key| {
                    self.config
                        .raw()
                        .get_raw(group, key)
                        .map(|value| (key.to_string(), value.to_string()))
                })
                .collect()
            })
            .unwrap_or_default();
        PrefValue::Map(entries)
    }

    fn write_map(&mut self, group: &str, entries: Vec<(String, String)>) {
        let existing: Vec<String> = self
            .config
            .raw()
            .keys(group)
            .map(|keys| keys.map(str::to_string).collect())
            .unwrap_or_default();
        for key in existing {
            let _ = self.config.raw_mut().remove_raw(group, &key);
        }
        for (key, value) in entries {
            self.config.raw_mut().set_string(group, &key, &value);
        }
    }
}

fn default_bool(raw: &str) -> bool {
    raw == "true" || raw == "1"
}

fn rule_is_free(rule: &super::value::StringRule) -> bool {
    matches!(
        rule,
        super::value::StringRule::FreeText | super::value::StringRule::RegexpTimestamp
    )
}

fn validate_rule(item: &PrefItem, value: &PrefValue, free: bool) -> Result<(), PrefError> {
    let v = expect_str(value, item)?;
    if !free && v.trim().is_empty() {
        Err(PrefError::InvalidValue(
            item.id.to_string(),
            "value must not be empty".to_string(),
        ))
    } else {
        Ok(())
    }
}

fn expect(ok: bool, item: &PrefItem) -> Result<(), PrefError> {
    if ok {
        Ok(())
    } else {
        Err(PrefError::KindMismatch(item.id.to_string()))
    }
}

fn expect_str<'a>(value: &'a PrefValue, item: &PrefItem) -> Result<&'a str, PrefError> {
    match value {
        PrefValue::String(v) | PrefValue::Font(v) => Ok(v.as_str()),
        _ => Err(PrefError::KindMismatch(item.id.to_string())),
    }
}

fn expect_double(value: &PrefValue, item: &PrefItem) -> Result<f64, PrefError> {
    match value {
        PrefValue::Double(v) => Ok(*v),
        _ => Err(PrefError::KindMismatch(item.id.to_string())),
    }
}

impl PrefValue {
    fn is_color(&self) -> bool {
        matches!(self, PrefValue::Color(_))
    }
}
