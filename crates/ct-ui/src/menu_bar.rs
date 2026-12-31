//! T8.2 real menu bar: upstream menu-tree model, i18n / shortcut resolution
//! and the GPUI view assembly.
//!
//! The frozen layout mirrors the upstream menubar XML
//! (`src/ct/ct_menu_ui.cc:113-407`; P0.2 `docs/rust/spec/ui-assets/menus.md`
//! §1): ten top-level menus, submenus, separators and action ids. Command
//! metadata (label, shortcut, icon, description, editable flag) is resolved
//! from the existing [`CommandRegistry`]; this module does not maintain a
//! second command table. Actions absent from the registry are marked
//! [`ItemState::Missing`], render disabled and never receive a fake handler.
//! Activation requests are handed to the shell through [`MenuSink`]; the actual
//! command dispatch, runtime sensitivity (read-only / context gating) and
//! checked-state evaluation are attached by T8.6.
//!
//! The model ([`MenuModel`]) is display-free and unit-tested headless.
//! [`MenuBarView`] is the GPUI assembly the shell mounts behind the reserved
//! menu slot; popup-window grab/hover submenu behaviour is refined during
//! T8.6 integration.

use std::sync::Arc;

use gpui_kit::{
    BoxShadow, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement, Render, Rgba,
    Styled, Window, deferred, div, point, px,
};

use crate::click_id::clickable;
use crate::commands::CommandRegistry;
use crate::i18n::I18n;
use crate::theme::{Color, ShellColors};

// ---------------------------------------------------------------------------
// Frozen upstream layout
// ---------------------------------------------------------------------------

/// A static menu-tree node transcribed from the upstream menubar XML.
///
/// The layout carries only the menu structure (id, upstream label, submenu
/// children, separators). Command metadata comes from the registry at model
/// build time; no second command table is kept here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayoutNode {
    /// A leaf action; `label` is the upstream msgid, used only when the
    /// action cannot be resolved from the registry.
    Action {
        id: &'static str,
        label: &'static str,
    },
    /// A nested submenu; `dynamic` marks menus filled at runtime from the
    /// recent-documents / bookmarks lists (menus.md §3).
    Submenu {
        id: &'static str,
        label: &'static str,
        icon: &'static str,
        dynamic: bool,
        children: &'static [LayoutNode],
    },
    /// A horizontal separator between groups.
    Separator,
}

/// A frozen top-level menu in menubar order.
struct LayoutTop {
    id: &'static str,
    label: &'static str,
    /// Filled at runtime from the bookmarks list (menus.md §3).
    dynamic: bool,
    children: &'static [LayoutNode],
}

/// Strip the GTK mnemonic marker (`_` preceding the underlined character).
fn strip_mnemonic(input: &str) -> String {
    input.chars().filter(|ch| *ch != '_').collect()
}

// --- File ------------------------------------------------------------------

const FILE_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "ct_new_inst",
        label: "New Instance...",
    },
    LayoutNode::Action {
        id: "ct_open_folder",
        label: "Open Folder...",
    },
    LayoutNode::Action {
        id: "ct_open_file",
        label: "Open File...",
    },
    LayoutNode::Submenu {
        id: "RecentDocsSubMenu",
        label: "_Recent Documents",
        icon: "ct_open",
        dynamic: true,
        children: &[],
    },
    LayoutNode::Separator,
    LayoutNode::Submenu {
        id: "ImportSubMenu",
        label: "_Import",
        icon: "ct_import_in_cherrytree",
        dynamic: false,
        children: &[
            LayoutNode::Action {
                id: "import_ct_folder",
                label: "From CherryTree Folder",
            },
            LayoutNode::Action {
                id: "import_ct_file",
                label: "From CherryTree File",
            },
            LayoutNode::Action {
                id: "import_indented_list",
                label: "From Indented List File",
            },
            LayoutNode::Action {
                id: "import_txt_file",
                label: "From Plain Text File",
            },
            LayoutNode::Action {
                id: "import_txt_folder",
                label: "From Folder of Plain Text Files",
            },
            LayoutNode::Action {
                id: "import_html_file",
                label: "From HTML File",
            },
            LayoutNode::Action {
                id: "import_html_folder",
                label: "From Folder of HTML Files",
            },
            LayoutNode::Action {
                id: "import_md_file",
                label: "From Markdown File",
            },
            LayoutNode::Action {
                id: "import_md_folder",
                label: "From Folder of Markdown Files",
            },
            LayoutNode::Action {
                id: "import_gnote",
                label: "From Gnote Folder",
            },
            LayoutNode::Action {
                id: "import_keepnote",
                label: "From KeepNote Folder",
            },
            LayoutNode::Action {
                id: "import_leo",
                label: "From Leo File",
            },
            LayoutNode::Action {
                id: "import_mempad",
                label: "From Mempad File",
            },
            LayoutNode::Action {
                id: "import_notecase",
                label: "From NoteCase HTML File",
            },
            LayoutNode::Action {
                id: "import_rednotebook",
                label: "From RedNotebook HTML File",
            },
            LayoutNode::Action {
                id: "import_tomboy",
                label: "From Tomboy Folder",
            },
            LayoutNode::Action {
                id: "import_treepad",
                label: "From Treepad Lite File",
            },
            LayoutNode::Action {
                id: "import_zim",
                label: "From Zim Folder",
            },
        ],
    },
    LayoutNode::Submenu {
        id: "ExportSubMenu",
        label: "_Export",
        icon: "ct_export_from_cherrytree",
        dynamic: false,
        children: &[
            LayoutNode::Action {
                id: "export_pdf",
                label: "Export To PDF",
            },
            LayoutNode::Action {
                id: "export_html",
                label: "Export To HTML",
            },
            LayoutNode::Action {
                id: "export_txt",
                label: "Export to Plain Text",
            },
            LayoutNode::Action {
                id: "export_ct",
                label: "Export To CherryTree",
            },
        ],
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "ct_vacuum",
        label: "Save and Vacuum",
    },
    LayoutNode::Action {
        id: "ct_save",
        label: "Save",
    },
    LayoutNode::Action {
        id: "ct_save_as",
        label: "Save As...",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "print_page_setup",
        label: "Page Setup...",
    },
    LayoutNode::Action {
        id: "do_print",
        label: "Print...",
    },
    LayoutNode::Separator,
    LayoutNode::Submenu {
        id: "PrefSubMenu",
        label: "_Preferences",
        icon: "ct_preferences",
        dynamic: false,
        children: &[
            LayoutNode::Action {
                id: "preferences_dlg",
                label: "Preferences",
            },
            LayoutNode::Action {
                id: "pref_import",
                label: "Import Preferences...",
            },
            LayoutNode::Action {
                id: "pref_export",
                label: "Export Preferences...",
            },
            LayoutNode::Action {
                id: "open_cfg_folder",
                label: "Open Preferences Directory",
            },
        ],
    },
    LayoutNode::Action {
        id: "tree_parse_info",
        label: "Tree Info",
    },
    LayoutNode::Action {
        id: "doc_path_clip",
        label: "Document Path to Clipboard",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "quit_app",
        label: "Quit",
    },
    LayoutNode::Action {
        id: "exit_app",
        label: "Exit CherryTree",
    },
];

// --- Edit -------------------------------------------------------------------

const EDIT_ROW_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "cut_row",
        label: "Cut Row",
    },
    LayoutNode::Action {
        id: "copy_row",
        label: "Copy Row",
    },
    LayoutNode::Action {
        id: "dup_row",
        label: "Duplicate Row",
    },
    LayoutNode::Action {
        id: "mv_up_row",
        label: "Move Up Row",
    },
    LayoutNode::Action {
        id: "mv_down_row",
        label: "Move Down Row",
    },
    LayoutNode::Action {
        id: "del_row",
        label: "Delete Row",
    },
];

const EDIT_TABLE_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "table_cut",
        label: "Cut Table",
    },
    LayoutNode::Action {
        id: "table_copy",
        label: "Copy Table",
    },
    LayoutNode::Action {
        id: "table_delete",
        label: "Delete Table",
    },
    LayoutNode::Action {
        id: "table_column_add",
        label: "Add Column",
    },
    LayoutNode::Action {
        id: "table_column_cut",
        label: "Cut Column",
    },
    LayoutNode::Action {
        id: "table_column_copy",
        label: "Copy Column",
    },
    LayoutNode::Action {
        id: "table_column_paste",
        label: "Paste Column",
    },
    LayoutNode::Action {
        id: "table_column_delete",
        label: "Delete Column",
    },
    LayoutNode::Action {
        id: "table_column_left",
        label: "Move Column Left",
    },
    LayoutNode::Action {
        id: "table_column_right",
        label: "Move Column Right",
    },
    LayoutNode::Action {
        id: "table_column_increase_width",
        label: "Increase Column Width",
    },
    LayoutNode::Action {
        id: "table_column_decrease_width",
        label: "Decrease Column Width",
    },
    LayoutNode::Action {
        id: "table_row_add",
        label: "Add Row",
    },
    LayoutNode::Action {
        id: "table_row_cut",
        label: "Cut Row",
    },
    LayoutNode::Action {
        id: "table_row_copy",
        label: "Copy Row",
    },
    LayoutNode::Action {
        id: "table_row_paste",
        label: "Paste Row",
    },
    LayoutNode::Action {
        id: "table_row_delete",
        label: "Delete Row",
    },
    LayoutNode::Action {
        id: "table_row_up",
        label: "Move Row Up",
    },
    LayoutNode::Action {
        id: "table_row_down",
        label: "Move Row Down",
    },
    LayoutNode::Action {
        id: "table_rows_sort_descending",
        label: "Sort Rows Descending",
    },
    LayoutNode::Action {
        id: "table_rows_sort_ascending",
        label: "Sort Rows Ascending",
    },
    LayoutNode::Action {
        id: "table_export",
        label: "Table Export...",
    },
    LayoutNode::Action {
        id: "table_edit_properties",
        label: "Edit Table Properties...",
    },
];

const EDIT_CODEBOX_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "codebox_cut",
        label: "Cut CodeBox",
    },
    LayoutNode::Action {
        id: "codebox_copy",
        label: "Copy CodeBox",
    },
    LayoutNode::Action {
        id: "codebox_copy_content",
        label: "Copy CodeBox Content",
    },
    LayoutNode::Action {
        id: "codebox_delete",
        label: "Delete CodeBox",
    },
    LayoutNode::Action {
        id: "codebox_delete_keeping_text",
        label: "Delete CodeBox Keep Content",
    },
    LayoutNode::Action {
        id: "codebox_increase_width",
        label: "Increase CodeBox Width",
    },
    LayoutNode::Action {
        id: "codebox_decrease_width",
        label: "Decrease CodeBox Width",
    },
    LayoutNode::Action {
        id: "codebox_increase_height",
        label: "Increase CodeBox Height",
    },
    LayoutNode::Action {
        id: "codebox_decrease_height",
        label: "Decrease CodeBox Height",
    },
    LayoutNode::Action {
        id: "codebox_load_from_file",
        label: "CodeBox Load From Text File...",
    },
    LayoutNode::Action {
        id: "codebox_save_to_file",
        label: "CodeBox Save To Text File...",
    },
    LayoutNode::Action {
        id: "codebox_change_properties",
        label: "Change CodeBox Properties...",
    },
];

const EDIT_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "act_undo",
        label: "Undo",
    },
    LayoutNode::Action {
        id: "act_redo",
        label: "Redo",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "cut_plain",
        label: "Cut as Plain Text",
    },
    LayoutNode::Action {
        id: "copy_plain",
        label: "Copy as Plain Text",
    },
    LayoutNode::Action {
        id: "paste_plain",
        label: "Paste as Plain Text",
    },
    LayoutNode::Separator,
    LayoutNode::Submenu {
        id: "RowSubMenu",
        label: "Ro_w",
        icon: "ct_edit",
        dynamic: false,
        children: EDIT_ROW_CHILDREN,
    },
    LayoutNode::Separator,
    LayoutNode::Submenu {
        id: "TableSubMenu",
        label: "_Table",
        icon: "ct_table_edit",
        dynamic: false,
        children: EDIT_TABLE_CHILDREN,
    },
    LayoutNode::Submenu {
        id: "CodeBoxSubMenu",
        label: "_CodeBox",
        icon: "ct_codebox_edit",
        dynamic: false,
        children: EDIT_CODEBOX_CHILDREN,
    },
];

// --- Insert -----------------------------------------------------------------

const INSERT_LIST_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "handle_bull_list",
        label: "Set/Unset Bulleted List",
    },
    LayoutNode::Action {
        id: "handle_num_list",
        label: "Set/Unset Numbered List",
    },
    LayoutNode::Action {
        id: "handle_todo_list",
        label: "Set/Unset To-Do List",
    },
];

const INSERT_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "handle_image",
        label: "Insert Image...",
    },
    LayoutNode::Action {
        id: "handle_table",
        label: "Insert Table...",
    },
    LayoutNode::Action {
        id: "handle_codebox",
        label: "Insert CodeBox...",
    },
    LayoutNode::Action {
        id: "handle_latex",
        label: "Insert Latex...",
    },
    LayoutNode::Action {
        id: "handle_embfile",
        label: "Insert File...",
    },
    LayoutNode::Action {
        id: "handle_link",
        label: "Insert/Edit Link...",
    },
    LayoutNode::Action {
        id: "handle_anchor",
        label: "Insert Anchor...",
    },
    LayoutNode::Action {
        id: "insert_toc",
        label: "Insert TOC and Headers Collapsors...",
    },
    LayoutNode::Action {
        id: "insert_timestamp",
        label: "Insert Timestamp",
    },
    LayoutNode::Action {
        id: "insert_special_char",
        label: "Insert Special Character...",
    },
    LayoutNode::Action {
        id: "insert_horiz_rule",
        label: "Insert Horizontal Rule",
    },
    LayoutNode::Submenu {
        id: "ListSubMenu",
        label: "L_ist",
        icon: "ct_list_bulleted",
        dynamic: false,
        children: INSERT_LIST_CHILDREN,
    },
];

// --- Format -----------------------------------------------------------------

const FORMAT_FONT_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "fmt_bold",
        label: "Toggle Bold Property",
    },
    LayoutNode::Action {
        id: "fmt_italic",
        label: "Toggle Italic Property",
    },
    LayoutNode::Action {
        id: "fmt_underline",
        label: "Toggle Underline Property",
    },
    LayoutNode::Action {
        id: "fmt_strikethrough",
        label: "Toggle Strikethrough Property",
    },
    LayoutNode::Action {
        id: "fmt_monospace",
        label: "Toggle Monospace Property",
    },
    LayoutNode::Action {
        id: "fmt_small",
        label: "Toggle Small Property",
    },
    LayoutNode::Action {
        id: "fmt_subscript",
        label: "Toggle Subscript Property",
    },
    LayoutNode::Action {
        id: "fmt_superscript",
        label: "Toggle Superscript Property",
    },
];

const FORMAT_CASE_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "case_down",
        label: "Lower Case of Selection/Word",
    },
    LayoutNode::Action {
        id: "case_up",
        label: "Upper Case of Selection/Word",
    },
    LayoutNode::Action {
        id: "case_tggl",
        label: "Toggle Case of Selection/Word",
    },
];

const FORMAT_HEADING_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "fmt_h1",
        label: "Toggle h1 Property",
    },
    LayoutNode::Action {
        id: "fmt_h2",
        label: "Toggle h2 Property",
    },
    LayoutNode::Action {
        id: "fmt_h3",
        label: "Toggle h3 Property",
    },
    LayoutNode::Action {
        id: "fmt_h4",
        label: "Toggle h4 Property",
    },
    LayoutNode::Action {
        id: "fmt_h5",
        label: "Toggle h5 Property",
    },
    LayoutNode::Action {
        id: "fmt_h6",
        label: "Toggle h6 Property",
    },
];

const FORMAT_JUSTIFY_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "fmt_justify_left",
        label: "Justify Left",
    },
    LayoutNode::Action {
        id: "fmt_justify_center",
        label: "Justify Center",
    },
    LayoutNode::Action {
        id: "fmt_justify_right",
        label: "Justify Right",
    },
    LayoutNode::Action {
        id: "fmt_justify_fill",
        label: "Justify Fill",
    },
];

const FORMAT_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "fmt_clone",
        label: "Format Clone",
    },
    LayoutNode::Action {
        id: "fmt_latest",
        label: "Repeat Last Format",
    },
    LayoutNode::Action {
        id: "fmt_rm",
        label: "Remove Formatting",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "fmt_color_fg",
        label: "Text Color Foreground",
    },
    LayoutNode::Action {
        id: "fmt_color_bg",
        label: "Text Color Background",
    },
    LayoutNode::Separator,
    LayoutNode::Submenu {
        id: "FontSubMenu",
        label: "Toggle _Font Property",
        icon: "ct_fonts",
        dynamic: false,
        children: FORMAT_FONT_CHILDREN,
    },
    LayoutNode::Submenu {
        id: "ChangeCaseSubMenu",
        label: "C_hange Case",
        icon: "ct_case_toggle",
        dynamic: false,
        children: FORMAT_CASE_CHILDREN,
    },
    LayoutNode::Submenu {
        id: "HeadingSubMenu",
        label: "_Toggle Heading Property",
        icon: "ct_fmt-txt-h1",
        dynamic: false,
        children: FORMAT_HEADING_CHILDREN,
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "fmt_indent",
        label: "Indent Paragraph",
    },
    LayoutNode::Action {
        id: "fmt_unindent",
        label: "Unindent Paragraph",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "head_expand",
        label: "Expand TOC Headers",
    },
    LayoutNode::Action {
        id: "head_collapse",
        label: "Collapse TOC Headers",
    },
    LayoutNode::Separator,
    LayoutNode::Submenu {
        id: "JustifySubMenu",
        label: "_Justify",
        icon: "ct_justify-center",
        dynamic: false,
        children: FORMAT_JUSTIFY_CHILDREN,
    },
];

// --- Tools ------------------------------------------------------------------

const TOOLS_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "spellcheck_toggle",
        label: "Enable/Disable Spell Check",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "exec_code_los",
        label: "Execute Code Line or Selection",
    },
    LayoutNode::Action {
        id: "exec_code_all",
        label: "Execute Code All",
    },
    LayoutNode::Action {
        id: "strip_trail_spaces",
        label: "Strip Trailing Spaces",
    },
    LayoutNode::Action {
        id: "repl_tabs_spaces",
        label: "Replace Tabs with Spaces",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "command_palette",
        label: "Command Palette...",
    },
];

// --- Tree -------------------------------------------------------------------

const TREE_DATE_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "tree_node_date_root",
        label: "Insert Today's Node Under Tree Root",
    },
    LayoutNode::Action {
        id: "tree_node_date_sel",
        label: "Insert Today's Node Under Selected Node",
    },
    LayoutNode::Action {
        id: "tree_node_date_tomorrow_root",
        label: "Insert Tomorrow's Node Under Tree Root",
    },
    LayoutNode::Action {
        id: "tree_node_date_tomorrow_sel",
        label: "Insert Tomorrow's Node Under Selected Node",
    },
];

const TREE_MOVE_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "tree_node_up",
        label: "Node Up",
    },
    LayoutNode::Action {
        id: "tree_node_down",
        label: "Node Down",
    },
    LayoutNode::Action {
        id: "tree_node_left",
        label: "Node Left",
    },
    LayoutNode::Action {
        id: "tree_node_right",
        label: "Node Right",
    },
    LayoutNode::Action {
        id: "tree_node_new_father",
        label: "Node Change Parent...",
    },
];

const TREE_SORT_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "tree_sibl_sort_asc",
        label: "Sort Siblings Ascending",
    },
    LayoutNode::Action {
        id: "tree_sibl_sort_desc",
        label: "Sort Siblings Descending",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "tree_all_sort_asc",
        label: "Sort Tree Ascending",
    },
    LayoutNode::Action {
        id: "tree_all_sort_desc",
        label: "Sort Tree Descending",
    },
];

const TREE_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "go_node_next",
        label: "Go Forward",
    },
    LayoutNode::Action {
        id: "go_node_prev",
        label: "Go Back",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "tree_add_node",
        label: "Add Node...",
    },
    LayoutNode::Action {
        id: "tree_add_subnode",
        label: "Add Subnode...",
    },
    LayoutNode::Action {
        id: "tree_dup_node",
        label: "Duplicate Node",
    },
    LayoutNode::Action {
        id: "tree_dup_node_subnodes",
        label: "Duplicate Node and Subnodes",
    },
    LayoutNode::Action {
        id: "tree_shared_node",
        label: "Create Shared Node",
    },
    LayoutNode::Action {
        id: "tree_copy_node_subnodes",
        label: "Copy Node and Subnodes",
    },
    LayoutNode::Action {
        id: "tree_paste_node_subnodes",
        label: "Paste Node and Subnodes",
    },
    LayoutNode::Submenu {
        id: "TreeDateSubMenu",
        label: "Insert _Date Node",
        icon: "ct_calendar",
        dynamic: false,
        children: TREE_DATE_CHILDREN,
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "tree_node_prop",
        label: "Change Node Properties...",
    },
    LayoutNode::Action {
        id: "tree_node_toggle_ro",
        label: "Toggle Read Only",
    },
    LayoutNode::Action {
        id: "tree_node_link",
        label: "Copy Link to Node",
    },
    LayoutNode::Action {
        id: "child_nodes_inherit_syntax",
        label: "Children Inherit Syntax",
    },
    LayoutNode::Separator,
    LayoutNode::Submenu {
        id: "BookmarksSubMenu",
        label: "B_ookmarks",
        icon: "ct_pin",
        dynamic: true,
        children: &[],
    },
    LayoutNode::Action {
        id: "node_bookmark",
        label: "Add to Bookmarks",
    },
    LayoutNode::Action {
        id: "node_unbookmark",
        label: "Remove from Bookmarks",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "nodes_all_expand",
        label: "Expand All Nodes",
    },
    LayoutNode::Action {
        id: "nodes_all_collapse",
        label: "Collapse All Nodes",
    },
    LayoutNode::Separator,
    LayoutNode::Submenu {
        id: "TreeMoveSubMenu",
        label: "Node _Move",
        icon: "ct_go-jump",
        dynamic: false,
        children: TREE_MOVE_CHILDREN,
    },
    LayoutNode::Submenu {
        id: "TreeSortSubMenu",
        label: "Nod_es Sort",
        icon: "ct_sort-asc",
        dynamic: false,
        children: TREE_SORT_CHILDREN,
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "tree_node_del",
        label: "Delete Node",
    },
];

// --- Search ------------------------------------------------------------------

const SEARCH_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "select_node",
        label: "Quick Node Selection...",
    },
    LayoutNode::Action {
        id: "find_in_node_names",
        label: "Find in Nodes Names and Tags...",
    },
    LayoutNode::Action {
        id: "find_in_node",
        label: "Find in Node Content...",
    },
    LayoutNode::Action {
        id: "find_in_allnodes",
        label: "Find in Multiple Nodes...",
    },
    LayoutNode::Action {
        id: "find_iter_fw",
        label: "Find Again",
    },
    LayoutNode::Action {
        id: "find_iter_bw",
        label: "Find Back",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "replace_in_node",
        label: "Replace in Node Content...",
    },
    LayoutNode::Action {
        id: "replace_in_allnodes",
        label: "Replace in Multiple Nodes...",
    },
    LayoutNode::Action {
        id: "replace_iter_fw",
        label: "Replace Again",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "tree_clear_exclude_from_search",
        label: "Clear All Exclusions From Search",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "toggle_show_allmatches_dlg",
        label: "Show All Matches Dialog...",
    },
];

// --- View --------------------------------------------------------------------

const VIEW_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "toggle_show_tree",
        label: "Show/Hide Tree Explorer",
    },
    LayoutNode::Action {
        id: "toggle_show_treelines",
        label: "Show/Hide Lines Node Parent to Children",
    },
    LayoutNode::Action {
        id: "toggle_show_menubar",
        label: "Show/Hide Menubar",
    },
    LayoutNode::Action {
        id: "toggle_show_toolbar",
        label: "Show/Hide Toolbar",
    },
    LayoutNode::Action {
        id: "toggle_show_statusbar",
        label: "Show/Hide Statusbar",
    },
    LayoutNode::Action {
        id: "toggle_show_node_name_head",
        label: "Show/Hide Node Name Header",
    },
    LayoutNode::Action {
        id: "toggle_show_vte",
        label: "Show/Hide Terminal",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "menubar_in_titlebar",
        label: "Enable Menubar in Titlebar",
    },
    LayoutNode::Action {
        id: "toggle_fullscreen",
        label: "Full Screen On/Off",
    },
    LayoutNode::Action {
        id: "toggle_always_on_top",
        label: "Always On Top On/Off",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "toggle_focus_tree_text",
        label: "Toggle Focus Tree/Text",
    },
    LayoutNode::Action {
        id: "toggle_focus_vte_text",
        label: "Toggle Focus Terminal/Text",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "toolbar_icons_size_p",
        label: "Increase Toolbar Icons Size",
    },
    LayoutNode::Action {
        id: "toolbar_icons_size_m",
        label: "Decrease Toolbar Icons Size",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "more_visit_nnh",
        label: "More Last Visited Nodes on Node Name Header",
    },
    LayoutNode::Action {
        id: "less_visit_nnh",
        label: "Less Last Visited Nodes on Node Name Header",
    },
];

// --- Help --------------------------------------------------------------------

const HELP_CHILDREN: &[LayoutNode] = &[
    LayoutNode::Action {
        id: "ct_check_newer",
        label: "Check Newer Version",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "ct_homepage",
        label: "Website",
    },
    LayoutNode::Action {
        id: "ct_github",
        label: "Source Code",
    },
    LayoutNode::Action {
        id: "ct_issues",
        label: "Report a Bug",
    },
    LayoutNode::Action {
        id: "ct_donate",
        label: "Donate",
    },
    LayoutNode::Action {
        id: "ct_help",
        label: "Online Manual",
    },
    LayoutNode::Separator,
    LayoutNode::Action {
        id: "ct_about",
        label: "About",
    },
];

/// Frozen menubar layout in upstream XML order.
fn layout() -> &'static [LayoutTop] {
    &[
        LayoutTop {
            id: "FileMenu",
            label: "_File",
            dynamic: false,
            children: FILE_CHILDREN,
        },
        LayoutTop {
            id: "EditMenu",
            label: "_Edit",
            dynamic: false,
            children: EDIT_CHILDREN,
        },
        LayoutTop {
            id: "InsertMenu",
            label: "_Insert",
            dynamic: false,
            children: INSERT_CHILDREN,
        },
        LayoutTop {
            id: "FormatMenu",
            label: "F_ormat",
            dynamic: false,
            children: FORMAT_CHILDREN,
        },
        LayoutTop {
            id: "ToolsMenu",
            label: "Too_ls",
            dynamic: false,
            children: TOOLS_CHILDREN,
        },
        LayoutTop {
            id: "TreeMenu",
            label: "_Tree",
            dynamic: false,
            children: TREE_CHILDREN,
        },
        LayoutTop {
            id: "SearchMenu",
            label: "_Search",
            dynamic: false,
            children: SEARCH_CHILDREN,
        },
        LayoutTop {
            id: "ViewMenu",
            label: "_View",
            dynamic: false,
            children: VIEW_CHILDREN,
        },
        LayoutTop {
            id: "BookmarksMenu",
            label: "_Bookmarks",
            dynamic: true,
            children: &[],
        },
        LayoutTop {
            id: "HelpMenu",
            label: "_Help",
            dynamic: false,
            children: HELP_CHILDREN,
        },
    ]
}

// ---------------------------------------------------------------------------
// Resolved model
// ---------------------------------------------------------------------------

/// Sensitivity / wiring state of a resolved menu entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemState {
    /// Action exists in the registry. Runtime sensitivity (read-only gate,
    /// active context) and checked-state evaluation are attached by T8.6.
    Available,
    /// Action id is not present in the registry: rendered disabled and no
    /// activation handler is attached.
    Missing,
}

/// Runtime availability predicate injected by the shell (T8.6).
///
/// Returns `true` when the action is dispatchable in the current shell state.
/// The menu bar never evaluates router readiness itself; it only forwards the
/// id through the [`MenuSink`] after rendering.
pub type AvailabilityCheck = Arc<dyn Fn(&str) -> bool + Send + Sync + 'static>;

/// A resolved leaf action ready for rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAction {
    /// Stable upstream action id.
    pub id: &'static str,
    /// i18n-resolved, mnemonic-stripped label.
    pub label: String,
    /// Portable shortcut display label (e.g. `Ctrl+S`), if bound.
    pub shortcut: Option<String>,
    /// Upstream stock icon name (icon asset mapping lands with T8.5/T8.3).
    pub icon: &'static str,
    /// Tooltip / description, i18n-resolved.
    pub description: String,
    /// Registry resolution state.
    pub state: ItemState,
    /// Whether the action mutates the document/tree (read-only gate, T8.6).
    pub editable: bool,
    /// Checked state; `None` until T8.6 evaluates the runtime toggle state.
    pub checked: Option<bool>,
}

impl ResolvedAction {
    /// Whether this action is disabled in the current menu state.
    ///
    /// A [`ItemState::Missing`] action is always disabled. When an availability
    /// predicate is injected, an `Available` action is also disabled when the
    /// predicate returns `false` for its id. Without a predicate, every
    /// registry-hit action stays enabled (backward-compatible default).
    pub fn is_disabled(&self, availability: Option<&AvailabilityCheck>) -> bool {
        self.state == ItemState::Missing || availability.is_some_and(|check| !check(self.id))
    }
}

/// A resolved nested submenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSubmenu {
    /// Upstream submenu id (e.g. `ImportSubMenu`).
    pub id: &'static str,
    /// i18n-resolved, mnemonic-stripped label.
    pub label: String,
    /// Upstream stock icon name.
    pub icon: &'static str,
    /// Filled at runtime from the recent-documents / bookmarks lists.
    pub dynamic: bool,
    pub children: Vec<ResolvedNode>,
}

/// A resolved menu node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedNode {
    Action(ResolvedAction),
    Submenu(ResolvedSubmenu),
    Separator,
}

/// A resolved top-level menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTop {
    /// Upstream menu id (e.g. `FileMenu`).
    pub id: &'static str,
    /// i18n-resolved, mnemonic-stripped label.
    pub label: String,
    pub children: Vec<ResolvedNode>,
}

/// Display-free menu model resolved from the registry and i18n catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuModel {
    pub top: Vec<ResolvedTop>,
}

impl MenuModel {
    /// Build the menubar model from the built-in registry and an i18n context.
    pub fn build(registry: &CommandRegistry, i18n: &I18n) -> Self {
        let top = layout()
            .iter()
            .map(|top| ResolvedTop {
                id: top.id,
                label: strip_mnemonic(&i18n.tr(top.label)),
                children: resolve_nodes(top.children, registry, i18n),
            })
            .collect();
        Self { top }
    }

    /// Resolve a leaf action by id, walking the whole menu tree.
    pub fn action(&self, id: &str) -> Option<&ResolvedAction> {
        self.top
            .iter()
            .find_map(|top| find_action(&top.children, id))
    }

    /// All leaf action ids in menubar order (flattened across submenus).
    pub fn action_ids(&self) -> Vec<&'static str> {
        let mut ids = Vec::new();
        for top in &self.top {
            collect_action_ids(&top.children, &mut ids);
        }
        ids
    }

    /// Whether the top-level menu with the given id is runtime-filled
    /// (recent documents / bookmarks lists, menus.md §3).
    pub fn is_dynamic_top(&self, id: &str) -> bool {
        layout()
            .iter()
            .find(|top| top.id == id)
            .map(|top| top.dynamic)
            .unwrap_or(false)
    }
}

fn resolve_nodes(
    nodes: &[LayoutNode],
    registry: &CommandRegistry,
    i18n: &I18n,
) -> Vec<ResolvedNode> {
    nodes
        .iter()
        .map(|node| match *node {
            LayoutNode::Separator => ResolvedNode::Separator,
            LayoutNode::Action { id, label } => {
                ResolvedNode::Action(resolve_action(id, label, registry, i18n))
            }
            LayoutNode::Submenu {
                id,
                label,
                icon,
                dynamic,
                children,
            } => {
                let resolved_children = resolve_nodes(children, registry, i18n);
                ResolvedNode::Submenu(ResolvedSubmenu {
                    id,
                    label: strip_mnemonic(&i18n.tr(label)),
                    icon,
                    dynamic,
                    children: resolved_children,
                })
            }
        })
        .collect()
}

fn resolve_action(
    id: &'static str,
    fallback_label: &'static str,
    registry: &CommandRegistry,
    i18n: &I18n,
) -> ResolvedAction {
    match registry.by_id(id) {
        Some(def) => ResolvedAction {
            id,
            label: strip_mnemonic(&i18n.tr(def.label)),
            shortcut: def.binding.as_ref().map(|binding| binding.display()),
            icon: def.icon,
            description: i18n.tr(def.description),
            state: ItemState::Available,
            editable: def.editable,
            checked: None,
        },
        None => ResolvedAction {
            id,
            label: strip_mnemonic(&i18n.tr(fallback_label)),
            shortcut: None,
            icon: "",
            description: String::new(),
            state: ItemState::Missing,
            editable: false,
            checked: None,
        },
    }
}

fn find_action<'a>(nodes: &'a [ResolvedNode], id: &str) -> Option<&'a ResolvedAction> {
    nodes.iter().find_map(|node| match node {
        ResolvedNode::Action(action) => (action.id == id).then_some(action),
        ResolvedNode::Submenu(submenu) => find_action(&submenu.children, id),
        ResolvedNode::Separator => None,
    })
}

fn collect_action_ids(nodes: &[ResolvedNode], out: &mut Vec<&'static str>) {
    for node in nodes {
        match node {
            ResolvedNode::Action(action) => out.push(action.id),
            ResolvedNode::Submenu(submenu) => collect_action_ids(&submenu.children, out),
            ResolvedNode::Separator => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Activation adapter
// ---------------------------------------------------------------------------

/// Sink implemented by the shell (T8.6) to receive menu activation requests.
///
/// The menu bar never executes an action itself; it forwards the action id.
/// Missing actions are disabled before reaching this sink.
pub trait MenuSink: Send + Sync + 'static {
    /// Dispatch an activation request for the given action id.
    fn dispatch(&self, action_id: &str);
}

// ---------------------------------------------------------------------------
// GPUI view assembly
// ---------------------------------------------------------------------------

const TOP_PADDING_X: f32 = 8.0;
const TOP_PADDING_Y: f32 = 5.0;
const ITEM_PADDING_X: f32 = 10.0;
const ITEM_PADDING_Y: f32 = 4.0;
const DISABLED_ALPHA: f32 = 0.45;
/// Dropdown panel width; upstream GTK menus land in the 280–320 px range.
const PANEL_WIDTH: f32 = 300.0;
/// Approximate top button height (vertical padding plus one text line); also
/// the panel's top offset under its owning button.
const TOP_BUTTON_HEIGHT: f32 = 26.0;

/// GPUI menu bar view: top-level row plus an absolutely positioned dropdown
/// panel for the open menu.
///
/// The panel floats above the toolbar/body region and does not push the
/// surrounding layout down. It is wrapped in a deferred draw so it paints
/// after ordinary content (priority 1); its hitbox still registers in the
/// dispatch tree, so panel rows remain clickable. Opening a menu toggles the
/// panel; activating an available action forwards its id to the sink and
/// closes the panel. Popup-window grab, hover-to-open nested submenus and
/// runtime checked state are refined during T8.6 shell integration.
pub struct MenuBarView {
    model: MenuModel,
    sink: Option<Arc<dyn MenuSink>>,
    availability: Option<AvailabilityCheck>,
    colors: ShellColors,
    open: Option<usize>,
}

impl MenuBarView {
    /// Construct the view without an availability predicate. Registry-hit
    /// actions stay enabled; the shell supplies the resolved model, shell
    /// colors and the activation sink (T8.6). A `None` sink renders the menu
    /// without dispatching anything.
    pub fn new(model: MenuModel, colors: ShellColors, sink: Option<Arc<dyn MenuSink>>) -> Self {
        Self {
            model,
            sink,
            availability: None,
            colors,
            open: None,
        }
    }

    /// Construct the view with a runtime availability predicate.
    ///
    /// T8.6 injects the router readiness check (`router.is_ready`); `Available`
    /// actions for which the predicate returns `false` render disabled with no
    /// click handler, shortcut labels dimmed alongside the row.
    pub fn new_with_availability(
        model: MenuModel,
        colors: ShellColors,
        sink: Option<Arc<dyn MenuSink>>,
        availability: AvailabilityCheck,
    ) -> Self {
        Self {
            model,
            sink,
            availability: Some(availability),
            colors,
            open: None,
        }
    }

    /// Replace the runtime availability predicate after construction.
    pub fn set_availability(&mut self, check: AvailabilityCheck) {
        self.availability = Some(check);
    }

    /// Read-only access to the resolved model (tests / T8.6 integration).
    pub fn model(&self) -> &MenuModel {
        &self.model
    }

    fn toggle_top(&mut self, index: usize, cx: &mut Context<Self>) {
        self.open = match self.open {
            Some(current) if current == index => None,
            _ => Some(index),
        };
        cx.notify();
    }

    fn dispatch(&mut self, action_id: &str, cx: &mut Context<Self>) {
        if let Some(sink) = &self.sink {
            sink.dispatch(action_id);
        }
        self.open = None;
        cx.notify();
    }

    fn rgba(color: Color, alpha: f32) -> Rgba {
        Rgba {
            r: color.r as f32 / 255.0,
            g: color.g as f32 / 255.0,
            b: color.b as f32 / 255.0,
            a: alpha,
        }
    }

    fn panel_shadow(&self) -> Vec<BoxShadow> {
        let shadow_color = Self::rgba(self.colors.foreground, 0.18).into();
        vec![BoxShadow {
            color: shadow_color,
            offset: point(px(0.0), px(2.0)),
            blur_radius: px(6.0),
            spread_radius: px(0.0),
            inset: false,
        }]
    }

    fn render_top(&self, index: usize, top: &ResolvedTop, entity: &Entity<Self>) -> Div {
        let button = self.render_top_button(index, top, entity);
        // The panel is a deferred draw: it prepaints and registers its hitbox
        // in the dispatch tree alongside normal elements, but paints after all
        // ordinary content, so it floats above the toolbar/body instead of
        // being covered by a later sibling region. Priority 1 keeps it above
        // any other deferred content.
        let panel = self
            .open
            .filter(|open| *open == index)
            .and_then(|_| self.model.top.get(index))
            .map(|top| deferred(self.render_panel(&top.children, entity)).with_priority(1));
        div().relative().child(button).children(panel)
    }

    fn render_top_button(&self, index: usize, top: &ResolvedTop, entity: &Entity<Self>) -> Div {
        let fg = Self::rgba(self.colors.foreground, 1.0);
        let active = self.open == Some(index);
        let mut button = div()
            .flex()
            .items_center()
            .px(px(TOP_PADDING_X))
            .py(px(TOP_PADDING_Y))
            .text_color(fg);
        if active {
            button = button.bg(Self::rgba(self.colors.background, 1.0));
        }
        let entity = entity.clone();
        let mut button = clickable(button, ("menu-top", index));
        button
            .interactivity()
            .on_click(move |_event, _window, app_cx| {
                entity.update(app_cx, |view, cx| view.toggle_top(index, cx));
            });
        button.child(top.label.clone())
    }

    fn render_panel(&self, children: &[ResolvedNode], entity: &Entity<Self>) -> Div {
        let bg = Self::rgba(self.colors.background, 1.0);
        let border = Self::rgba(self.colors.foreground, 0.25);
        let mut next_id = 0usize;
        let rows = self.render_nodes(children, 0, entity, &mut next_id);
        div()
            .absolute()
            .top(px(TOP_BUTTON_HEIGHT))
            .left(px(0.0))
            .w(px(PANEL_WIDTH))
            .bg(bg)
            .border_1()
            .border_color(border)
            .shadow(self.panel_shadow())
            .occlude()
            .flex()
            .flex_col()
            .children(rows)
    }

    fn render_nodes(
        &self,
        nodes: &[ResolvedNode],
        depth: usize,
        entity: &Entity<Self>,
        next_id: &mut usize,
    ) -> Vec<Div> {
        nodes
            .iter()
            .flat_map(|node| match node {
                ResolvedNode::Separator => {
                    let rule = div()
                        .flex()
                        .w_full()
                        .px(px(ITEM_PADDING_X))
                        .py(px(2.0))
                        .child(div().flex().w_full().h(px(1.0)));
                    vec![rule]
                }
                ResolvedNode::Action(action) => {
                    let index = *next_id;
                    *next_id += 1;
                    self.render_action_row(action, depth, entity, index)
                }
                ResolvedNode::Submenu(submenu) => {
                    let mut row = div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(ITEM_PADDING_X + depth as f32 * 12.0))
                        .py(px(ITEM_PADDING_Y));
                    let fg = Self::rgba(self.colors.foreground, 1.0);
                    row = row.text_color(fg).child(submenu.label.clone());
                    let mut children = vec![row];
                    children.extend(self.render_nodes(
                        &submenu.children,
                        depth + 1,
                        entity,
                        next_id,
                    ));
                    children
                }
            })
            .collect()
    }

    fn render_action_row(
        &self,
        action: &ResolvedAction,
        depth: usize,
        entity: &Entity<Self>,
        index: usize,
    ) -> Vec<Div> {
        let disabled = action.is_disabled(self.availability.as_ref());
        let alpha = if disabled { DISABLED_ALPHA } else { 1.0 };
        let fg = Self::rgba(self.colors.foreground, alpha);
        let action_id = action.id;

        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(px(ITEM_PADDING_X + depth as f32 * 12.0))
            .py(px(ITEM_PADDING_Y))
            .text_color(fg);
        if !disabled {
            let entity = entity.clone();
            row = clickable(row, ("menu-action", index));
            row.interactivity()
                .on_click(move |_event, _window, app_cx| {
                    entity.update(app_cx, |view, cx| view.dispatch(action_id, cx));
                });
        }
        let label = action.label.clone();
        let shortcut = action.shortcut.clone().unwrap_or_default();
        vec![row.child(div().child(label)).child(div().child(shortcut))]
    }
}

impl Render for MenuBarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fg = Self::rgba(self.colors.foreground, 1.0);
        let bg = Self::rgba(self.colors.background, 1.0);

        let entity = cx.entity().clone();
        let mut top_row = div().flex().flex_row().items_center().text_color(fg);
        for (index, top) in self.model.top.iter().enumerate() {
            top_row = top_row.child(self.render_top(index, top, &entity));
        }

        div().flex().flex_row().w_full().bg(bg).child(top_row)
    }
}
