//! Preference value types, string validation rules and error type.
//!
//! The pure logic layer carries every control value through [`PrefValue`];
//! no GPUI view type leaks into this module. Validation rules mirror the
//! upstream `CtPrefDlg` entry points and `config-keys.md` §2.4/§2.8.

use crate::theme::Color;
use thiserror::Error;

/// String-valued control validation rule (display-free; does not parse Pango
/// descriptions, file existence or any other view-layer concern).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringRule {
    /// Arbitrary UTF-8 text.
    FreeText,
    /// Pango font description; non-empty accepted (syntax checked by the view).
    FontDescription,
    /// Directory path text entry; non-empty required.
    DirPath,
    /// Executable / shell path text entry; non-empty required.
    ExecPath,
    /// Character set (may be empty, upstream keeps the empty-set semantics).
    CharSet,
    /// Command action template with a `%s` placeholder; non-empty required.
    ActionTemplate,
    /// `strftime` timestamp format; arbitrary UTF-8 accepted.
    RegexpTimestamp,
}

/// Control kind; drives validation and the view-layer widget selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PrefKind {
    Bool,
    Int {
        min: i64,
        max: i64,
    },
    Double {
        min: f64,
        max: f64,
    },
    Enum {
        options: &'static [(&'static str, &'static str)],
    },
    String {
        rule: StringRule,
    },
    Color,
    Font,
    DirPath,
    ExecPath,
    CharSet,
    ActionTemplate,
    ScalableTag,
    StringMap,
    ToolbarList,
}

/// Control value carried through the read/validate/write path.
#[derive(Debug, Clone, PartialEq)]
pub enum PrefValue {
    Bool(bool),
    Int(i64),
    Double(f64),
    String(String),
    Color(Color),
    Font(String),
    List(Vec<String>),
    Map(Vec<(String, String)>),
}

impl PrefValue {
    /// Bool accessor; returns `None` when the variant does not match.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            PrefValue::Bool(v) => Some(*v),
            _ => None,
        }
    }

    /// Int accessor; returns `None` when the variant does not match.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            PrefValue::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// String accessor for string/Font variants; returns `None` otherwise.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            PrefValue::String(v) | PrefValue::Font(v) => Some(v.as_str()),
            _ => None,
        }
    }
}

/// Failure reported by the preference model / controller.
///
/// All variants are `Send + Sync + 'static` and carry no panic path.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PrefError {
    /// Item id is not present in the static descriptor table.
    #[error("unknown preference item: {0}")]
    UnknownItem(String),

    /// Numeric value is outside the documented range.
    #[error("item {item}: value out of range [{min}, {max}]")]
    OutOfRange {
        /// Item id.
        item: String,
        /// Inclusive lower bound.
        min: String,
        /// Inclusive upper bound.
        max: String,
    },

    /// Value is rejected by the item's rule (enum membership, non-empty, ...).
    #[error("item {0}: invalid value: {1}")]
    InvalidValue(String, String),

    /// Value could not be parsed into the target type.
    #[error("item {0}: parse failed: {1}")]
    Parse(String, String),

    /// Supplied variant does not match the control kind.
    #[error("item {0}: kind mismatch")]
    KindMismatch(String),

    /// Item is hidden by its dependency and must not be written.
    #[error("item {0}: hidden by dependency")]
    HiddenByDependency(String),
}

/// Restart reason bit mask, aligned with upstream `CtPrefDlg::RESTART_REASON`
/// (`ct_pref_dlg.h:56-64`). The pure layer only accumulates the mask; the
/// adapter decides whether to prompt for a restart and applies immediate
/// changes itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RestartFlags(u32);

impl RestartFlags {
    pub const MONOSPACE: RestartFlags = RestartFlags(1 << 0);
    pub const EMBFILE_SIZE: RestartFlags = RestartFlags(1 << 1);
    pub const SHOW_EMBFILE_NAME: RestartFlags = RestartFlags(1 << 2);
    pub const LINKS: RestartFlags = RestartFlags(1 << 3);
    pub const ANCHOR_SIZE: RestartFlags = RestartFlags(1 << 4);
    pub const COLOR: RestartFlags = RestartFlags(1 << 5);
    pub const SCALABLE_TAGS: RestartFlags = RestartFlags(1 << 6);
    pub const LANG: RestartFlags = RestartFlags(1 << 7);
    pub const SHORTCUT: RestartFlags = RestartFlags(1 << 8);
    pub const CODEBOX_AUTORESIZE: RestartFlags = RestartFlags(1 << 9);
    pub const TREE_NODE_WRAP: RestartFlags = RestartFlags(1 << 10);
    pub const DEBUG_LOG: RestartFlags = RestartFlags(1 << 11);
    pub const CURSOR_BLINK: RestartFlags = RestartFlags(1 << 12);
    pub const MENUBAR_IN_TITLEBAR: RestartFlags = RestartFlags(1 << 13);
    pub const OVERLAY_SCROLL: RestartFlags = RestartFlags(1 << 14);
    pub const MENUS_TOOLTIPS: RestartFlags = RestartFlags(1 << 15);
    pub const TEXT_MARGIN: RestartFlags = RestartFlags(1 << 16);

    /// Empty mask (immediate-effect item).
    pub const NONE: RestartFlags = RestartFlags(0);

    /// Bitwise OR of two masks.
    pub fn union(self, other: RestartFlags) -> RestartFlags {
        RestartFlags(self.0 | other.0)
    }

    /// Whether any bit is set.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Raw bit value (tests / diagnostics).
    pub fn bits(self) -> u32 {
        self.0
    }
}
