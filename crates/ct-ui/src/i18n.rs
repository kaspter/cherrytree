//! Pure-Rust i18n catalog and resolver (spec T6.5, `docs/rust/spec/i18n.md` v1.0).
//!
//! This module implements the v1 subset without any gettext/libintl/fluent
//! binding: a hand-written `.po` subset parser, a compile-time embedded
//! `zh_CN.po` catalog via [`include_str!`], English msgid identity fallback,
//! and positional `%s` / `%d` formatting. It stays display-free: the only
//! process state it reads is environment variables, behind the [`EnvLookup`]
//! trait so headless tests can inject a fixed mapping.
//!
//! Deferred (spec §10): plural forms, msgctxt, indexed placeholders (`%1$s`),
//! `.mo` compilation, runtime catalog reload, the remaining language catalogs,
//! and the language-selection preferences UI.

use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Locale resolution
// ---------------------------------------------------------------------------

/// v1 recognized language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    /// English (msgid identity fallback catalog).
    En,
    /// Simplified Chinese (embedded `zh_CN` catalog).
    ZhCn,
    /// Other language; v1 falls back to English.
    Other,
}

/// Environment variable lookup abstraction (injectable for headless tests).
pub trait EnvLookup {
    /// Return the value of `key`, or `None` when unset / inaccessible.
    fn var(&self, key: &str) -> Option<String>;
}

/// Standard process environment implementation (`std::env::var`; missing /
/// invalid values return `None`).
pub struct StdEnv;

impl EnvLookup for StdEnv {
    fn var(&self, key: &str) -> Option<String> {
        std::env::var(key).ok()
    }
}

/// Resolve a raw locale string into a [`Locale`].
///
/// Trims the `.charset` suffix and `@euro` modifier, lowercases, and groups by
/// the primary language subtag. `C` / `POSIX` / anything unrecognized map to
/// [`Locale::Other`].
fn classify_locale(raw: &str) -> Locale {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Locale::Other;
    }
    let without_charset = trimmed.split('.').next().unwrap_or("");
    let without_modifier = without_charset.split('@').next().unwrap_or("");
    let primary = without_modifier.split(['_', '-']).next().unwrap_or("");
    match primary {
        "zh" => Locale::ZhCn,
        "en" => Locale::En,
        _ => Locale::Other,
    }
}

/// Resolve the active locale.
///
/// Priority (frozen spec §3.1): explicit override, then `LC_ALL`, then
/// `LC_MESSAGES`, then `LANG`. An empty string is treated as unset;
/// resolution never panics, falling back to [`Locale::Other`].
pub fn resolve_locale(override_locale: Option<&str>, env: &dyn EnvLookup) -> Locale {
    let raw = override_locale
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .or_else(|| env.var("LC_ALL").filter(|value| !value.is_empty()))
        .or_else(|| env.var("LC_MESSAGES").filter(|value| !value.is_empty()))
        .or_else(|| env.var("LANG").filter(|value| !value.is_empty()));
    match raw {
        Some(raw) => classify_locale(&raw),
        None => Locale::Other,
    }
}

// ---------------------------------------------------------------------------
// Catalog and `.po` subset parser
// ---------------------------------------------------------------------------

/// A parsed translation catalog: msgid → translated string.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    entries: HashMap<String, String>,
}

/// `.po` parse failure: malformed structure (unterminated quote, unrecognized
/// line where a string entry was expected, ...).
#[derive(Debug, thiserror::Error)]
pub enum PoParseError {
    /// Invalid catalog entry at the given 1-based line number.
    #[error("po parse error at line {line}: {reason}")]
    Invalid {
        /// 1-based source line number.
        line: usize,
        /// Human-readable diagnostic.
        reason: String,
    },
}

impl Catalog {
    /// Look up the translation; missing entries, empty translations and fuzzy
    /// entries fall back to the msgid.
    pub fn translate<'a>(&'a self, msgid: &'a str) -> &'a str {
        self.entries.get(msgid).map(String::as_str).unwrap_or(msgid)
    }

    /// Number of translated entries in the catalog (diagnostics / tests).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the catalog holds no translated entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Strip a leading `keyword` followed by spaces/tabs from a line.
fn strip_keyword<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(keyword)?;
    Some(rest.trim_start_matches([' ', '\t']))
}

/// Decode a `.po` quoted string literal body (between the outer quotes).
fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => {
                // Unknown escape sequence: keep the backslash plus the character
                // (tolerant upstream-aligned behavior; spec §4.1).
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Extract the decoded literal from a `"..."` token (keyword remainder or a
/// bare continuation line).
fn parse_literal(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let open = trimmed.find('"')?;
    let close = trimmed.rfind('"')?;
    if close <= open {
        return None;
    }
    Some(unescape(&trimmed[open + 1..close]))
}

/// Commit one parsed entry into the catalog.
fn commit_entry(
    entries: &mut HashMap<String, String>,
    msgid_parts: &[String],
    msgstr_parts: &[String],
    fuzzy: bool,
    skipped: bool,
) {
    if fuzzy || skipped {
        return;
    }
    let msgid = msgid_parts.concat();
    if msgid.is_empty() {
        // Header entry (`msgid ""`); never queryable.
        return;
    }
    let msgstr = msgstr_parts.concat();
    if msgstr.is_empty() {
        // Untranslated: translate() falls back to the msgid.
        return;
    }
    entries.insert(msgid, msgstr);
}

/// Parse a `.po` text in the v1 subset.
///
/// Header entries are ignored; comment lines are skipped; continuation
/// literals are concatenated; escapes are decoded; fuzzy entries are not
/// stored; repeated msgids are overwritten by the later one.
pub fn parse_po(input: &str) -> Result<Catalog, PoParseError> {
    let mut entries: HashMap<String, String> = HashMap::new();

    let mut msgid_parts: Vec<String> = Vec::new();
    let mut msgstr_parts: Vec<String> = Vec::new();
    let mut in_msgstr = false;
    let mut have_msgid = false;
    let mut pending_fuzzy = false;
    let mut skipped = false;

    for (line_no, raw_line) in input.lines().enumerate() {
        let line_no = line_no + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        // Comment lines: `#`, `#.`, `#:`, `#,`, `# |` ...
        if line.starts_with('#') {
            if line.contains("fuzzy") {
                pending_fuzzy = true;
            }
            continue;
        }

        // v1 does not parse msgctxt / plural forms; skip such entries.
        if line.starts_with("msgctxt") || line.starts_with("msgid_plural") {
            skipped = true;
            continue;
        }

        if let Some(rest) = strip_keyword(line, "msgid") {
            // Commit the previous entry before opening a new one.
            commit_entry(
                &mut entries,
                &msgid_parts,
                &msgstr_parts,
                pending_fuzzy,
                skipped,
            );
            msgid_parts.clear();
            msgstr_parts.clear();
            in_msgstr = false;
            have_msgid = true;
            skipped = false;
            if let Some(literal) = parse_literal(rest) {
                msgid_parts.push(literal);
            }
            continue;
        }

        if let Some(rest) = strip_keyword(line, "msgstr") {
            in_msgstr = true;
            if let Some(literal) = parse_literal(rest) {
                msgstr_parts.push(literal);
            }
            continue;
        }

        if line.starts_with('"') {
            let literal = parse_literal(line).ok_or(PoParseError::Invalid {
                line: line_no,
                reason: "unterminated quoted string".to_owned(),
            })?;
            if in_msgstr {
                msgstr_parts.push(literal);
            } else if have_msgid {
                msgid_parts.push(literal);
            }
            continue;
        }

        return Err(PoParseError::Invalid {
            line: line_no,
            reason: format!("unrecognized line: {line}"),
        });
    }

    commit_entry(
        &mut entries,
        &msgid_parts,
        &msgstr_parts,
        pending_fuzzy,
        skipped,
    );
    Ok(Catalog { entries })
}

// ---------------------------------------------------------------------------
// Assembled i18n context
// ---------------------------------------------------------------------------

/// Assembled i18n context: active locale plus its effective catalog.
#[derive(Debug, Clone)]
pub struct I18n {
    /// Resolved active locale.
    pub locale: Locale,
    catalog: Catalog,
}

impl I18n {
    /// Resolve the locale from an optional override and the environment, then
    /// load the embedded `zh_CN` catalog for [`Locale::ZhCn`]; other locales
    /// keep an empty identity catalog.
    ///
    /// A failure to parse the embedded resource is returned as
    /// [`PoParseError`]; production paths never panic on it.
    pub fn new(override_locale: Option<&str>, env: &dyn EnvLookup) -> Result<Self, PoParseError> {
        let locale = resolve_locale(override_locale, env);
        let catalog = match locale {
            Locale::ZhCn => parse_po(include_str!("../assets/po/zh_CN.po"))?,
            _ => Catalog::default(),
        };
        Ok(Self { locale, catalog })
    }

    /// Number of translated entries in the active catalog (diagnostics / tests).
    pub fn catalog_len(&self) -> usize {
        self.catalog.len()
    }

    /// Translate a msgid; missing translations fall back to the msgid (owned).
    pub fn tr(&self, msgid: &str) -> String {
        match self.locale {
            Locale::ZhCn => self.catalog.translate(msgid).to_owned(),
            _ => msgid.to_owned(),
        }
    }

    /// Translate then substitute positional `%s` / `%d` placeholders in
    /// appearance order. Missing arguments leave the placeholder in place;
    /// surplus arguments are ignored. Unrecognized `%` sequences are kept
    /// verbatim.
    pub fn tr_fmt(&self, msgid: &str, args: &[&str]) -> String {
        let base = self.tr(msgid);
        format_positionally(&base, args)
    }
}

/// Substitute positional placeholders in `text`; shared by [`I18n::tr_fmt`].
fn format_positionally(text: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut arg_index = 0usize;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        match chars.peek().copied() {
            Some(placeholder @ ('s' | 'd')) => {
                chars.next();
                match args.get(arg_index) {
                    Some(arg) => out.push_str(arg),
                    None => {
                        // Keep the placeholder verbatim when arguments run out.
                        out.push('%');
                        out.push(placeholder);
                    }
                }
                arg_index += 1;
            }
            _ => out.push('%'),
        }
    }
    out
}
