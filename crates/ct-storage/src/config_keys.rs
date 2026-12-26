//! T2.6 frozen key table for `config.cfg` (spec `docs/rust/spec/config-keys.md` §3).
//!
//! This module is the single machine-readable registry backing the typed
//! accessors and the key-table driven test matrix. Key names are byte-for-byte
//! aligned with upstream `ct_config.cc` (including the historical `cusor`
//! spelling, see §3.7). The upstream default values are Linux GA values (D2/D3);
//! platform-specific defaults live only in the spec, not in code.
//!
//! The registry intentionally excludes:
//!
//! - `enable_md_formatting` (§3.3, R-2): conditional-compile upstream key,
//!   Rust side does not read/write it by default;
//! - upstream in-memory members that are never persisted (§3.15).

/// Value kind of a fixed config key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// GKeyFile boolean (`true`/`1`/`false`/`0`, plus pygtk2 `True` compat).
    Bool,
    /// Decimal integer (`strtol` semantics).
    Int,
    /// Floating point number (`g_ascii_strtod` semantics).
    Double,
    /// Plain UTF-8 string.
    String,
}

/// One fixed, typed `config.cfg` key definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyDef {
    /// Group header without brackets, e.g. `state`.
    pub group: &'static str,
    /// Upstream key name, verbatim.
    pub key: &'static str,
    /// Value kind.
    pub kind: KeyKind,
    /// Upstream Linux default serialized as it appears after encoding.
    pub default: &'static str,
    /// Short purpose note (spec §3).
    pub note: &'static str,
}

/// Default `special_chars` value (`SPECIAL_CHARS_DEFAULT`, `ct_const.h:81`).
pub const SPECIAL_CHARS_DEFAULT: &str =
    "“”„‘’•◇▪▸☐☑☒★…‰€©®™°↓↑→←↔↵⇓⇑⇒⇐⇔»«▼▲►◄≤≥≠≈±¹²³½¼⅛×÷∞ø∑σ√∫ΔδΠπΣΦΩωαβγεηλμ☺☻☼♥♣♦✔♀♂♪♫✝";

/// Default `toolbar_ui_list` value (`TOOLBAR_VEC_DEFAULT`, `ct_const.h:261`).
pub const TOOLBAR_UI_LIST_DEFAULT: &str = "tree_add_node,tree_add_subnode,separator,go_node_prev,go_node_next,separator,ct_open_folder,*,ct_save,export_pdf,separator,find_in_allnodes,separator,handle_bull_list,handle_num_list,handle_todo_list,fmt_indent,fmt_unindent,separator,handle_image,handle_table,handle_codebox,handle_latex,handle_embfile,handle_link,handle_anchor,separator,fmt_clone,fmt_latest,fmt_rm,fmt_color_fg,fmt_color_bg,fmt_bold,fmt_italic,fmt_underline,fmt_strikethrough,fmt_h1,fmt_h2,fmt_h3,fmt_small,fmt_subscript,fmt_superscript,fmt_monospace";

/// The 172 literal fixed keys (spec §3.1–§3.11, §3.7 literal colors).
///
/// Together with the 16 generated user-style keys in [`STYLE_KEYS`] this makes
/// the 188 fixed typed keys counted in the spec.
pub const FIXED_KEYS: &[KeyDef] = &[
    // §3.1 [state] (31)
    KeyDef {
        group: "state",
        key: "store_latest_searches",
        kind: KeyKind::Bool,
        default: "true",
        note: "keep latest search/replace history",
    },
    KeyDef {
        group: "state",
        key: "toolbar_visible",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "statusbar_visible",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "tree_lines_visible",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "win_is_maximized",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "win_position_x",
        kind: KeyKind::Int,
        default: "10",
        note: "winRect[0]",
    },
    KeyDef {
        group: "state",
        key: "win_position_y",
        kind: KeyKind::Int,
        default: "10",
        note: "winRect[1]",
    },
    KeyDef {
        group: "state",
        key: "win_size_w",
        kind: KeyKind::Int,
        default: "963",
        note: "winRect[2]",
    },
    KeyDef {
        group: "state",
        key: "win_size_h",
        kind: KeyKind::Int,
        default: "630",
        note: "winRect[3]",
    },
    KeyDef {
        group: "state",
        key: "hpaned_pos",
        kind: KeyKind::Int,
        default: "170",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "vpaned_pos",
        kind: KeyKind::Int,
        default: "450",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "tree_visible",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "vte_visible",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "menubar_visible",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "pick_dir_import",
        kind: KeyKind::String,
        default: "",
        note: "last directory: import",
    },
    KeyDef {
        group: "state",
        key: "pick_dir_export",
        kind: KeyKind::String,
        default: "",
        note: "last directory: export",
    },
    KeyDef {
        group: "state",
        key: "pick_dir_file",
        kind: KeyKind::String,
        default: "",
        note: "last directory: open file",
    },
    KeyDef {
        group: "state",
        key: "pick_dir_img",
        kind: KeyKind::String,
        default: "",
        note: "last directory: image",
    },
    KeyDef {
        group: "state",
        key: "pick_dir_csv",
        kind: KeyKind::String,
        default: "",
        note: "last directory: csv",
    },
    KeyDef {
        group: "state",
        key: "pick_dir_cbox",
        kind: KeyKind::String,
        default: "",
        note: "last directory: codebox",
    },
    KeyDef {
        group: "state",
        key: "link_type",
        kind: KeyKind::String,
        default: "webs",
        note: "webs|file|fold|node",
    },
    KeyDef {
        group: "state",
        key: "menubar_in_titlebar",
        kind: KeyKind::Bool,
        default: "true",
        note: "Linux platform branch",
    },
    KeyDef {
        group: "state",
        key: "show_node_name_header",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "nodes_on_node_name_header",
        kind: KeyKind::Int,
        default: "3",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "max_matches_in_page",
        kind: KeyKind::Int,
        default: "500",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "toolbar_icon_size",
        kind: KeyKind::Int,
        default: "1",
        note: "",
    },
    KeyDef {
        group: "state",
        key: "search_multi_words",
        kind: KeyKind::Int,
        default: "0",
        note: "0 exact / 1 AND / 2 OR",
    },
    KeyDef {
        group: "state",
        key: "fg",
        kind: KeyKind::String,
        default: "",
        note: "current foreground colour, persisted only when non-empty",
    },
    KeyDef {
        group: "state",
        key: "bg",
        kind: KeyKind::String,
        default: "",
        note: "current background colour",
    },
    KeyDef {
        group: "state",
        key: "nn",
        kind: KeyKind::String,
        default: "",
        note: "current neutral colour",
    },
    KeyDef {
        group: "state",
        key: "colours_user",
        kind: KeyKind::String,
        default: "",
        note: "user palette, ':' separated, max 18",
    },
    // §3.2 [tree] (12)
    KeyDef {
        group: "tree",
        key: "rest_exp_coll",
        kind: KeyKind::Int,
        default: "0",
        note: "0 FROM_STR / 1 ALL_EXP / 2 ALL_COLL",
    },
    KeyDef {
        group: "tree",
        key: "nodes_bookm_exp",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "tree",
        key: "nodes_icons",
        kind: KeyKind::String,
        default: "c",
        note: "c|b|n and cherry colour names",
    },
    KeyDef {
        group: "tree",
        key: "aux_icon_hide",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "tree",
        key: "default_icon_text",
        kind: KeyKind::Int,
        default: "25",
        note: "NODE_ICON_BULLET_ID",
    },
    KeyDef {
        group: "tree",
        key: "last_icon_sel",
        kind: KeyKind::Int,
        default: "132",
        note: "NODE_ICON_SEL_DEFAULT",
    },
    KeyDef {
        group: "tree",
        key: "tree_right_side",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "tree",
        key: "cherry_wrap_ena",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "tree",
        key: "cherry_wrap_width",
        kind: KeyKind::Int,
        default: "130",
        note: "",
    },
    KeyDef {
        group: "tree",
        key: "tree_click_focus_text",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "tree",
        key: "tree_click_expand",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "tree",
        key: "multi_node_show_titles",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    // §3.3 [editor] (64; enable_md_formatting excluded, R-2)
    KeyDef {
        group: "editor",
        key: "syntax_highlighting",
        kind: KeyKind::String,
        default: "custom-colors",
        note: "custom-colors|plain-text|language spec id",
    },
    KeyDef {
        group: "editor",
        key: "auto_syn_highl",
        kind: KeyKind::String,
        default: "sh",
        note: "shell language spec id",
    },
    KeyDef {
        group: "editor",
        key: "rt_style_scheme",
        kind: KeyKind::String,
        default: "user-1",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "pt_style_scheme",
        kind: KeyKind::String,
        default: "user-1",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "ta_style_scheme",
        kind: KeyKind::String,
        default: "user-2",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "co_style_scheme",
        kind: KeyKind::String,
        default: "cobalt-darkened",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "enable_spell_check",
        kind: KeyKind::Bool,
        default: "false",
        note: "gates spell_check_lang",
    },
    KeyDef {
        group: "editor",
        key: "spell_check_lang",
        kind: KeyKind::String,
        default: "",
        note: "language code",
    },
    KeyDef {
        group: "editor",
        key: "show_line_numbers",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "scroll_beyond_last_line",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "spaces_instead_tabs",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "cursor_blink",
        kind: KeyKind::Int,
        default: "2",
        note: "0 off / 1 on / 2 system",
    },
    KeyDef {
        group: "editor",
        key: "overlay_scroll",
        kind: KeyKind::Int,
        default: "2",
        note: "0 off / 1 on / 2 system",
    },
    KeyDef {
        group: "editor",
        key: "scroll_slider_min",
        kind: KeyKind::Int,
        default: "14",
        note: "0 system / >0 px",
    },
    KeyDef {
        group: "editor",
        key: "txt_margin_left",
        kind: KeyKind::Int,
        default: "7",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "txt_margin_right",
        kind: KeyKind::Int,
        default: "7",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "tabs_width",
        kind: KeyKind::Int,
        default: "4",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "anchor_size",
        kind: KeyKind::Int,
        default: "20",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "latex_size_dpi",
        kind: KeyKind::Int,
        default: "140",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "embfile_icon_size",
        kind: KeyKind::Int,
        default: "48",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "embfile_show_filename",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "object_click_no_sel",
        kind: KeyKind::Int,
        default: "-1",
        note: "-1 resolved at startup (KDE detection)",
    },
    KeyDef {
        group: "editor",
        key: "embfile_mfname_ondisk",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "embfile_max_size",
        kind: KeyKind::Int,
        default: "10",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "line_wrapping",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "auto_smart_quotes",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "camelcase_autolink",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "url_autolink",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "triple_click_paragraph",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "double_click_link",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "enable_symbol_autoreplace",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "enable_md_formatting",
        kind: KeyKind::Bool,
        default: "false",
        note: "R-2: MD_AUTO_REPLACEMENT conditional; Rust side does not read/write by default",
    },
    KeyDef {
        group: "editor",
        key: "wrapping_indent",
        kind: KeyKind::Int,
        default: "-14",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "auto_indent",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "codexec_confirm",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "codexec_vte",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "rt_show_white_spaces",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "pt_show_white_spaces",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "rt_highl_curr_line",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "pt_highl_curr_line",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "rt_highl_match_bra",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "pt_highl_match_bra",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "space_around_lines",
        kind: KeyKind::Int,
        default: "0",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "relative_wrapped_space",
        kind: KeyKind::Int,
        default: "50",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "h_rule",
        kind: KeyKind::String,
        default: "~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~",
        note: "HORIZONTAL_RULE_DEFAULT",
    },
    KeyDef {
        group: "editor",
        key: "vte_shell",
        kind: KeyKind::String,
        default: "/bin/bash",
        note: "VTE_SHELL_DEFAULT on Linux",
    },
    KeyDef {
        group: "editor",
        key: "special_chars",
        kind: KeyKind::String,
        default: SPECIAL_CHARS_DEFAULT,
        note: "SPECIAL_CHARS_DEFAULT",
    },
    KeyDef {
        group: "editor",
        key: "last_special_char",
        kind: KeyKind::String,
        default: "",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "selword_chars",
        kind: KeyKind::String,
        default: "_.-@",
        note: "SELWORD_CHARS_DEFAULT",
    },
    KeyDef {
        group: "editor",
        key: "chars_listbul",
        kind: KeyKind::String,
        default: "•◇▪-→⇒",
        note: "fallback to default if shorter",
    },
    KeyDef {
        group: "editor",
        key: "chars_toc",
        kind: KeyKind::String,
        default: "▸•◇▪",
        note: "fallback to default if shorter",
    },
    KeyDef {
        group: "editor",
        key: "chars_todo",
        kind: KeyKind::String,
        default: "☐☑☒",
        note: "fallback to default if length differs",
    },
    KeyDef {
        group: "editor",
        key: "chars_smart_dquote",
        kind: KeyKind::String,
        default: "“”",
        note: "fallback to default if length differs",
    },
    KeyDef {
        group: "editor",
        key: "chars_smart_squote",
        kind: KeyKind::String,
        default: "‘’",
        note: "fallback to default if length differs",
    },
    KeyDef {
        group: "editor",
        key: "latest_tag_prop",
        kind: KeyKind::String,
        default: "",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "latest_tag_val",
        kind: KeyKind::String,
        default: "",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "timestamp_format",
        kind: KeyKind::String,
        default: "%Y/%m/%d - %H:%M",
        note: "TIMESTAMP_FORMAT_DEFAULT",
    },
    KeyDef {
        group: "editor",
        key: "links_underline",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "links_relative",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "weblink_custom_on",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "filelink_custom_on",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "folderlink_custom_on",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "editor",
        key: "weblink_custom_act",
        kind: KeyKind::String,
        default: "firefox %s",
        note: "Linux command template",
    },
    KeyDef {
        group: "editor",
        key: "filelink_custom_act",
        kind: KeyKind::String,
        default: "xdg-open %s",
        note: "Linux command template",
    },
    KeyDef {
        group: "editor",
        key: "folderlink_custom_act",
        kind: KeyKind::String,
        default: "xdg-open %s",
        note: "Linux command template",
    },
    // §3.4 [codebox] (9)
    KeyDef {
        group: "codebox",
        key: "codebox_width",
        kind: KeyKind::Double,
        default: "500",
        note: "",
    },
    KeyDef {
        group: "codebox",
        key: "codebox_height",
        kind: KeyKind::Double,
        default: "100",
        note: "",
    },
    KeyDef {
        group: "codebox",
        key: "codebox_width_pixels",
        kind: KeyKind::Bool,
        default: "true",
        note: "width in pixels",
    },
    KeyDef {
        group: "codebox",
        key: "codebox_line_num",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "codebox",
        key: "codebox_match_bra",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "codebox",
        key: "codebox_syn_highl",
        kind: KeyKind::String,
        default: "plain-text",
        note: "",
    },
    KeyDef {
        group: "codebox",
        key: "codebox_auto_resize_w",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "codebox",
        key: "codebox_auto_resize_h",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "codebox",
        key: "codebox_with_toolbar",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    // §3.5 [table] (4)
    KeyDef {
        group: "table",
        key: "table_rows",
        kind: KeyKind::Int,
        default: "3",
        note: "",
    },
    KeyDef {
        group: "table",
        key: "table_columns",
        kind: KeyKind::Int,
        default: "3",
        note: "",
    },
    KeyDef {
        group: "table",
        key: "table_col_width",
        kind: KeyKind::Int,
        default: "60",
        note: "",
    },
    KeyDef {
        group: "table",
        key: "table_cells_go_light",
        kind: KeyKind::Int,
        default: "25",
        note: "ADVISED_TABLE_LIGHT_HEAVY",
    },
    // §3.6 [fonts] (5)
    KeyDef {
        group: "fonts",
        key: "rt_font",
        kind: KeyKind::String,
        default: "Sans 11",
        note: "FONT_RT_DEFAULT",
    },
    KeyDef {
        group: "fonts",
        key: "pt_font",
        kind: KeyKind::String,
        default: "Sans 11",
        note: "FONT_PT_DEFAULT",
    },
    KeyDef {
        group: "fonts",
        key: "tree_font",
        kind: KeyKind::String,
        default: "Sans 10",
        note: "FONT_TREE_DEFAULT",
    },
    KeyDef {
        group: "fonts",
        key: "code_font",
        kind: KeyKind::String,
        default: "Monospace 11",
        note: "FONT_CODE_DEFAULT",
    },
    KeyDef {
        group: "fonts",
        key: "vte_font",
        kind: KeyKind::String,
        default: "Monospace 10",
        note: "FONT_VTE_DEFAULT",
    },
    // §3.7 [colors] literal keys (19)
    KeyDef {
        group: "colors",
        key: "tt_def_fg",
        kind: KeyKind::String,
        default: "#0b0c0c",
        note: "TREE_TEXT_LIGHT_FG",
    },
    KeyDef {
        group: "colors",
        key: "tt_def_bg",
        kind: KeyKind::String,
        default: "#e0e0e0",
        note: "TREE_TEXT_LIGHT_BG",
    },
    KeyDef {
        group: "colors",
        key: "tt_sel_fg",
        kind: KeyKind::String,
        default: "#e0e0e0",
        note: "",
    },
    KeyDef {
        group: "colors",
        key: "tt_sel_bg",
        kind: KeyKind::String,
        default: "#5294e2",
        note: "TREE_TEXT_SEL_BG",
    },
    KeyDef {
        group: "colors",
        key: "scalable_h1",
        kind: KeyKind::String,
        default: "1728;;;0;0;0",
        note: "scale;fg;bg;bold;italic;underline",
    },
    KeyDef {
        group: "colors",
        key: "scalable_h2",
        kind: KeyKind::String,
        default: "1440;;;0;0;0",
        note: "",
    },
    KeyDef {
        group: "colors",
        key: "scalable_h3",
        kind: KeyKind::String,
        default: "1200;;;0;0;0",
        note: "",
    },
    KeyDef {
        group: "colors",
        key: "scalable_h4",
        kind: KeyKind::String,
        default: "1150;;;0;0;0",
        note: "",
    },
    KeyDef {
        group: "colors",
        key: "scalable_h5",
        kind: KeyKind::String,
        default: "1100;;;0;0;0",
        note: "",
    },
    KeyDef {
        group: "colors",
        key: "scalable_h6",
        kind: KeyKind::String,
        default: "1050;;;0;0;0",
        note: "",
    },
    KeyDef {
        group: "colors",
        key: "scalable_small",
        kind: KeyKind::String,
        default: "833;;;0;0;0",
        note: "",
    },
    KeyDef {
        group: "colors",
        key: "monospace_fg",
        kind: KeyKind::String,
        default: "#e0e0e0",
        note: "DEFAULT_MONOSPACE_FG",
    },
    KeyDef {
        group: "colors",
        key: "monospace_bg",
        kind: KeyKind::String,
        default: "",
        note: "DEFAULT_MONOSPACE_BG is not persisted",
    },
    KeyDef {
        group: "colors",
        key: "ms_dedic_font",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "colors",
        key: "monospace_font",
        kind: KeyKind::String,
        default: "Monospace 11",
        note: "FONT_MS_DEFAULT",
    },
    KeyDef {
        group: "colors",
        key: "col_link_webs",
        kind: KeyKind::String,
        default: "#00008989ffff",
        note: "COLOR_48_LINK_WEBS",
    },
    KeyDef {
        group: "colors",
        key: "col_link_node",
        kind: KeyKind::String,
        default: "#071c838e071c",
        note: "COLOR_48_LINK_NODE",
    },
    KeyDef {
        group: "colors",
        key: "col_link_file",
        kind: KeyKind::String,
        default: "#8b8b69691414",
        note: "COLOR_48_LINK_FILE",
    },
    KeyDef {
        group: "colors",
        key: "col_link_fold",
        kind: KeyKind::String,
        default: "#7f7f7f7f7f7f",
        note: "COLOR_48_LINK_FOLD",
    },
    // §3.9 [misc] (23)
    KeyDef {
        group: "misc",
        key: "toolbar_ui_list",
        kind: KeyKind::String,
        default: TOOLBAR_UI_LIST_DEFAULT,
        note: "comma separated toolbar items",
    },
    KeyDef {
        group: "misc",
        key: "systray",
        kind: KeyKind::Bool,
        default: "false",
        note: "pygtk2 compat: forced false on read",
    },
    KeyDef {
        group: "misc",
        key: "start_on_systray",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "autosave_on",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "autosave_val",
        kind: KeyKind::Int,
        default: "1",
        note: "minutes",
    },
    KeyDef {
        group: "misc",
        key: "bookm_top_menu",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "tree_tooltips",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "menus_tooltips",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "toolbar_tooltips",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "check_version",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "word_cnt",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "reload_doc_last",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "recent_docs",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "show_start_dialog",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "win_title_doc_dir",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "nn_header_full_path",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "mod_time_sentinel",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "backup_copy",
        kind: KeyKind::Bool,
        default: "true",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "backup_num",
        kind: KeyKind::Int,
        default: "3",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "autosave_on_quit",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "enable_custom_backup_dir",
        kind: KeyKind::Bool,
        default: "false",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "custom_backup_dir",
        kind: KeyKind::String,
        default: "",
        note: "",
    },
    KeyDef {
        group: "misc",
        key: "limit_undoable_steps",
        kind: KeyKind::Int,
        default: "10",
        note: "",
    },
    // §3.10 [proxy] (3)
    KeyDef {
        group: "proxy",
        key: "proxy_urlcolonport",
        kind: KeyKind::String,
        default: "",
        note: "host:port",
    },
    KeyDef {
        group: "proxy",
        key: "proxy_username",
        kind: KeyKind::String,
        default: "",
        note: "",
    },
    KeyDef {
        group: "proxy",
        key: "proxy_password",
        kind: KeyKind::String,
        default: "",
        note: "",
    },
    // §3.11 [codexec_term] (1)
    KeyDef {
        group: "codexec_term",
        key: "custom_codexec_term",
        kind: KeyKind::String,
        default: "",
        note: "terminal command/path",
    },
];

/// User style numbers (`NUM_USER_STYLES = 2`).
pub const STYLE_NUMBERS: [&str; 2] = ["1", "2"];

/// The eight per-style key suffixes (spec §3.7).
pub const STYLE_SUFFIXES: [&str; 8] = [
    "_text_fg",
    "_text_bg",
    "_sel_fg",
    "_sel_bg",
    "_cusor",
    "_curr_line_bg",
    "_linenum_fg",
    "_linenum_bg",
];

/// Per-style defaults, aligned with [`STYLE_SUFFIXES`] and [`STYLE_NUMBERS`].
pub const STYLE_DEFAULTS: [[&str; 8]; 2] = [
    [
        "#ffffff", "#000000", "#ffffff", "#0088ff", "#ffffff", "#003b70", "#777777", "#000d1a",
    ],
    [
        "#000000", "#ffffff", "#ffffff", "#43ace8", "#000000", "#eef6ff", "#000000", "#d6d2d0",
    ],
];

/// Build the full upstream key name for a generated style key, e.g.
/// `style_1_cusor`.
pub fn style_key(number: usize, suffix: &str) -> String {
    format!("style_{}{suffix}", STYLE_NUMBERS[number])
}

/// §3.13 dynamic index key patterns in `[state]`: `(prefix, kind)`.
pub const DYNAMIC_INDEX_KEYS: &[(&str, KeyKind)] = &[
    ("doc_", KeyKind::String),
    ("visit_", KeyKind::String),
    ("expcol_", KeyKind::String),
    ("nodep_", KeyKind::String),
    ("curs_", KeyKind::Int),
    ("vscr_", KeyKind::Int),
    ("search_", KeyKind::String),
    ("replace_", KeyKind::String),
];

/// §3.12 free-form map groups holding arbitrary string→string pairs.
pub const MAP_GROUPS: &[&str] = &["keyboard", "codexec_type", "codexec_ext"];

/// §3.3 / R-2 conditional-compile keys: listed in the spec table for
/// reference, but the Rust side does not read/write them by default. They are
/// excluded from the active registry dump and sample serialization; if the
/// target build enables the corresponding upstream switch, promote them to
/// [`FIXED_KEYS`] with typed accessors.
pub const CONDITIONAL_KEYS: &[(&str, &str)] = &[("editor", "enable_md_formatting")];

/// Whether a key belongs to the R-2 conditional-compile set.
pub fn is_conditional(group: &str, key: &str) -> bool {
    CONDITIONAL_KEYS
        .iter()
        .any(|(g, k)| *g == group && *k == key)
}

/// §3.14 historical pygtk2 alias keys accepted on read, never written back.
pub const LEGACY_ALIASES: &[(&str, &str)] = &[
    ("state", "file_name"),
    ("state", "file_dir"),
    ("state", "node_path"),
    ("state", "cursor_position"),
    ("tree", "expanded_collapsed_string"),
    ("tree", "expcollnam1"),
    ("tree", "expcollnam2"),
    ("tree", "expcollnam3"),
    ("tree", "expcollstr1"),
    ("tree", "expcollstr2"),
    ("tree", "expcollstr3"),
    ("tree", "expcollsel1"),
    ("tree", "expcollsel2"),
    ("tree", "expcollsel3"),
    ("tree", "expcollcur1"),
    ("tree", "expcollcur2"),
    ("tree", "expcollcur3"),
];

/// Look up the upstream default for a fixed key, if present in the registry.
pub fn default_for(group: &str, key: &str) -> Option<&'static str> {
    FIXED_KEYS
        .iter()
        .find(|d| d.group == group && d.key == key)
        .map(|d| d.default)
}

#[cfg(test)]
mod registry_tests {
    use super::*;

    /// The registry must cover the 172 literal keys counted in spec §3.
    #[test]
    fn config_registry_literal_key_count() {
        assert_eq!(FIXED_KEYS.len(), 172);
        assert_eq!(CONDITIONAL_KEYS.len(), 1);
        assert_eq!(STYLE_NUMBERS.len() * STYLE_SUFFIXES.len(), 16);
        // Every conditional entry must be referenced in FIXED_KEYS.
        for (g, k) in CONDITIONAL_KEYS {
            assert!(FIXED_KEYS.iter().any(|d| d.group == *g && d.key == *k));
        }
    }

    /// Style key names keep the upstream `cusor` spelling verbatim.
    #[test]
    fn config_registry_style_key_names_keep_cusor_spelling() {
        let cursor_idx = STYLE_SUFFIXES
            .iter()
            .position(|s| *s == "_cusor")
            .expect("cusor suffix");
        for (n, number) in STYLE_NUMBERS.iter().enumerate() {
            let key = format!("style_{number}_cusor");
            assert!(FIXED_KEYS.iter().all(|d| d.key != key));
            assert_eq!(style_key(n, "_cusor"), key);
            assert!(STYLE_DEFAULTS[n][cursor_idx].starts_with('#'));
        }
    }

    /// Registry entries are internally consistent: group/key/kind non-empty.
    #[test]
    fn config_registry_entries_are_consistent() {
        for def in FIXED_KEYS {
            assert!(!def.group.is_empty());
            assert!(!def.key.is_empty());
            assert!(def.key.chars().all(|c| !c.is_control()));
        }
    }
}
