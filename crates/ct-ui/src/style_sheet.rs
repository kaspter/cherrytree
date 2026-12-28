//! Style sheet: upstream dynamic CSS tokens, widget metrics, font roles and
//! action-icon stock resolution.
//!
//! Upstream builds the in-app stylesheet at runtime by concatenating CSS text
//! in `CtMainWin` (`out/oracle-src/src/ct/ct_main_win.cc:867-920`) and loads it
//! through `Gtk::CssProvider` at application priority. This module transcribes
//! that table into display-free pure data; no GPUI view, no embedded font or
//! icon asset and no third-party crate is introduced here.
//!
//! Source indices:
//! - `docs/rust/spec/ui-assets/themes-css.md` §2 (tree explorer tokens),
//!   §3.1 (default scheme mapping), §4 (dynamic CSS classes/rules),
//!   §5 (font defaults).
//! - `docs/rust/spec/ui-assets/icons.md` §3 (action → stock icon table).
//!
//! Declarations the current GPUI style surface cannot express are flagged
//! [`CssDeclaration::expressible`] = `false` with a note; they are recorded
//! as known-diff candidates instead of being silently dropped at render.

use crate::tree::icons::icon_bytes;

/// Upstream GTK CSS class names (`themes-css.md` §4.1).
pub mod css_class {
    /// `.ct-app-win` — main window.
    pub const APP_WIN: &str = ".ct-app-win";
    /// `.ct-view-panel` — text view container.
    pub const VIEW_PANEL: &str = ".ct-view-panel";
    /// `.ct-view-rich-text` — rich text view variant.
    pub const VIEW_RICH_TEXT: &str = ".ct-view-rich-text";
    /// `.ct-view-plain-text` — plain text view variant.
    pub const VIEW_PLAIN_TEXT: &str = ".ct-view-plain-text";
    /// `.ct-view-code` — code view variant.
    pub const VIEW_CODE: &str = ".ct-view-code";
    /// `.ct-view-no-scroll-beyond` — scroll-beyond-last-line disabled variant.
    pub const VIEW_NO_SCROLL_BEYOND: &str = ".ct-view-no-scroll-beyond";
    /// `.ct-tree-panel` — tree explorer.
    pub const TREE_PANEL: &str = ".ct-tree-panel";
    /// `.ct-tree-scroll-panel` — tree scroll container.
    pub const TREE_SCROLL_PANEL: &str = ".ct-tree-scroll-panel";
    /// `.ct-header-panel` — node name header panel.
    pub const HEADER_PANEL: &str = ".ct-header-panel";
    /// `.ct-table` — generic table.
    pub const TABLE: &str = ".ct-table";
    /// `.ct-table-light` — light table variant.
    pub const TABLE_LIGHT: &str = ".ct-table-light";
    /// `.ct-table-header-cell` — table header cell.
    pub const TABLE_HEADER_CELL: &str = ".ct-table-header-cell";
    /// `.ct-codebox` — code box container.
    pub const CODEBOX: &str = ".ct-codebox";
    /// `.ct-cboxtoolbar` — code box toolbar.
    pub const CBOX_TOOLBAR: &str = ".ct-cboxtoolbar";
    /// `.ct-toolbar4` — GTK4 toolbar.
    pub const TOOLBAR4: &str = ".ct-toolbar4";
    /// `.ct-toolbar4-btn` — toolbar button.
    pub const TOOLBAR4_BTN: &str = ".ct-toolbar4-btn";
    /// `.ct-toolbar4-btn-group` — grouped toolbar buttons.
    pub const TOOLBAR4_BTN_GROUP: &str = ".ct-toolbar4-btn-group";
    /// `.ct-toolbar4-btn-left` — left member of a button group.
    pub const TOOLBAR4_BTN_LEFT: &str = ".ct-toolbar4-btn-left";
    /// `.ct-toolbar4-btn-right` — right member of a button group.
    pub const TOOLBAR4_BTN_RIGHT: &str = ".ct-toolbar4-btn-right";
    /// `.ct-toolbar4-menu-btn` — toolbar menu (split) button.
    pub const TOOLBAR4_MENU_BTN: &str = ".ct-toolbar4-menu-btn";
    /// `.ct-toolbar4-separator` — toolbar separator.
    pub const TOOLBAR4_SEPARATOR: &str = ".ct-toolbar4-separator";
    /// `.ct-status-bar` — status bar.
    pub const STATUS_BAR: &str = ".ct-status-bar";

    /// Every class listed in `themes-css.md` §4.1, in spec order.
    pub const ALL: [&str; 22] = [
        APP_WIN,
        VIEW_PANEL,
        VIEW_RICH_TEXT,
        VIEW_PLAIN_TEXT,
        VIEW_CODE,
        VIEW_NO_SCROLL_BEYOND,
        TREE_PANEL,
        TREE_SCROLL_PANEL,
        HEADER_PANEL,
        TABLE,
        TABLE_LIGHT,
        TABLE_HEADER_CELL,
        CODEBOX,
        CBOX_TOOLBAR,
        TOOLBAR4,
        TOOLBAR4_BTN,
        TOOLBAR4_BTN_GROUP,
        TOOLBAR4_BTN_LEFT,
        TOOLBAR4_BTN_RIGHT,
        TOOLBAR4_MENU_BTN,
        TOOLBAR4_SEPARATOR,
        STATUS_BAR,
    ];
}

/// One transcribed upstream CSS declaration bound to a GPUI style slot.
///
/// Colors that upstream fills from config tokens (`ttDefFg`, `ttDefBg`,
/// `ttSelFg`, `ttSelBg`) keep their token name in [`Self::value`]; the shell
/// resolves them against the active theme at render time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CssDeclaration {
    /// Upstream GTK CSS selector (class names in [`css_class`]).
    pub selector: &'static str,
    /// CSS property name.
    pub property: &'static str,
    /// Literal upstream value, or the upstream config token name.
    pub value: &'static str,
    /// Whether the current GPUI style surface can express this declaration.
    /// `false` items are known-diff candidates and must not be silently dropped.
    pub expressible: bool,
    /// Free-form note: upstream source, platform gate, or GPUI gap.
    pub note: Option<&'static str>,
}

/// Dynamic CSS declarations transcribed from `ct_main_win.cc:871-910`.
///
/// Font declarations carry the [`FontRole`] upstream config key in `value`;
/// the concrete Pango description comes from the shell config snapshot.
pub const CSS_DECLARATIONS: &[CssDeclaration] = &[
    CssDeclaration {
        selector: css_class::VIEW_PANEL,
        property: "font",
        value: "rtFont",
        expressible: true,
        note: Some("ct_main_win.cc:871; rich text view font"),
    },
    CssDeclaration {
        selector: css_class::VIEW_PANEL,
        property: "font",
        value: "ptFont",
        expressible: true,
        note: Some("ct_main_win.cc:872; plain text view font"),
    },
    CssDeclaration {
        selector: css_class::VIEW_PANEL,
        property: "font",
        value: "codeFont",
        expressible: true,
        note: Some("ct_main_win.cc:873; code view font"),
    },
    CssDeclaration {
        selector: css_class::VIEW_PANEL,
        property: "padding-bottom",
        value: "400px",
        expressible: false,
        note: Some("ct_main_win.cc:876; only when scrollBeyondLastLine; GTK<4 only"),
    },
    CssDeclaration {
        selector: css_class::VIEW_NO_SCROLL_BEYOND,
        property: "padding-bottom",
        value: "0",
        expressible: false,
        note: Some("ct_main_win.cc:878; GTK<4 only"),
    },
    CssDeclaration {
        selector: css_class::CBOX_TOOLBAR,
        property: "background-color",
        value: "transparent",
        expressible: true,
        note: Some("ct_main_win.cc:879"),
    },
    CssDeclaration {
        selector: css_class::CODEBOX,
        property: "font",
        value: "ptFont",
        expressible: true,
        note: Some("ct_main_win.cc:880; plain code box font"),
    },
    CssDeclaration {
        selector: css_class::CODEBOX,
        property: "font",
        value: "codeFont",
        expressible: true,
        note: Some("ct_main_win.cc:881"),
    },
    CssDeclaration {
        selector: css_class::TREE_PANEL,
        property: "font",
        value: "treeFont",
        expressible: true,
        note: Some("ct_main_win.cc:882"),
    },
    CssDeclaration {
        selector: css_class::TABLE_LIGHT,
        property: "font",
        value: "rtFont",
        expressible: true,
        note: Some("ct_main_win.cc:883"),
    },
    CssDeclaration {
        selector: css_class::TREE_PANEL,
        property: "color",
        value: "ttDefFg",
        expressible: true,
        note: Some("ct_main_win.cc:885; tree explorer foreground"),
    },
    CssDeclaration {
        selector: css_class::TREE_PANEL,
        property: "background-color",
        value: "ttDefBg",
        expressible: true,
        note: Some("ct_main_win.cc:885; tree explorer background"),
    },
    CssDeclaration {
        selector: css_class::TREE_PANEL,
        property: "color",
        value: "ttSelFg",
        expressible: false,
        note: Some("ct_main_win.cc:886; :selected state; GPUI selection styling pending"),
    },
    CssDeclaration {
        selector: css_class::TREE_PANEL,
        property: "background",
        value: "ttSelBg",
        expressible: false,
        note: Some("ct_main_win.cc:886; :selected state; GPUI selection styling pending"),
    },
    CssDeclaration {
        selector: css_class::TREE_SCROLL_PANEL,
        property: "background-color",
        value: "ttDefBg",
        expressible: true,
        note: Some("ct_main_win.cc:887"),
    },
    CssDeclaration {
        selector: css_class::HEADER_PANEL,
        property: "background-color",
        value: "ttDefBg",
        expressible: true,
        note: Some("ct_main_win.cc:888"),
    },
    CssDeclaration {
        selector: css_class::HEADER_PANEL,
        property: "margin",
        value: "2px",
        expressible: true,
        note: Some("ct_main_win.cc:889; header panel buttons"),
    },
    CssDeclaration {
        selector: css_class::HEADER_PANEL,
        property: "padding",
        value: "0 4px 0 4px",
        expressible: true,
        note: Some("ct_main_win.cc:889; header panel buttons"),
    },
    CssDeclaration {
        selector: css_class::STATUS_BAR,
        property: "margin",
        value: "0",
        expressible: true,
        note: Some("ct_main_win.cc:890"),
    },
    CssDeclaration {
        selector: "scrollbar slider",
        property: "min-width",
        value: "scrollSliderMin",
        expressible: false,
        note: Some("ct_main_win.cc:895; config-dependent scrollbar slider size"),
    },
    CssDeclaration {
        selector: "scrollbar slider",
        property: "min-height",
        value: "scrollSliderMin",
        expressible: false,
        note: Some("ct_main_win.cc:895; config-dependent scrollbar slider size"),
    },
    CssDeclaration {
        selector: css_class::TABLE_HEADER_CELL,
        property: "font-weight",
        value: "bold",
        expressible: true,
        note: Some("ct_main_win.cc:897"),
    },
    CssDeclaration {
        selector: css_class::TABLE,
        property: "background",
        value: "#cccccc",
        expressible: true,
        note: Some("ct_main_win.cc:898; table grid background"),
    },
    CssDeclaration {
        selector: css_class::TABLE,
        property: "border",
        value: "1px solid gray",
        expressible: true,
        note: Some("ct_main_win.cc:898; table grid border"),
    },
    CssDeclaration {
        selector: "toolbar",
        property: "padding",
        value: "2px 2px 2px 2px",
        expressible: true,
        note: Some("ct_main_win.cc:899"),
    },
    CssDeclaration {
        selector: "toolbar button",
        property: "padding",
        value: "0",
        expressible: true,
        note: Some("ct_main_win.cc:900"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN,
        property: "margin",
        value: "0",
        expressible: true,
        note: Some("ct_main_win.cc:902"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN,
        property: "padding",
        value: "0 2px 0 2px",
        expressible: true,
        note: Some("ct_main_win.cc:902"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN,
        property: "min-width",
        value: "20px",
        expressible: true,
        note: Some("ct_main_win.cc:902"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN,
        property: "min-height",
        value: "20px",
        expressible: true,
        note: Some("ct_main_win.cc:902"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN_GROUP,
        property: "margin",
        value: "0",
        expressible: true,
        note: Some("ct_main_win.cc:903"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN_LEFT,
        property: "border-radius",
        value: "3px 0 0 3px",
        expressible: true,
        note: Some("ct_main_win.cc:904"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN_LEFT,
        property: "padding",
        value: "0 3px 0 3px",
        expressible: true,
        note: Some("ct_main_win.cc:904"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN_LEFT,
        property: "margin-right",
        value: "-1px",
        expressible: false,
        note: Some("ct_main_win.cc:904; negative margin overlaps group border"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN_RIGHT,
        property: "border-radius",
        value: "0 3px 3px 0",
        expressible: true,
        note: Some("ct_main_win.cc:905"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN_RIGHT,
        property: "padding",
        value: "0 2px 0 2px",
        expressible: true,
        note: Some("ct_main_win.cc:905"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_BTN_RIGHT,
        property: "border-left",
        value: "1px solid rgba(0,0,0,0.15)",
        expressible: true,
        note: Some("ct_main_win.cc:905"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_MENU_BTN,
        property: "border-left",
        value: "2px solid rgba(0,0,0,0.2)",
        expressible: true,
        note: Some("ct_main_win.cc:906"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_MENU_BTN,
        property: "padding",
        value: "0 4px 0 6px",
        expressible: true,
        note: Some("ct_main_win.cc:906"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_SEPARATOR,
        property: "margin",
        value: "0 3px 0 3px",
        expressible: true,
        note: Some("ct_main_win.cc:907"),
    },
    CssDeclaration {
        selector: css_class::TOOLBAR4_SEPARATOR,
        property: "min-width",
        value: "1px",
        expressible: true,
        note: Some("ct_main_win.cc:907"),
    },
    CssDeclaration {
        selector: "textview border",
        property: "background-color",
        value: "transparent",
        expressible: true,
        note: Some("ct_main_win.cc:910; keep PNG background transparency"),
    },
];

/// Widget metrics transcribed from the upstream dynamic CSS.
///
/// Units are pixels, matching the upstream GTK CSS. Padding arrays follow the
/// GTK/CSS order `[top, right, bottom, left]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetMetrics {
    /// Header panel button margin (`ct-header-panel button`).
    pub header_button_margin_px: u32,
    /// Header panel button padding `0 4px 0 4px`.
    pub header_button_padding_px: [u32; 4],
    /// Toolbar button margin.
    pub toolbar_button_margin_px: u32,
    /// Toolbar button padding `0 2px 0 2px`.
    pub toolbar_button_padding_px: [u32; 4],
    /// Toolbar button minimum width.
    pub toolbar_button_min_width_px: u32,
    /// Toolbar button minimum height.
    pub toolbar_button_min_height_px: u32,
    /// Rounded corner radius on the outer side of a button group.
    pub toolgroup_side_radius_px: u32,
    /// Toolbar separator margin `0 3px 0 3px`.
    pub toolbar_separator_margin_px: [u32; 4],
    /// Toolbar separator minimum width.
    pub toolbar_separator_min_width_px: u32,
    /// Table grid background (`#cccccc`).
    pub table_grid_background: &'static str,
    /// Table grid border (`1px solid gray`).
    pub table_grid_border: &'static str,
    /// View panel bottom padding when scroll-beyond-last-line is on.
    pub view_panel_padding_bottom_px: u32,
}

/// Fixed widget metrics from `ct_main_win.cc:889-907`.
pub const METRICS: WidgetMetrics = WidgetMetrics {
    header_button_margin_px: 2,
    header_button_padding_px: [0, 4, 0, 4],
    toolbar_button_margin_px: 0,
    toolbar_button_padding_px: [0, 2, 0, 2],
    toolbar_button_min_width_px: 20,
    toolbar_button_min_height_px: 20,
    toolgroup_side_radius_px: 3,
    toolbar_separator_margin_px: [0, 3, 0, 3],
    toolbar_separator_min_width_px: 1,
    table_grid_background: "#cccccc",
    table_grid_border: "1px solid gray",
    view_panel_padding_bottom_px: 400,
};

/// Font role consumed by an upstream view (`themes-css.md` §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontRole {
    /// Rich Text view (`rtFont`).
    RichText,
    /// Plain Text view (`ptFont`).
    PlainText,
    /// Tree Explorer (`treeFont`).
    Tree,
    /// CodeBox / code view (`codeFont`).
    CodeBox,
    /// Terminal VTE (`vteFont`).
    Terminal,
    /// Monospace fallback (`monospaceFont`).
    Monospace,
}

impl FontRole {
    /// All font roles in spec order.
    pub const ALL: [Self; 6] = [
        Self::RichText,
        Self::PlainText,
        Self::Tree,
        Self::CodeBox,
        Self::Terminal,
        Self::Monospace,
    ];

    /// Upstream config key (`ct_config.h` font members).
    pub const fn config_key(self) -> &'static str {
        match self {
            Self::RichText => "rtFont",
            Self::PlainText => "ptFont",
            Self::Tree => "treeFont",
            Self::CodeBox => "codeFont",
            Self::Terminal => "vteFont",
            Self::Monospace => "monospaceFont",
        }
    }

    /// Upstream Pango font description default (`ct_const.h:74-79`).
    pub const fn upstream_default(self) -> &'static str {
        match self {
            Self::RichText => "Sans 11",
            Self::PlainText => "Sans 11",
            Self::Tree => "Sans 10",
            Self::CodeBox => "Monospace 11",
            Self::Terminal => "Monospace 10",
            Self::Monospace => "Monospace 11",
        }
    }
}

/// Action id → stock icon name pairs, transcribed from the P0.2 action
/// registry (`docs/rust/spec/ui-assets/actions.json`) and `icons.md` §3.
///
/// The special upstream reference `CtConst::APP_NAME` resolves to the
/// `cherrytree` stock application logo (`icons.md` §4). A single action may
/// carry two stock icons (e.g. `menubar_in_titlebar`, toggled by config);
/// both pairs are listed and the view selects the variant at render time.
pub const ACTION_ICONS: &[(&str, &str)] = &[
    ("TreeDateSubMenu", "ct_calendar"),
    ("TreeMoveSubMenu", "ct_go-jump"),
    ("TreeSortSubMenu", "ct_sort-asc"),
    ("BookmarksSubMenu", "ct_pin"),
    ("ImportSubMenu", "ct_import_in_cherrytree"),
    ("ExportSubMenu", "ct_export_from_cherrytree"),
    ("PrefSubMenu", "ct_preferences"),
    ("RecentDocsSubMenu", "ct_open"),
    ("ChangeCaseSubMenu", "ct_case_toggle"),
    ("ListSubMenu", "ct_list_bulleted"),
    ("JustifySubMenu", "ct_justify-center"),
    ("FontSubMenu", "ct_fonts"),
    ("HeadingSubMenu", "ct_fmt-txt-h1"),
    ("InsertSubMenu", "ct_insert"),
    ("FindSubMenu", "ct_find"),
    ("ReplaceSubMenu", "ct_find_replace"),
    ("RowSubMenu", "ct_edit"),
    ("TableSubMenu", "ct_table_edit"),
    ("CodeBoxSubMenu", "ct_codebox_edit"),
    ("FormattingSubMenu", "ct_fmt-txt"),
    ("ct_new_inst", "ct_new-instance"),
    ("ct_open_file", "ct_open"),
    ("ct_open_folder", "ct_open"),
    ("ct_save", "ct_save"),
    ("ct_vacuum", "ct_clear"),
    ("ct_save_as", "ct_save-as"),
    ("print_page_setup", "ct_print"),
    ("do_print", "ct_print"),
    ("preferences_dlg", "ct_preferences"),
    ("pref_import", "ct_import_in_cherrytree"),
    ("pref_export", "ct_export_from_cherrytree"),
    ("tree_parse_info", "ct_info"),
    ("doc_path_clip", "ct_edit_copy"),
    ("quit_app", "ct_quit-app"),
    ("exit_app", "ct_quit-app"),
    ("act_undo", "ct_undo"),
    ("act_redo", "ct_redo"),
    ("handle_image", "ct_image_insert"),
    ("handle_latex", "ct_latex_insert"),
    ("handle_table", "ct_table_insert"),
    ("handle_codebox", "ct_codebox_insert"),
    ("handle_embfile", "ct_file_icon"),
    ("handle_link", "ct_link_handle"),
    ("handle_anchor", "ct_anchor_insert"),
    ("insert_toc", "ct_index"),
    ("insert_timestamp", "ct_timestamp"),
    ("insert_special_char", "ct_insert"),
    ("insert_horiz_rule", "ct_horiz_rule"),
    ("case_down", "ct_case_lower"),
    ("case_up", "ct_case_upper"),
    ("case_tggl", "ct_case_toggle"),
    ("cut_plain", "ct_edit_cut"),
    ("copy_plain", "ct_edit_copy"),
    ("paste_plain", "ct_edit_paste"),
    ("cut_row", "ct_edit_cut"),
    ("copy_row", "ct_edit_copy"),
    ("del_row", "ct_edit_delete"),
    ("dup_row", "ct_add"),
    ("mv_up_row", "ct_go-up"),
    ("mv_down_row", "ct_go-down"),
    ("table_cut", "ct_edit_cut"),
    ("table_copy", "ct_edit_copy"),
    ("table_delete", "ct_edit_delete"),
    ("table_column_add", "ct_add"),
    ("table_column_cut", "ct_edit_cut"),
    ("table_column_copy", "ct_edit_copy"),
    ("table_column_paste", "ct_edit_paste"),
    ("table_column_delete", "ct_edit_delete"),
    ("table_column_left", "ct_go-back"),
    ("table_column_right", "ct_go-forward"),
    ("table_column_increase_width", "ct_go-forward"),
    ("table_column_decrease_width", "ct_go-back"),
    ("table_row_add", "ct_add"),
    ("table_row_cut", "ct_edit_cut"),
    ("table_row_copy", "ct_edit_copy"),
    ("table_row_paste", "ct_edit_paste"),
    ("table_row_delete", "ct_edit_delete"),
    ("table_row_up", "ct_go-up"),
    ("table_row_down", "ct_go-down"),
    ("table_rows_sort_descending", "ct_sort-desc"),
    ("table_rows_sort_ascending", "ct_sort-asc"),
    ("table_edit_properties", "ct_table_edit"),
    ("table_export", "ct_table_save"),
    ("codebox_change_properties", "ct_codebox_edit"),
    ("codebox_load_from_file", "ct_from_txt"),
    ("codebox_save_to_file", "ct_to_txt"),
    ("codebox_cut", "ct_edit_cut"),
    ("codebox_copy", "ct_edit_copy"),
    ("codebox_copy_content", "ct_edit_copy"),
    ("codebox_delete", "ct_edit_delete"),
    ("codebox_delete_keeping_text", "ct_edit_delete"),
    ("codebox_increase_width", "ct_go-forward"),
    ("codebox_decrease_width", "ct_go-back"),
    ("codebox_increase_height", "ct_go-down"),
    ("codebox_decrease_height", "ct_go-up"),
    ("fmt_clone", "ct_fmt-txt-clone"),
    ("fmt_latest", "ct_fmt-txt-latest"),
    ("fmt_rm", "ct_fmt-txt-clear"),
    ("fmt_color_fg", "ct_color_fg"),
    ("fmt_color_bg", "ct_color_bg"),
    ("fmt_bold", "ct_fmt-txt-bold"),
    ("fmt_italic", "ct_fmt-txt-italic"),
    ("fmt_underline", "ct_fmt-txt-underline"),
    ("fmt_strikethrough", "ct_fmt-txt-strikethrough"),
    ("fmt_h1", "ct_fmt-txt-h1"),
    ("fmt_h2", "ct_fmt-txt-h2"),
    ("fmt_h3", "ct_fmt-txt-h3"),
    ("fmt_h4", "ct_fmt-txt-h4"),
    ("fmt_h5", "ct_fmt-txt-h5"),
    ("fmt_h6", "ct_fmt-txt-h6"),
    ("fmt_small", "ct_fmt-txt-small"),
    ("fmt_subscript", "ct_fmt-txt-subscript"),
    ("fmt_superscript", "ct_fmt-txt-superscript"),
    ("fmt_monospace", "ct_fmt-txt-monospace"),
    ("handle_bull_list", "ct_list_bulleted"),
    ("handle_num_list", "ct_list_numbered"),
    ("handle_todo_list", "ct_list_todo"),
    ("fmt_justify_left", "ct_justify-left"),
    ("fmt_justify_center", "ct_justify-center"),
    ("fmt_justify_right", "ct_justify-right"),
    ("fmt_justify_fill", "ct_justify-fill"),
    ("fmt_indent", "ct_fmt-indent"),
    ("fmt_unindent", "ct_fmt-unindent"),
    ("head_expand", "ct_arrow-down"),
    ("head_collapse", "ct_arrow-left"),
    ("spellcheck_toggle", "ct_spell-check"),
    ("vim_mode_toggle", "ct_vim"),
    ("strip_trail_spaces", "ct_clear"),
    ("repl_tabs_spaces", "ct_find_replace"),
    ("command_palette", "ct_execute"),
    ("exec_code_all", "ct_play"),
    ("exec_code_los", "ct_play"),
    ("go_node_prev", "ct_go-back"),
    ("go_node_next", "ct_go-forward"),
    ("tree_add_node", "ct_tree-node-add"),
    ("tree_add_subnode", "ct_tree-subnode-add"),
    ("tree_dup_node", "ct_tree-node-dupl"),
    ("tree_dup_node_subnodes", "ct_tree-nodesub-dupl"),
    ("tree_shared_node", "ct_tree-node-shared"),
    ("tree_copy_node_subnodes", "ct_edit_copy"),
    ("tree_paste_node_subnodes", "ct_edit_paste"),
    ("tree_node_date_root", "ct_calendar"),
    ("tree_node_date_sel", "ct_calendar"),
    ("tree_node_date_tomorrow_root", "ct_calendar"),
    ("tree_node_date_tomorrow_sel", "ct_calendar"),
    ("tree_node_prop", "ct_cherry_edit"),
    ("tree_node_toggle_ro", "ct_locked"),
    ("tree_node_link", "ct_node_link"),
    ("child_nodes_inherit_syntax", "ct_execute"),
    ("handle_bookmarks", "ct_edit"),
    ("node_bookmark", "ct_pin-add"),
    ("node_unbookmark", "ct_pin-remove"),
    ("nodes_all_expand", "ct_zoom-in"),
    ("nodes_all_collapse", "ct_zoom-out"),
    ("tree_node_up", "ct_go-up"),
    ("tree_node_down", "ct_go-down"),
    ("tree_node_left", "ct_go-back"),
    ("tree_node_right", "ct_go-forward"),
    ("tree_node_new_father", "ct_go-jump"),
    ("tree_all_sort_asc", "ct_sort-asc"),
    ("tree_all_sort_desc", "ct_sort-desc"),
    ("tree_sibl_sort_asc", "ct_sort-asc"),
    ("tree_sibl_sort_desc", "ct_sort-desc"),
    ("tree_node_del", "ct_edit_delete"),
    ("select_node", "ct_find"),
    ("find_in_node_names", "ct_find"),
    ("find_in_node", "ct_find_sel"),
    ("find_in_allnodes", "ct_find_all"),
    ("find_iter_fw", "ct_find_again"),
    ("find_iter_bw", "ct_find_back"),
    ("replace_in_node", "ct_replace_sel"),
    ("replace_in_allnodes", "ct_replace_all"),
    ("replace_iter_fw", "ct_replace_again"),
    ("toggle_show_allmatches_dlg", "ct_find"),
    ("tree_clear_exclude_from_search", "ct_clear"),
    ("toggle_show_tree", "ct_cherries"),
    ("toggle_show_vte", "ct_term"),
    ("toggle_focus_vte_text", "ct_go-jump"),
    ("toggle_show_menubar", "ct_menubar"),
    ("toggle_show_toolbar", "ct_toolbar"),
    ("toggle_show_statusbar", "ct_statusbar"),
    ("toggle_show_treelines", "ct_treelines"),
    ("toggle_show_node_name_head", "ct_node_name_header"),
    ("toggle_focus_tree_text", "ct_go-jump"),
    ("toolbar_icons_size_p", "ct_add"),
    ("toolbar_icons_size_m", "ct_remove"),
    ("more_visit_nnh", "ct_add"),
    ("less_visit_nnh", "ct_remove"),
    ("toggle_fullscreen", "ct_fullscreen"),
    ("toggle_always_on_top", "ct_pin"),
    ("menubar_in_titlebar", "ct_mb_in_tb_no"),
    ("menubar_in_titlebar", "ct_mb_in_tb_yes"),
    ("import_ct_file", "ct_from_cherrytree"),
    ("import_ct_folder", "ct_from_cherrytree"),
    ("import_indented_list", "ct_from_txt"),
    ("import_txt_file", "ct_from_txt"),
    ("import_txt_folder", "ct_from_txt"),
    ("import_html_file", "ct_from_html"),
    ("import_html_folder", "ct_from_html"),
    ("import_md_file", "ct_import_in_cherrytree"),
    ("import_md_folder", "ct_import_in_cherrytree"),
    ("import_gnote", "ct_import_in_cherrytree"),
    ("import_keepnote", "ct_import_in_cherrytree"),
    ("import_leo", "ct_import_in_cherrytree"),
    ("import_mempad", "ct_import_in_cherrytree"),
    ("import_notecase", "ct_import_in_cherrytree"),
    ("import_rednotebook", "ct_import_in_cherrytree"),
    ("import_tomboy", "ct_import_in_cherrytree"),
    ("import_treepad", "ct_import_in_cherrytree"),
    ("import_zim", "ct_import_in_cherrytree"),
    ("export_pdf", "ct_to_pdf"),
    ("export_html", "ct_to_html"),
    ("export_txt", "ct_to_txt"),
    ("export_ct", "ct_to_cherrytree"),
    ("ct_check_newer", "ct_network"),
    ("ct_homepage", "ct_globe"),
    ("ct_github", "ct_github"),
    ("ct_issues", "ct_bug"),
    ("ct_donate", "ct_heart"),
    ("ct_help", "ct_help"),
    ("ct_about", "ct_about"),
    ("open_cfg_folder", "ct_directory"),
    ("anch_cut", "ct_edit_cut"),
    ("anch_copy", "ct_edit_copy"),
    ("anch_del", "ct_edit_delete"),
    ("anch_edit", "ct_anchor_edit"),
    ("anch_link", "ct_anchor_link"),
    ("emb_file_cut", "ct_edit_cut"),
    ("emb_file_copy", "ct_edit_copy"),
    ("emb_file_del", "ct_edit_delete"),
    ("emb_file_save", "ct_save-as"),
    ("emb_file_open", "ct_open"),
    ("emb_file_rename", "ct_edit"),
    ("tex_save", "ct_latex_save"),
    ("tex_edit", "ct_latex_edit"),
    ("tex_cut", "ct_edit_cut"),
    ("tex_copy", "ct_edit_copy"),
    ("tex_del", "ct_edit_delete"),
    ("img_save", "ct_image_save"),
    ("img_edit", "ct_image_edit"),
    ("img_cut", "ct_edit_cut"),
    ("img_copy", "ct_edit_copy"),
    ("img_del", "ct_edit_delete"),
    ("img_link_edit", "ct_link_handle"),
    ("img_link_dismiss", "ct_clear"),
    ("toggle_show_mainwin", "cherrytree"),
    ("apply_tag_link", "ct_link_handle"),
    ("link_cut", "ct_edit_cut"),
    ("link_copy", "ct_edit_copy"),
    ("link_dismiss", "ct_clear"),
    ("link_delete", "ct_edit_delete"),
    ("term_copy", "ct_edit_copy"),
    ("term_paste", "ct_edit_paste"),
    ("term_reset", "ct_clear"),
];

/// Action ids whose upstream stock icon has no embedded asset yet.
///
/// Entries are `(action id, stock name)`. The set is empty while every
/// referenced stem resolves against the 372 embedded root SVGs (parity
/// matrix §20.1); any future asset gap must be listed here rather than
/// rendered as a placeholder or fabricated resource.
pub const MISSING_ACTION_ICONS: &[(&str, &str)] = &[];

/// Resolve the stock icon name for an action id; `None` when the action has
/// no upstream image or the id is unknown. Actions with two variants return
/// the first registered pair; inspect [`ACTION_ICONS`] for the alternate.
pub fn icon_for_action(action_id: &str) -> Option<&'static str> {
    ACTION_ICONS
        .iter()
        .find(|(id, _)| *id == action_id)
        .map(|(_, icon)| *icon)
}

/// Resolve an action icon to embedded SVG bytes.
///
/// Returns `None` when the action has no icon, or the stock name has no
/// embedded asset (cross-checked against [`MISSING_ACTION_ICONS`] in tests).
pub fn resolve_action_icon(action_id: &str) -> Option<(&'static str, &'static [u8])> {
    let stock = icon_for_action(action_id)?;
    let bytes = icon_bytes(stock)?;
    Some((stock, bytes))
}

/// Look up embedded SVG bytes for a stock icon name; `None` if absent.
pub fn embedded_icon_bytes(name: &str) -> Option<&'static [u8]> {
    icon_bytes(name)
}
