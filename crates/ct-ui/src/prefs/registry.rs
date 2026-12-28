//! Static preference descriptor table: 12 pages aligned with the upstream
//! `CtPrefDlg` notebook (`ct_pref_dlg.cc:80-91`).
//!
//! The table maps every configurable key exposed by the dialog to its control
//! kind, documented default, restart-reason bit and optional dependency. Key
//! names, types and defaults follow `docs/rust/spec/config-keys.md` §3; this
//! module does not introduce new persistent keys.

use super::value::{PrefKind, PrefValue, RestartFlags, StringRule};
use crate::theme::Color;

/// A static descriptor for one dialog control.
#[derive(Debug, Clone, Copy)]
pub struct PrefItem {
    /// Stable item id (`<group>.<key>`), globally unique.
    pub id: &'static str,
    /// GKeyFile group name.
    pub group: &'static str,
    /// Persisted key name (verbatim from `config-keys.md` §3).
    pub key: &'static str,
    /// Upstream frame label (mnemonic marker stripped).
    pub label: &'static str,
    /// Control kind.
    pub kind: PrefKind,
    /// Restart-reason bits; [`RestartFlags::NONE`] means immediate effect.
    pub restart: RestartFlags,
    /// Item id of the boolean dependency; `None` when always visible.
    pub depends_on: Option<&'static str>,
    /// Hint / placeholder text (may be empty).
    pub hint: &'static str,
    /// Documented default raw value (interpreted by kind in [`default_value`]).
    pub default: &'static str,
}

/// A labeled group of controls on one page.
#[derive(Debug, Clone, Copy)]
pub struct PrefGroup {
    pub label: &'static str,
    pub items: &'static [PrefItem],
}

/// One notebook page.
#[derive(Debug, Clone, Copy)]
pub struct PrefPage {
    pub id: &'static str,
    pub label: &'static str,
    pub groups: &'static [PrefGroup],
}

const fn bool_item(
    id: &'static str,
    group: &'static str,
    key: &'static str,
    label: &'static str,
    default: &'static str,
) -> PrefItem {
    PrefItem {
        id,
        group,
        key,
        label,
        kind: PrefKind::Bool,
        restart: RestartFlags::NONE,
        depends_on: None,
        hint: "",
        default,
    }
}

/// Build the documented [`PrefValue`] for an item from its raw default.
pub fn default_value(item: &PrefItem) -> PrefValue {
    match item.kind {
        PrefKind::Bool => PrefValue::Bool(item.default == "true" || item.default == "1"),
        PrefKind::Int { .. } => PrefValue::Int(item.default.trim().parse().unwrap_or(0)),
        PrefKind::Double { .. } => PrefValue::Double(item.default.trim().parse().unwrap_or(0.0)),
        PrefKind::Enum { .. }
        | PrefKind::String { .. }
        | PrefKind::CharSet
        | PrefKind::ActionTemplate
        | PrefKind::ScalableTag => PrefValue::String(item.default.to_string()),
        PrefKind::Font | PrefKind::DirPath | PrefKind::ExecPath => {
            PrefValue::Font(item.default.to_string())
        }
        PrefKind::Color => Color::parse(item.default)
            .map(PrefValue::Color)
            .unwrap_or(PrefValue::Color(Color::DEFAULT_BG)),
        PrefKind::StringMap => PrefValue::Map(Vec::new()),
        PrefKind::ToolbarList => PrefValue::List(Vec::new()),
    }
}

/// Page 1: Text and Code (`[editor]`).
static PAGE_TEXT_CODE: PrefPage = PrefPage {
    id: "text_n_code",
    label: "Text and Code",
    groups: &[PrefGroup {
        label: "Text Editor",
        items: &[
            PrefItem {
                id: "editor.auto_indent",
                group: "editor",
                key: "auto_indent",
                label: "Auto Indent",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "editor.cursor_blink",
                group: "editor",
                key: "cursor_blink",
                label: "Cursor Blink",
                kind: PrefKind::Enum {
                    options: &[("0", "Off"), ("1", "On"), ("2", "System Theme")],
                },
                restart: RestartFlags::CURSOR_BLINK,
                depends_on: None,
                hint: "",
                default: "2",
            },
            PrefItem {
                id: "editor.h_rule",
                group: "editor",
                key: "h_rule",
                label: "Horizontal Rule",
                kind: PrefKind::String {
                    rule: StringRule::FreeText,
                },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~",
            },
            PrefItem {
                id: "editor.line_wrapping",
                group: "editor",
                key: "line_wrapping",
                label: "Line Wrapping",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "editor.relative_wrapped_space",
                group: "editor",
                key: "relative_wrapped_space",
                label: "Relative Wrapped Space",
                kind: PrefKind::Int { min: 0, max: 100 },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "50",
            },
            PrefItem {
                id: "editor.scroll_beyond_last_line",
                group: "editor",
                key: "scroll_beyond_last_line",
                label: "Scroll Beyond Last Line",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "editor.selword_chars",
                group: "editor",
                key: "selword_chars",
                label: "Word Selection Characters",
                kind: PrefKind::CharSet,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "_.-@",
            },
            PrefItem {
                id: "editor.show_line_numbers",
                group: "editor",
                key: "show_line_numbers",
                label: "Show Line Numbers",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "editor.space_around_lines",
                group: "editor",
                key: "space_around_lines",
                label: "Space Around Lines",
                kind: PrefKind::Int { min: 0, max: 100 },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "0",
            },
            PrefItem {
                id: "editor.spaces_instead_tabs",
                group: "editor",
                key: "spaces_instead_tabs",
                label: "Use Spaces Instead of Tabs",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "editor.tabs_width",
                group: "editor",
                key: "tabs_width",
                label: "Tabs Width",
                kind: PrefKind::Int { min: 1, max: 16 },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "4",
            },
            PrefItem {
                id: "editor.txt_margin_left",
                group: "editor",
                key: "txt_margin_left",
                label: "Text Margin Left",
                kind: PrefKind::Int { min: 0, max: 100 },
                restart: RestartFlags::TEXT_MARGIN,
                depends_on: None,
                hint: "",
                default: "7",
            },
            PrefItem {
                id: "editor.txt_margin_right",
                group: "editor",
                key: "txt_margin_right",
                label: "Text Margin Right",
                kind: PrefKind::Int { min: 0, max: 100 },
                restart: RestartFlags::TEXT_MARGIN,
                depends_on: None,
                hint: "",
                default: "7",
            },
            PrefItem {
                id: "editor.timestamp_format",
                group: "editor",
                key: "timestamp_format",
                label: "Timestamp Format",
                kind: PrefKind::String {
                    rule: StringRule::RegexpTimestamp,
                },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "%Y/%m/%d - %H:%M",
                default: "%Y/%m/%d - %H:%M",
            },
            PrefItem {
                id: "editor.wrapping_indent",
                group: "editor",
                key: "wrapping_indent",
                label: "Wrapping Indent",
                kind: PrefKind::Int { min: -50, max: 100 },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "-14",
            },
        ],
    }],
};

/// Page 2: Rich Text.
static PAGE_RICH_TEXT: PrefPage = PrefPage {
    id: "rich_text",
    label: "Rich Text",
    groups: &[PrefGroup {
        label: "Rich Text",
        items: &[
            PrefItem {
                id: "editor.rt_highl_curr_line",
                group: "editor",
                key: "rt_highl_curr_line",
                label: "Highlight Current Line",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "editor.rt_highl_match_bra",
                group: "editor",
                key: "rt_highl_match_bra",
                label: "Highlight Matching Brackets",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "editor.rt_show_white_spaces",
                group: "editor",
                key: "rt_show_white_spaces",
                label: "Show White Spaces",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "editor.enable_spell_check",
                group: "editor",
                key: "enable_spell_check",
                label: "Enable Spell Check",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "editor.spell_check_lang",
                group: "editor",
                key: "spell_check_lang",
                label: "Spell Check Language",
                kind: PrefKind::String {
                    rule: StringRule::FreeText,
                },
                restart: RestartFlags::LANG,
                depends_on: Some("editor.enable_spell_check"),
                hint: "Language code",
                default: "",
            },
            PrefItem {
                id: "editor.camelcase_autolink",
                group: "editor",
                key: "camelcase_autolink",
                label: "Camel Case Auto Link",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "editor.url_autolink",
                group: "editor",
                key: "url_autolink",
                label: "URL Auto Link",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "editor.triple_click_paragraph",
                group: "editor",
                key: "triple_click_paragraph",
                label: "Triple Click Selects Paragraph",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "codebox.codebox_auto_resize_w",
                group: "codebox",
                key: "codebox_auto_resize_w",
                label: "Codebox Auto Resize Width",
                kind: PrefKind::Bool,
                restart: RestartFlags::CODEBOX_AUTORESIZE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "codebox.codebox_auto_resize_h",
                group: "codebox",
                key: "codebox_auto_resize_h",
                label: "Codebox Auto Resize Height",
                kind: PrefKind::Bool,
                restart: RestartFlags::CODEBOX_AUTORESIZE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "codebox.codebox_with_toolbar",
                group: "codebox",
                key: "codebox_with_toolbar",
                label: "Codebox With Toolbar",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "editor.embfile_icon_size",
                group: "editor",
                key: "embfile_icon_size",
                label: "Embedded File Icon Size",
                kind: PrefKind::Int { min: 16, max: 128 },
                restart: RestartFlags::EMBFILE_SIZE,
                depends_on: None,
                hint: "",
                default: "48",
            },
            PrefItem {
                id: "editor.embfile_max_size",
                group: "editor",
                key: "embfile_max_size",
                label: "Embedded File Max Size",
                kind: PrefKind::Int { min: 1, max: 1000 },
                restart: RestartFlags::EMBFILE_SIZE,
                depends_on: None,
                hint: "",
                default: "10",
            },
            PrefItem {
                id: "editor.embfile_show_filename",
                group: "editor",
                key: "embfile_show_filename",
                label: "Embedded File Show File Name",
                kind: PrefKind::Bool,
                restart: RestartFlags::SHOW_EMBFILE_NAME,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "colors.monospace_fg",
                group: "colors",
                key: "monospace_fg",
                label: "Monospace Foreground",
                kind: PrefKind::Color,
                restart: RestartFlags::COLOR,
                depends_on: None,
                hint: "",
                default: "#e0e0e0",
            },
            PrefItem {
                id: "colors.monospace_bg",
                group: "colors",
                key: "monospace_bg",
                label: "Monospace Background",
                kind: PrefKind::Color,
                restart: RestartFlags::COLOR,
                depends_on: None,
                hint: "",
                default: "#7f7f7f",
            },
            PrefItem {
                id: "editor.object_click_no_sel",
                group: "editor",
                key: "object_click_no_sel",
                label: "Object Click Without Selection",
                kind: PrefKind::Int { min: -1, max: 1 },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "-1 runtime, 0 no, 1 yes",
                default: "-1",
            },
            PrefItem {
                id: "table.table_cells_go_light",
                group: "table",
                key: "table_cells_go_light",
                label: "Table Cells Go Light Threshold",
                kind: PrefKind::Int { min: 0, max: 100 },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "25",
            },
            PrefItem {
                id: "misc.limit_undoable_steps",
                group: "misc",
                key: "limit_undoable_steps",
                label: "Undoable Steps Limit",
                kind: PrefKind::Int { min: 0, max: 1000 },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "10",
            },
        ],
    }],
};

/// Page 3: Format (scalable tags).
static PAGE_FORMAT: PrefPage = PrefPage {
    id: "format",
    label: "Format",
    groups: &[PrefGroup {
        label: "Scalable Tags",
        items: &[
            scalable_tag(
                "colors.scalable_h1",
                "scalable_h1",
                "Heading 1",
                "1728;;;0;0;0",
            ),
            scalable_tag(
                "colors.scalable_h2",
                "scalable_h2",
                "Heading 2",
                "1440;;;0;0;0",
            ),
            scalable_tag(
                "colors.scalable_h3",
                "scalable_h3",
                "Heading 3",
                "1200;;;0;0;0",
            ),
            scalable_tag(
                "colors.scalable_h4",
                "scalable_h4",
                "Heading 4",
                "1150;;;0;0;0",
            ),
            scalable_tag(
                "colors.scalable_h5",
                "scalable_h5",
                "Heading 5",
                "1100;;;0;0;0",
            ),
            scalable_tag(
                "colors.scalable_h6",
                "scalable_h6",
                "Heading 6",
                "1050;;;0;0;0",
            ),
            scalable_tag(
                "colors.scalable_small",
                "scalable_small",
                "Small",
                "833;;;0;0;0",
            ),
        ],
    }],
};

const fn scalable_tag(
    id: &'static str,
    key: &'static str,
    label: &'static str,
    default: &'static str,
) -> PrefItem {
    PrefItem {
        id,
        group: "colors",
        key,
        label,
        kind: PrefKind::ScalableTag,
        restart: RestartFlags::SCALABLE_TAGS,
        depends_on: None,
        hint: "scale;foreground;background;bold;italic;underline",
        default,
    }
}

/// Page 4: Plain Text and Code.
static PAGE_PLAIN_CODE: PrefPage = PrefPage {
    id: "plain_text_n_code",
    label: "Plain Text and Code",
    groups: &[
        PrefGroup {
            label: "Text Editor",
            items: &[
                PrefItem {
                    id: "editor.pt_highl_curr_line",
                    group: "editor",
                    key: "pt_highl_curr_line",
                    label: "Highlight Current Line",
                    kind: PrefKind::Bool,
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "true",
                },
                PrefItem {
                    id: "editor.pt_highl_match_bra",
                    group: "editor",
                    key: "pt_highl_match_bra",
                    label: "Highlight Matching Brackets",
                    kind: PrefKind::Bool,
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "true",
                },
                PrefItem {
                    id: "editor.pt_show_white_spaces",
                    group: "editor",
                    key: "pt_show_white_spaces",
                    label: "Show White Spaces",
                    kind: PrefKind::Bool,
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "true",
                },
            ],
        },
        PrefGroup {
            label: "Code Execution",
            items: &[
                PrefItem {
                    id: "editor.codexec_confirm",
                    group: "editor",
                    key: "codexec_confirm",
                    label: "Ask Confirmation Before Executing the Code",
                    kind: PrefKind::Bool,
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "true",
                },
                PrefItem {
                    id: "editor.codexec_vte",
                    group: "editor",
                    key: "codexec_vte",
                    label: "Use Internal Terminal",
                    kind: PrefKind::Bool,
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "true",
                },
                PrefItem {
                    id: "editor.vte_shell",
                    group: "editor",
                    key: "vte_shell",
                    label: "Internal Terminal Shell",
                    kind: PrefKind::ExecPath,
                    restart: RestartFlags::NONE,
                    depends_on: Some("editor.codexec_vte"),
                    hint: "",
                    default: "/bin/bash",
                },
                PrefItem {
                    id: "codexec_term.custom_codexec_term",
                    group: "codexec_term",
                    key: "custom_codexec_term",
                    label: "Terminal Run Command",
                    kind: PrefKind::ActionTemplate,
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "Command template",
                    default: "",
                },
                PrefItem {
                    id: "codexec_type.custom_codexec_type",
                    group: "codexec_type",
                    key: "custom_codexec_type",
                    label: "Code Execution Type Map",
                    kind: PrefKind::StringMap,
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "Type code → action template",
                    default: "",
                },
                PrefItem {
                    id: "codexec_ext.custom_codexec_ext",
                    group: "codexec_ext",
                    key: "custom_codexec_ext",
                    label: "Code Execution Extension Map",
                    kind: PrefKind::StringMap,
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "Extension → action template",
                    default: "",
                },
            ],
        },
    ],
};

/// Page 5: Special Characters.
static PAGE_SPECIAL_CHARS: PrefPage = PrefPage {
    id: "special_characters",
    label: "Special Characters",
    groups: &[PrefGroup {
        label: "Special Characters",
        items: &[
            PrefItem {
                id: "editor.auto_smart_quotes",
                group: "editor",
                key: "auto_smart_quotes",
                label: "Auto Smart Quotes",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "editor.chars_listbul",
                group: "editor",
                key: "chars_listbul",
                label: "Bullet Characters",
                kind: PrefKind::CharSet,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "•◇▪-→⇒",
            },
            PrefItem {
                id: "editor.chars_toc",
                group: "editor",
                key: "chars_toc",
                label: "TOC Characters",
                kind: PrefKind::CharSet,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "▸•◇▪",
            },
            PrefItem {
                id: "editor.chars_todo",
                group: "editor",
                key: "chars_todo",
                label: "Todo Characters",
                kind: PrefKind::CharSet,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "☐☑☒",
            },
            PrefItem {
                id: "editor.chars_smart_dquote",
                group: "editor",
                key: "chars_smart_dquote",
                label: "Smart Double Quotes",
                kind: PrefKind::CharSet,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "“”",
            },
            PrefItem {
                id: "editor.chars_smart_squote",
                group: "editor",
                key: "chars_smart_squote",
                label: "Smart Single Quotes",
                kind: PrefKind::CharSet,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "‘’",
            },
            PrefItem {
                id: "editor.enable_symbol_autoreplace",
                group: "editor",
                key: "enable_symbol_autoreplace",
                label: "Enable Symbol Auto Replace",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "editor.special_chars",
                group: "editor",
                key: "special_chars",
                label: "Special Characters",
                kind: PrefKind::CharSet,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "“”„‘’•◇▪▸☐☑☒★…‰€©®™°↓↑→←↔↵⇓⇑⇒⇐⇔»«▼▲►◄≤≥≠≈±¹²³½¼⅛×÷∞ø∑σ√∫ΔδΠπΣΦΩωαβγεηλμ☺☻☼♥♣♦✔♀♂♪♫✝",
            },
        ],
    }],
};

/// Page 6: Tree Explorer.
static PAGE_TREE: PrefPage = PrefPage {
    id: "tree",
    label: "Tree Explorer",
    groups: &[PrefGroup {
        label: "Tree",
        items: &[
            PrefItem {
                id: "tree.aux_icon_hide",
                group: "tree",
                key: "aux_icon_hide",
                label: "Hide Auxiliary Icons",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "tree.cherry_wrap_ena",
                group: "tree",
                key: "cherry_wrap_ena",
                label: "Wrap Tree Node",
                kind: PrefKind::Bool,
                restart: RestartFlags::TREE_NODE_WRAP,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "tree.cherry_wrap_width",
                group: "tree",
                key: "cherry_wrap_width",
                label: "Tree Node Wrap Width",
                kind: PrefKind::Int { min: 50, max: 500 },
                restart: RestartFlags::TREE_NODE_WRAP,
                depends_on: None,
                hint: "",
                default: "130",
            },
            PrefItem {
                id: "tree.default_icon_text",
                group: "tree",
                key: "default_icon_text",
                label: "Default Text Icon",
                kind: PrefKind::Int { min: 0, max: 255 },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "Icon id",
                default: "25",
            },
            PrefItem {
                id: "tree.multi_node_show_titles",
                group: "tree",
                key: "multi_node_show_titles",
                label: "Show Titles on Multi Node",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "tree.nodes_bookm_exp",
                group: "tree",
                key: "nodes_bookm_exp",
                label: "Expand Bookmarks",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "tree.nodes_icons",
                group: "tree",
                key: "nodes_icons",
                label: "Node Icons",
                kind: PrefKind::Enum {
                    options: &[("c", "Cherry"), ("b", "Custom"), ("n", "None")],
                },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "c",
            },
            PrefItem {
                id: "tree.rest_exp_coll",
                group: "tree",
                key: "rest_exp_coll",
                label: "Restore Expand / Collapse",
                kind: PrefKind::Enum {
                    options: &[
                        ("0", "From Structure"),
                        ("1", "Expand All"),
                        ("2", "Collapse All"),
                    ],
                },
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "0",
            },
            PrefItem {
                id: "tree.tree_click_expand",
                group: "tree",
                key: "tree_click_expand",
                label: "Click to Expand",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
            PrefItem {
                id: "tree.tree_click_focus_text",
                group: "tree",
                key: "tree_click_focus_text",
                label: "Click to Focus Text",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "true",
            },
            PrefItem {
                id: "tree.tree_right_side",
                group: "tree",
                key: "tree_right_side",
                label: "Tree on Right Side",
                kind: PrefKind::Bool,
                restart: RestartFlags::NONE,
                depends_on: None,
                hint: "",
                default: "false",
            },
        ],
    }],
};

/// Page 7: Theme.
static PAGE_THEME: PrefPage = PrefPage {
    id: "theme",
    label: "Theme",
    groups: &[
        PrefGroup {
            label: "Style Schemes",
            items: &[
                scheme_item(
                    "editor.co_style_scheme",
                    "editor",
                    "co_style_scheme",
                    "Code Scheme",
                    "cobalt-darkened",
                ),
                scheme_item(
                    "editor.pt_style_scheme",
                    "editor",
                    "pt_style_scheme",
                    "Plain Text Scheme",
                    "user-1",
                ),
                scheme_item(
                    "editor.rt_style_scheme",
                    "editor",
                    "rt_style_scheme",
                    "Rich Text Scheme",
                    "user-1",
                ),
                scheme_item(
                    "editor.ta_style_scheme",
                    "editor",
                    "ta_style_scheme",
                    "Table Scheme",
                    "user-2",
                ),
            ],
        },
        PrefGroup {
            label: "Tree Colors",
            items: &[
                color_item(
                    "colors.tt_def_fg",
                    "colors",
                    "tt_def_fg",
                    "Default Foreground",
                    "#0b0c0c",
                ),
                color_item(
                    "colors.tt_def_bg",
                    "colors",
                    "tt_def_bg",
                    "Default Background",
                    "#e0e0e0",
                ),
                color_item(
                    "colors.tt_sel_fg",
                    "colors",
                    "tt_sel_fg",
                    "Selection Foreground",
                    "#e0e0e0",
                ),
                color_item(
                    "colors.tt_sel_bg",
                    "colors",
                    "tt_sel_bg",
                    "Selection Background",
                    "#5294e2",
                ),
            ],
        },
        PrefGroup {
            label: "User Styles",
            items: &USER_STYLE_ITEMS,
        },
    ],
};

const fn scheme_item(
    id: &'static str,
    group: &'static str,
    key: &'static str,
    label: &'static str,
    default: &'static str,
) -> PrefItem {
    PrefItem {
        id,
        group,
        key,
        label,
        kind: PrefKind::Enum { options: &[] },
        restart: RestartFlags::NONE,
        depends_on: None,
        hint: "Style scheme id",
        default,
    }
}

const fn color_item(
    id: &'static str,
    group: &'static str,
    key: &'static str,
    label: &'static str,
    default: &'static str,
) -> PrefItem {
    PrefItem {
        id,
        group,
        key,
        label,
        kind: PrefKind::Color,
        restart: RestartFlags::NONE,
        depends_on: None,
        hint: "",
        default,
    }
}

/// User style loop keys (`style_1..2_*`, `config-keys.md` §3.7). The upstream
/// misspelled cursor key is `cusor` and must be kept verbatim.
static USER_STYLE_ITEMS: [PrefItem; 16] = [
    color_item(
        "colors.style_1_text_fg",
        "colors",
        "style_1_text_fg",
        "Text Foreground",
        "#ffffff",
    ),
    color_item(
        "colors.style_1_text_bg",
        "colors",
        "style_1_text_bg",
        "Text Background",
        "#000000",
    ),
    color_item(
        "colors.style_1_sel_fg",
        "colors",
        "style_1_sel_fg",
        "Selection Foreground",
        "#ffffff",
    ),
    color_item(
        "colors.style_1_sel_bg",
        "colors",
        "style_1_sel_bg",
        "Selection Background",
        "#0088ff",
    ),
    color_item(
        "colors.style_1_cusor",
        "colors",
        "style_1_cusor",
        "Cursor",
        "#ffffff",
    ),
    color_item(
        "colors.style_1_curr_line_bg",
        "colors",
        "style_1_curr_line_bg",
        "Current Line Background",
        "#003b70",
    ),
    color_item(
        "colors.style_1_linenum_fg",
        "colors",
        "style_1_linenum_fg",
        "Line Number Foreground",
        "#777777",
    ),
    color_item(
        "colors.style_1_linenum_bg",
        "colors",
        "style_1_linenum_bg",
        "Line Number Background",
        "#000d1a",
    ),
    color_item(
        "colors.style_2_text_fg",
        "colors",
        "style_2_text_fg",
        "Text Foreground",
        "#000000",
    ),
    color_item(
        "colors.style_2_text_bg",
        "colors",
        "style_2_text_bg",
        "Text Background",
        "#ffffff",
    ),
    color_item(
        "colors.style_2_sel_fg",
        "colors",
        "style_2_sel_fg",
        "Selection Foreground",
        "#ffffff",
    ),
    color_item(
        "colors.style_2_sel_bg",
        "colors",
        "style_2_sel_bg",
        "Selection Background",
        "#43ace8",
    ),
    color_item(
        "colors.style_2_cusor",
        "colors",
        "style_2_cusor",
        "Cursor",
        "#000000",
    ),
    color_item(
        "colors.style_2_curr_line_bg",
        "colors",
        "style_2_curr_line_bg",
        "Current Line Background",
        "#eef6ff",
    ),
    color_item(
        "colors.style_2_linenum_fg",
        "colors",
        "style_2_linenum_fg",
        "Line Number Foreground",
        "#000000",
    ),
    color_item(
        "colors.style_2_linenum_bg",
        "colors",
        "style_2_linenum_bg",
        "Line Number Background",
        "#d6d2d0",
    ),
];

/// Page 8: Interface.
static PAGE_INTERFACE: PrefPage = PrefPage {
    id: "interface",
    label: "Interface",
    groups: &[
        PrefGroup {
            label: "Fonts",
            items: &[
                font_item(
                    "fonts.rt_font",
                    "fonts",
                    "rt_font",
                    "Rich Text Font",
                    "Sans 11",
                ),
                font_item(
                    "fonts.pt_font",
                    "fonts",
                    "pt_font",
                    "Plain Text Font",
                    "Sans 11",
                ),
                font_item(
                    "fonts.tree_font",
                    "fonts",
                    "tree_font",
                    "Tree Font",
                    "Sans 10",
                ),
                font_item(
                    "fonts.code_font",
                    "fonts",
                    "code_font",
                    "Code Font",
                    "Monospace 11",
                ),
                font_item(
                    "fonts.vte_font",
                    "fonts",
                    "vte_font",
                    "Terminal Font",
                    "Monospace 10",
                ),
                PrefItem {
                    id: "colors.ms_dedic_font",
                    group: "colors",
                    key: "ms_dedic_font",
                    label: "Dedicated Monospace Font",
                    kind: PrefKind::Bool,
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "false",
                },
                PrefItem {
                    id: "colors.monospace_font",
                    group: "colors",
                    key: "monospace_font",
                    label: "Monospace Font",
                    kind: PrefKind::Font,
                    restart: RestartFlags::MONOSPACE,
                    depends_on: None,
                    hint: "",
                    default: "Monospace 11",
                },
            ],
        },
        PrefGroup {
            label: "Layout",
            items: &[
                bool_item(
                    "misc.win_title_doc_dir",
                    "misc",
                    "win_title_doc_dir",
                    "Show Document Directory in Title",
                    "true",
                ),
                bool_item(
                    "misc.nn_header_full_path",
                    "misc",
                    "nn_header_full_path",
                    "Show Full Path in Node Name Header",
                    "true",
                ),
                bool_item(
                    "misc.bookm_top_menu",
                    "misc",
                    "bookm_top_menu",
                    "Bookmarks in Top Menu",
                    "true",
                ),
                bool_item(
                    "misc.word_cnt",
                    "misc",
                    "word_cnt",
                    "Show Word Count",
                    "true",
                ),
                bool_item(
                    "misc.reload_doc_last",
                    "misc",
                    "reload_doc_last",
                    "Reload Last Document",
                    "true",
                ),
                bool_item(
                    "misc.show_start_dialog",
                    "misc",
                    "show_start_dialog",
                    "Show Start Dialog",
                    "true",
                ),
                bool_item(
                    "misc.start_on_systray",
                    "misc",
                    "start_on_systray",
                    "Start on Systray",
                    "false",
                ),
                bool_item("misc.systray", "misc", "systray", "Systray Icon", "false"),
                bool_item(
                    "state.menubar_in_titlebar",
                    "state",
                    "menubar_in_titlebar",
                    "Menubar in Titlebar",
                    "true",
                )
                .with_restart(RestartFlags::MENUBAR_IN_TITLEBAR),
                PrefItem {
                    id: "state.nodes_on_node_name_header",
                    group: "state",
                    key: "nodes_on_node_name_header",
                    label: "Nodes on Node Name Header",
                    kind: PrefKind::Int { min: 0, max: 20 },
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "3",
                },
                PrefItem {
                    id: "state.toolbar_icon_size",
                    group: "state",
                    key: "toolbar_icon_size",
                    label: "Toolbar Icon Size",
                    kind: PrefKind::Int { min: 0, max: 3 },
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "1",
                },
                PrefItem {
                    id: "state.max_matches_in_page",
                    group: "state",
                    key: "max_matches_in_page",
                    label: "Max Matches in Page",
                    kind: PrefKind::Int { min: 1, max: 10000 },
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "500",
                },
                bool_item(
                    "state.store_latest_searches",
                    "state",
                    "store_latest_searches",
                    "Store Latest Searches",
                    "true",
                ),
            ],
        },
        PrefGroup {
            label: "Editor Display",
            items: &[
                PrefItem {
                    id: "editor.scroll_slider_min",
                    group: "editor",
                    key: "scroll_slider_min",
                    label: "Scroll Slider Minimum",
                    kind: PrefKind::Int { min: 0, max: 100 },
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "0 system theme, >0 pixels",
                    default: "14",
                },
                PrefItem {
                    id: "editor.overlay_scroll",
                    group: "editor",
                    key: "overlay_scroll",
                    label: "Overlay Scrollbar",
                    kind: PrefKind::Enum {
                        options: &[("0", "Off"), ("1", "On"), ("2", "System Theme")],
                    },
                    restart: RestartFlags::OVERLAY_SCROLL,
                    depends_on: None,
                    hint: "",
                    default: "2",
                },
                bool_item(
                    "misc.tree_tooltips",
                    "misc",
                    "tree_tooltips",
                    "Tree Tooltips",
                    "true",
                )
                .with_restart(RestartFlags::MENUS_TOOLTIPS),
                bool_item(
                    "misc.menus_tooltips",
                    "misc",
                    "menus_tooltips",
                    "Menus Tooltips",
                    "true",
                )
                .with_restart(RestartFlags::MENUS_TOOLTIPS),
                bool_item(
                    "misc.toolbar_tooltips",
                    "misc",
                    "toolbar_tooltips",
                    "Toolbar Tooltips",
                    "true",
                )
                .with_restart(RestartFlags::MENUS_TOOLTIPS),
            ],
        },
    ],
};

const fn font_item(
    id: &'static str,
    group: &'static str,
    key: &'static str,
    label: &'static str,
    default: &'static str,
) -> PrefItem {
    PrefItem {
        id,
        group,
        key,
        label,
        kind: PrefKind::Font,
        restart: RestartFlags::NONE,
        depends_on: None,
        hint: "",
        default,
    }
}

/// Page 9: Links.
static PAGE_LINKS: PrefPage = PrefPage {
    id: "links",
    label: "Links",
    groups: &[
        PrefGroup {
            label: "Custom Actions",
            items: &[
                bool_item(
                    "editor.weblink_custom_on",
                    "editor",
                    "weblink_custom_on",
                    "Custom Web Link Action",
                    "false",
                ),
                bool_item(
                    "editor.filelink_custom_on",
                    "editor",
                    "filelink_custom_on",
                    "Custom File Link Action",
                    "false",
                ),
                bool_item(
                    "editor.folderlink_custom_on",
                    "editor",
                    "folderlink_custom_on",
                    "Custom Folder Link Action",
                    "false",
                ),
                action_item(
                    "editor.weblink_custom_act",
                    "editor",
                    "weblink_custom_act",
                    "Web Link Action",
                    "firefox %s",
                ),
                action_item(
                    "editor.filelink_custom_act",
                    "editor",
                    "filelink_custom_act",
                    "File Link Action",
                    "xdg-open %s",
                ),
                action_item(
                    "editor.folderlink_custom_act",
                    "editor",
                    "folderlink_custom_act",
                    "Folder Link Action",
                    "xdg-open %s",
                ),
                bool_item(
                    "editor.double_click_link",
                    "editor",
                    "double_click_link",
                    "Double Click Opens Link",
                    "false",
                ),
                bool_item(
                    "editor.links_relative",
                    "editor",
                    "links_relative",
                    "Relative Links",
                    "false",
                ),
                bool_item(
                    "editor.links_underline",
                    "editor",
                    "links_underline",
                    "Links Underline",
                    "true",
                )
                .with_restart(RestartFlags::LINKS),
            ],
        },
        PrefGroup {
            label: "Link Colors",
            items: &[
                color_item(
                    "colors.col_link_webs",
                    "colors",
                    "col_link_webs",
                    "Web Link",
                    "#00008989ffff",
                ),
                color_item(
                    "colors.col_link_node",
                    "colors",
                    "col_link_node",
                    "Node Link",
                    "#071c838e071c",
                ),
                color_item(
                    "colors.col_link_file",
                    "colors",
                    "col_link_file",
                    "File Link",
                    "#8b8b69691414",
                ),
                color_item(
                    "colors.col_link_fold",
                    "colors",
                    "col_link_fold",
                    "Folder Link",
                    "#7f7f7f7f7f7f",
                ),
            ],
        },
    ],
};

const fn action_item(
    id: &'static str,
    group: &'static str,
    key: &'static str,
    label: &'static str,
    default: &'static str,
) -> PrefItem {
    PrefItem {
        id,
        group,
        key,
        label,
        kind: PrefKind::ActionTemplate,
        restart: RestartFlags::NONE,
        depends_on: None,
        hint: "Command template with %s",
        default,
    }
}

/// Page 10: Toolbar.
static PAGE_TOOLBAR: PrefPage = PrefPage {
    id: "toolbar",
    label: "Toolbar",
    groups: &[PrefGroup {
        label: "Toolbar",
        items: &[PrefItem {
            id: "misc.toolbar_ui_list",
            group: "misc",
            key: "toolbar_ui_list",
            label: "Toolbar Items",
            kind: PrefKind::ToolbarList,
            restart: RestartFlags::NONE,
            depends_on: None,
            hint: "Comma-separated toolbar item ids",
            default: "",
        }],
    }],
};

/// Page 11: Keyboard Shortcuts.
static PAGE_KEYBOARD: PrefPage = PrefPage {
    id: "keyboard_shortcuts",
    label: "Keyboard Shortcuts",
    groups: &[PrefGroup {
        label: "Custom Shortcuts",
        items: &[PrefItem {
            id: "keyboard.custom_kb_shortcuts",
            group: "keyboard",
            key: "custom_kb_shortcuts",
            label: "Action → Shortcut",
            kind: PrefKind::StringMap,
            restart: RestartFlags::SHORTCUT,
            depends_on: None,
            hint: "Action id → accelerator string",
            default: "",
        }],
    }],
};

/// Page 12: Miscellaneous.
static PAGE_MISC: PrefPage = PrefPage {
    id: "miscellaneous",
    label: "Miscellaneous",
    groups: &[
        PrefGroup {
            label: "Autosave and Backup",
            items: &[
                bool_item(
                    "misc.autosave_on",
                    "misc",
                    "autosave_on",
                    "Autosave",
                    "true",
                ),
                PrefItem {
                    id: "misc.autosave_val",
                    group: "misc",
                    key: "autosave_val",
                    label: "Autosave Minutes",
                    kind: PrefKind::Int { min: 1, max: 1440 },
                    restart: RestartFlags::NONE,
                    depends_on: Some("misc.autosave_on"),
                    hint: "",
                    default: "1",
                },
                bool_item(
                    "misc.autosave_on_quit",
                    "misc",
                    "autosave_on_quit",
                    "Autosave on Quit",
                    "false",
                ),
                bool_item(
                    "misc.backup_copy",
                    "misc",
                    "backup_copy",
                    "Backup Copy",
                    "true",
                ),
                PrefItem {
                    id: "misc.backup_num",
                    group: "misc",
                    key: "backup_num",
                    label: "Backup Number",
                    kind: PrefKind::Int { min: 0, max: 100 },
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "3",
                },
                bool_item(
                    "misc.check_version",
                    "misc",
                    "check_version",
                    "Check Version",
                    "false",
                ),
                bool_item(
                    "misc.enable_custom_backup_dir",
                    "misc",
                    "enable_custom_backup_dir",
                    "Custom Backup Directory",
                    "false",
                ),
                PrefItem {
                    id: "misc.custom_backup_dir",
                    group: "misc",
                    key: "custom_backup_dir",
                    label: "Backup Directory",
                    kind: PrefKind::DirPath,
                    restart: RestartFlags::NONE,
                    depends_on: Some("misc.enable_custom_backup_dir"),
                    hint: "",
                    default: "",
                },
            ],
        },
        PrefGroup {
            label: "Other",
            items: &[
                bool_item(
                    "editor.embfile_mfname_ondisk",
                    "editor",
                    "embfile_mfname_ondisk",
                    "Embedded File Name on Disk",
                    "false",
                ),
                bool_item(
                    "misc.mod_time_sentinel",
                    "misc",
                    "mod_time_sentinel",
                    "Modification Time Sentinel",
                    "false",
                ),
            ],
        },
        PrefGroup {
            label: "Proxy",
            items: &[
                PrefItem {
                    id: "proxy.proxy_urlcolonport",
                    group: "proxy",
                    key: "proxy_urlcolonport",
                    label: "Proxy Host:Port",
                    kind: PrefKind::String {
                        rule: StringRule::FreeText,
                    },
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "",
                },
                PrefItem {
                    id: "proxy.proxy_username",
                    group: "proxy",
                    key: "proxy_username",
                    label: "Proxy Username",
                    kind: PrefKind::String {
                        rule: StringRule::FreeText,
                    },
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "",
                },
                PrefItem {
                    id: "proxy.proxy_password",
                    group: "proxy",
                    key: "proxy_password",
                    label: "Proxy Password",
                    kind: PrefKind::String {
                        rule: StringRule::FreeText,
                    },
                    restart: RestartFlags::NONE,
                    depends_on: None,
                    hint: "",
                    default: "",
                },
            ],
        },
    ],
};

/// The 12 static pages in upstream notebook order.
pub const PAGES: &[PrefPage] = &[
    PAGE_TEXT_CODE,
    PAGE_RICH_TEXT,
    PAGE_FORMAT,
    PAGE_PLAIN_CODE,
    PAGE_SPECIAL_CHARS,
    PAGE_TREE,
    PAGE_THEME,
    PAGE_INTERFACE,
    PAGE_LINKS,
    PAGE_TOOLBAR,
    PAGE_KEYBOARD,
    PAGE_MISC,
];

/// Look up an item by its id.
pub fn lookup(item_id: &str) -> Option<&'static PrefItem> {
    PAGES
        .iter()
        .flat_map(|page| page.groups.iter())
        .flat_map(|group| group.items.iter())
        .find(|item| item.id == item_id)
}

/// Iterate every descriptor item (tests / coverage self-check).
pub fn items() -> impl Iterator<Item = &'static PrefItem> {
    PAGES
        .iter()
        .flat_map(|page| page.groups.iter())
        .flat_map(|group| group.items.iter())
}

impl PrefItem {
    /// Clone the item with an added restart mask (helper for bool defaults).
    const fn with_restart(mut self, restart: RestartFlags) -> Self {
        self.restart = restart;
        self
    }
}
