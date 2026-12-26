//! Storage markup property / value token tables.
//!
//! The 12 properties mirror upstream `CtConst::TAG_PROPERTIES`
//! (`src/ct/ct_const.h`, lines 238–250) in the exact same order. The tables
//! are the single source of truth for which attribute names and legal token
//! values `ct-format` recognises; unknown names and values are tolerated at
//! parse time and treated as defaults.

/// Upstream `CtConst::TAG_PROPERTIES`, order preserved byte-for-byte:
/// `weight, foreground, background, style, underline, strikethrough, scale,
/// invisible, family, justification, link, indent`.
pub const TAG_PROPERTIES: [&str; 12] = [
    "weight",
    "foreground",
    "background",
    "style",
    "underline",
    "strikethrough",
    "scale",
    "invisible",
    "family",
    "justification",
    "link",
    "indent",
];

/// The four persisted link prefixes (`CtConst::LINK_TYPE_*`):
/// `webs`, `node`, `fold`, `file`.
pub const LINK_TYPES: [&str; 4] = ["webs", "node", "fold", "file"];

/// One property together with its legal enumeration token values.
///
/// `values` lists the upstream canonical tokens; the parse side additionally
/// tolerates `"1"` for `strikethrough`/`invisible` (case-insensitive `"true"`
/// and `"1"`), and `invisible` additionally accepts the `h1`..`h6` heading
/// tokens already listed below. A token absent from this table is not "illegal"
/// at parse time: unknown values are tolerated and fall back to the default
/// (see the markup normalization rules).
///
/// Free-form properties keep an empty `values` list:
/// - `foreground` / `background`: a 12-hex-digit (`#rrrrrrrrrrrr`) or
///   6-hex-digit (`#rrggbb`) colour string, kept raw.
/// - `indent`: an optional leading `+` followed by a non-negative decimal
///   `u32` (e.g. `1`, `+2`).
/// - `link`: a raw link property value, structured via
///   [`crate::LinkTarget`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenDef {
    /// Property name as written in the markup.
    pub property: &'static str,
    /// Upstream canonical enumeration token values; empty for free-form
    /// properties. The parse side accepts the extra tolerances documented on
    /// [`TokenDef`] above.
    pub values: &'static [&'static str],
}

/// Full token table, in [`TAG_PROPERTIES`] order.
pub fn token_table() -> &'static [TokenDef] {
    &[
        TokenDef {
            property: "weight",
            values: &["heavy"],
        },
        TokenDef {
            property: "foreground",
            values: &[],
        },
        TokenDef {
            property: "background",
            values: &[],
        },
        TokenDef {
            property: "style",
            values: &["italic"],
        },
        TokenDef {
            property: "underline",
            values: &["single"],
        },
        TokenDef {
            property: "strikethrough",
            values: &["true"],
        },
        TokenDef {
            property: "scale",
            values: &["h1", "h2", "h3", "h4", "h5", "h6", "small", "sup", "sub"],
        },
        TokenDef {
            property: "invisible",
            values: &["true", "h1", "h2", "h3", "h4", "h5", "h6"],
        },
        TokenDef {
            property: "family",
            values: &["monospace"],
        },
        TokenDef {
            property: "justification",
            values: &["left", "right", "center", "fill"],
        },
        TokenDef {
            property: "link",
            values: &[],
        },
        TokenDef {
            property: "indent",
            values: &[],
        },
    ]
}
