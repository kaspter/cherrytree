# 菜单树与动作清单（上游 CherryTree 1.7.4 冻结）

> 任务 P0.2；基线 `out/oracle-src`（master @ `1d4923ea0997987979b201077e1e514940441ac6`，版本 1.7.4，见 `docs/rust/oracle.md`）。证据等级：[S] 上游源码/资源。本目录只入库文本/索引，不复制二进制资产。

## 0. 口径

- 菜单项标签为上游 `_("...")` msgid；串内前导 `_` 是 GTK 助记符标记（`use_underline`），不是可见文本。
- 快捷键为内置默认值（`CtMenuAction.built_in_shortcut`）；用户自定义覆盖见 `shortcuts.md`。
- 动作 id 与注册表一一对应；`image` 为图标名（见 `icons.md`）。
- 来源：
  - 主菜单栏 / 弹出菜单 XML：`src/ct/ct_menu_ui.cc:113-407`（menubar）、`:412-627`（popup blocks）
  - 动作注册表：`src/ct/ct_menu_actions.cc:38-618`
  - 弹出菜单装配（Link / Codebox / TableCell / Node）：`src/ct/ct_menu.cc:801-888`

## 1. 主菜单栏（Menubar）

- **_File** (`FileMenu`)
  - `ct_new_inst` _New Instance... — Start a New Instance of CherryTree
  - `ct_open_folder` Open Fo_lder... `<control><shift>o` — Open a CherryTree Folder
  - `ct_open_file` _Open File... `<control>o` — Open a CherryTree File
  - **_Recent Documents** (`RecentDocsSubMenu`)
  - `—` (separator)
  - **_Import** (`ImportSubMenu`)
    - `import_ct_folder` From _CherryTree Folder — Add Nodes of a CherryTree Folder to the Current Tree
    - `import_ct_file` From _CherryTree File — Add Nodes of a CherryTree File to the Current Tree
    - `import_indented_list` From _Indented List File — Add Nodes from an Indented List File to the Current Tree
    - `import_txt_file` From _Plain Text File — Add Node from a Plain Text File to the Current Tree
    - `import_txt_folder` From _Folder of Plain Text Files — Add Nodes from a Folder of Plain Text Files to the Current Tree
    - `import_html_file` From _HTML File — Add Node from an HTML File to the Current Tree
    - `import_html_folder` From _Folder of HTML Files — Add Nodes from a Folder of HTML Files to the Current Tree
    - `import_md_file` From _Markdown File — Add a node from a Markdown File to the Current Tree
    - `import_md_folder` From _Folder of Markdown Files — Add Nodes from a Folder of Markdown Files to the Current Tree
    - `import_gnote` From _Gnote Folder — Add Nodes of a Gnote Folder to the Current Tree
    - `import_keepnote` From _KeepNote Folder — Add Nodes of a KeepNote Folder to the Current Tree
    - `import_leo` From _Leo File — Add Nodes of a Leo File to the Current Tree
    - `import_mempad` From _Mempad File — Add Nodes of a Mempad File to the Current Tree
    - `import_notecase` From _NoteCase HTML File — Add Nodes of a NoteCase HTML File to the Current Tree
    - `import_rednotebook` From _RedNotebook HTML File — Add Nodes of a RedNotebook HTML file to the Current Tree
    - `import_tomboy` From T_omboy Folder — Add Nodes of a Tomboy Folder to the Current Tree
    - `import_treepad` From T_reepad Lite File — Add Nodes of a Treepad Lite File to the Current Tree
    - `import_zim` From _Zim Folder — Add Nodes of a Zim Folder to the Current Tree
  - **_Export** (`ExportSubMenu`)
    - `export_pdf` Export To _PDF — Export To PDF
    - `export_html` Export To _HTML — Export To HTML
    - `export_txt` Export to Plain _Text — Export to Plain Text
    - `export_ct` _Export To CherryTree — Export To CherryTree File or Folder
  - `—` (separator)
  - `ct_vacuum` Save and _Vacuum — Save File and Vacuum
  - `ct_save` _Save `<control>s` — Save File
  - `ct_save_as` Save _As... `<control><shift>s` — Save File As
  - `—` (separator)
  - `print_page_setup` Pa_ge Setup... — Set up the Page for Printing
  - `do_print` P_rint... `<control>p` — Print
  - `—` (separator)
  - **_Preferences** (`PrefSubMenu`)
    - `preferences_dlg` _Preferences `<shift><alt>p` — Preferences
    - `pref_import` _Import Preferences... — Import Preferences
    - `pref_export` _Export Preferences... — Export Preferences
    - `open_cfg_folder` _Open Preferences Directory — Open the Directory with Preferences Files
  - `tree_parse_info` Tree In_fo — Tree Summary Information
  - `doc_path_clip` _Document Path to Clipboard — Copy Document Path to Clipboard
  - `—` (separator)
  - `quit_app` _Quit `<control>q` — Quit the Application
  - `exit_app` E_xit CherryTree `<control><shift>q` — Exit from CherryTree
- **_Edit** (`EditMenu`)
  - `act_undo` _Undo `<control>z` — Undo Last Operation
  - `act_redo` _Redo `<control>y` — Redo Previously Discarded Operation
  - `—` (separator)
  - `cut_plain` Cu_t as Plain Text `<control><shift>x` — Cut as Plain Text, Discard the Rich Text Formatting
  - `copy_plain` _Copy as Plain Text `<control><shift>c` — Copy as Plain Text, Discard the Rich Text Formatting
  - `paste_plain` _Paste as Plain Text `<control><shift>v` — Paste as Plain Text, Discard the Rich Text Formatting
  - `—` (separator)
  - **Ro_w** (`RowSubMenu`)
    - `cut_row` C_ut Row `<shift><alt>x` — Cut the Current Row/Selected Rows
    - `copy_row` C_opy Row `<shift><alt>c` — Copy the Current Row/Selected Rows
    - `dup_row` _Duplicate Row `<control>d` — Duplicate the Current Row/Selection
    - `mv_up_row` _Move Up Row `<alt>Up` — Move Up the Current Row/Selected Rows
    - `mv_down_row` Mo_ve Down Row `<alt>Down` — Move Down the Current Row/Selected Rows
    - `del_row` De_lete Row `<control>k` — Delete the Current Row/Selected Rows
  - `—` (separator)
  - **_Table** (`TableSubMenu`)
    - `table_cut` C_ut Table — Cut the Selected Table
    - `table_copy` _Copy Table — Copy the Selected Table
    - `table_delete` _Delete Table — Delete the Selected Table
    - `table_column_add` _Add Column — Add a Table Column
    - `table_column_cut` Cu_t Column — Cut a Table Column
    - `table_column_copy` _Copy Column — Copy a Table Column
    - `table_column_paste` _Paste Column — Paste a Table Column
    - `table_column_delete` De_lete Column — Delete the Selected Table Column
    - `table_column_left` Move Column _Left `<control><shift>b` — Move the Selected Column Left
    - `table_column_right` Move Column _Right `<control><shift>m` — Move the Selected Column Right
    - `table_column_increase_width` Increase Column Width `<alt>greater` — Increase the Width of the Column
    - `table_column_decrease_width` Decrease Column Width `<alt>less` — Decrease the Width of the Column
    - `table_row_add` _Add Row `<control>comma` — Add a Table Row
    - `table_row_cut` Cu_t Row — Cut a Table Row
    - `table_row_copy` _Copy Row — Copy a Table Row
    - `table_row_paste` _Paste Row — Paste a Table Row
    - `table_row_delete` De_lete Row `<shift><alt>q` — Delete the Selected Table Row
    - `table_row_up` Move Row _Up `<control><shift>j` — Move the Selected Row Up
    - `table_row_down` Move Row _Down `<control>j` — Move the Selected Row Down
    - `table_rows_sort_descending` Sort Rows De_scending — Sort all the Rows Descending
    - `table_rows_sort_ascending` Sort Rows As_cending — Sort all the Rows Ascending
    - `table_export` _Table Export... — Export Table as CSV File
    - `table_edit_properties` _Edit Table Properties... — Edit the Table Properties
  - **_CodeBox** (`CodeBoxSubMenu`)
    - `codebox_cut` C_ut CodeBox — Cut the Selected CodeBox
    - `codebox_copy` _Copy CodeBox — Copy the Selected CodeBox
    - `codebox_copy_content` _Copy CodeBox Content — Copy the Content of the Selected CodeBox
    - `codebox_delete` _Delete CodeBox — Delete the Selected CodeBox
    - `codebox_delete_keeping_text` Delete CodeBox _Keep Content — Delete the Selected CodeBox But Keep Its Content
    - `codebox_increase_width` Increase CodeBox Width `<alt>parenright` — Increase the Width of the CodeBox
    - `codebox_decrease_width` Decrease CodeBox Width `<alt>parenleft` — Decrease the Width of the CodeBox
    - `codebox_increase_height` Increase CodeBox Height `<control><shift>i` — Increase the Height of the CodeBox
    - `codebox_decrease_height` Decrease CodeBox Height `<control><shift>u` — Decrease the Height of the CodeBox
    - `codebox_load_from_file` CodeBox _Load From Text File... — Load the CodeBox Content From a Text File
    - `codebox_save_to_file` CodeBox _Save To Text File... — Save the CodeBox Content To a Text File
    - `codebox_change_properties` Change CodeBox _Properties... `<shift><alt>u` — Edit the Properties of the CodeBox
- **_Insert** (`InsertMenu`)
  - `handle_image` Insert I_mage... `<shift><alt>i` — Insert an Image
  - `handle_table` Insert _Table... `<shift><alt>h` — Insert a Table
  - `handle_codebox` Insert _CodeBox... `<shift><alt>d` — Insert a CodeBox
  - `handle_latex` Insert Late_x... `<shift><alt>g` — Insert LatexBox
  - `handle_embfile` Insert _File... `<shift><alt>e` — Insert File
  - `handle_link` Insert/Edit _Link... `<control>l` — Insert a Link/Edit the Underlying Link
  - `handle_anchor` Insert _Anchor... `<shift><alt>a` — Insert an Anchor
  - `insert_toc` Insert T_OC and Headers Collapsors... — Insert Table of Contents and Headers Collapsors/Expanders
  - `insert_timestamp` Insert Timestam_p `<shift><alt>m` — Insert Timestamp
  - `insert_special_char` Insert _Special Character... — Insert a Special Character
  - `insert_horiz_rule` Insert _Horizontal Rule `<control>r` — Insert Horizontal Rule
  - **L_ist** (`ListSubMenu`)
    - `handle_bull_list` Set/Unset _Bulleted List `<shift><alt>l` — Set/Unset the Current Paragraph/Selection as a Bulleted List
    - `handle_num_list` Set/Unset _Numbered List `<shift><alt>n` — Set/Unset the Current Paragraph/Selection as a Numbered List
    - `handle_todo_list` Set/Unset _To-Do List `<shift><alt>t` — Set/Unset the Current Paragraph/Selection as a To-Do List
- **F_ormat** (`FormatMenu`)
  - `fmt_clone` Format Clo_ne — Clone the Text Format Type at Cursor
  - `fmt_latest` Repeat _Last Format `F7` — Repeat Latest Text Format Type
  - `fmt_rm` _Remove Formatting `<control><shift>r` — Remove the Formatting from the Selected Text
  - `—` (separator)
  - `fmt_color_fg` Text _Color Foreground `<shift><alt>f` — Change the Color of the Selected Text Foreground
  - `fmt_color_bg` Text C_olor Background `<shift><alt>b` — Change the Color of the Selected Text Background
  - `—` (separator)
  - **Toggle _Font Property** (`FontSubMenu`)
    - `fmt_bold` Toggle _Bold Property `<control>b` — Toggle Bold Property of the Selected Text
    - `fmt_italic` Toggle _Italic Property `<control>i` — Toggle Italic Property of the Selected Text
    - `fmt_underline` Toggle _Underline Property `<control>u` — Toggle Underline Property of the Selected Text
    - `fmt_strikethrough` Toggle Stri_kethrough Property `<control>e` — Toggle Strikethrough Property of the Selected Text
    - `fmt_monospace` Toggle _Monospace Property `<control>m` — Toggle Monospace Property of the Selected Text
    - `fmt_small` Toggle _Small Property `<control>7` — Toggle Small Property of the Selected Text
    - `fmt_subscript` Toggle Su_bscript Property `<control>8` — Toggle Subscript Property of the Selected Text
    - `fmt_superscript` Toggle Su_perscript Property `<control>9` — Toggle Superscript Property of the Selected Text
  - **C_hange Case** (`ChangeCaseSubMenu`)
    - `case_down` _Lower Case of Selection/Word `<control>w` — Lower the Case of the Selection/the Underlying Word
    - `case_up` _Upper Case of Selection/Word `<control><shift>w` — Upper the Case of the Selection/the Underlying Word
    - `case_tggl` _Toggle Case of Selection/Word `<control>g` — Toggle the Case of the Selection/the Underlying Word
  - **_Toggle Heading Property** (`HeadingSubMenu`)
    - `fmt_h1` Toggle h_1 Property `<control>1` — Toggle h1 Property of the Selected Text
    - `fmt_h2` Toggle h_2 Property `<control>2` — Toggle h2 Property of the Selected Text
    - `fmt_h3` Toggle h_3 Property `<control>3` — Toggle h3 Property of the Selected Text
    - `fmt_h4` Toggle h_4 Property `<control>4` — Toggle h4 Property of the Selected Text
    - `fmt_h5` Toggle h_5 Property `<control>5` — Toggle h5 Property of the Selected Text
    - `fmt_h6` Toggle h_6 Property `<control>6` — Toggle h6 Property of the Selected Text
  - `—` (separator)
  - `fmt_indent` _Indent Paragraph `<control>greater` — Indent the Current Paragraph
  - `fmt_unindent` _Unindent Paragraph `<control>less` — Unindent the Current Paragraph
  - `—` (separator)
  - `head_expand` _Expand TOC Headers — Expand TOC Headers
  - `head_collapse` _Collapse TOC Headers — Collapse TOC Headers
  - `—` (separator)
  - **_Justify** (`JustifySubMenu`)
    - `fmt_justify_left` Justify _Left — Justify Left the Current Paragraph
    - `fmt_justify_center` Justify _Center — Justify Center the Current Paragraph
    - `fmt_justify_right` Justify _Right — Justify Right the Current Paragraph
    - `fmt_justify_fill` Justify _Fill — Justify Fill the Current Paragraph
- **Too_ls** (`ToolsMenu`)
  - `spellcheck_toggle` Enable/Disable _Spell Check `<shift><alt>s` — Toggle Enable/Disable Spell Check
  - `—` (separator)
  - `exec_code_los` E_xecute Code Line or Selection `<control>F5` — Execute Code from Current Line or Selected Text
  - `exec_code_all` _Execute Code All `F5` — Execute All Code in CodeBox or Node
  - `strip_trail_spaces` Stri_p Trailing Spaces — Strip Trailing Spaces
  - `repl_tabs_spaces` _Replace Tabs with Spaces — Replace Tabs with Spaces
  - `—` (separator)
  - `command_palette` _Command Palette... `<control><shift>p` — Command Palette
- **_Tree** (`TreeMenu`)
  - `go_node_next` Go _Forward `<alt>Right` — Go to the Next Visited Node
  - `go_node_prev` Go _Back `<alt>Left` — Go to the Previous Visited Node
  - `—` (separator)
  - `tree_add_node` Add _Node... `<control>n` — Add a Node having the same Parent of the Selected Node
  - `tree_add_subnode` Add _Subnode... `<control><shift>n` — Add a Child Node to the Selected Node
  - `tree_dup_node` _Duplicate Node `<control><shift>d` — Duplicate the Selected Node
  - `tree_dup_node_subnodes` Duplicate Node _and Subnodes — Duplicate the Selected Node and the Subnodes
  - `tree_shared_node` _Create Shared Node — Create a New Node Sharing the Same Data of the Selected Node
  - `tree_copy_node_subnodes` Copy Node and S_ubnodes — Copy the Selected Node and the Subnodes
  - `tree_paste_node_subnodes` _Paste Node and Subnodes — Paste the Copied Node and Subnodes
  - **Insert _Date Node** (`TreeDateSubMenu`)
    - `tree_node_date_root` Insert _Today's Node Under Tree Root `F8` — Insert a Node with Hierarchy Year/Month/Day for Today Under the Tree Root
    - `tree_node_date_sel` Insert Toda_y's Node Under Selected Node `<control>F8` — Insert a Node with Hierarchy Year/Month/Day for Today Under the Selected Node
    - `tree_node_date_tomorrow_root` Insert T_omorrow's Node Under Tree Root — Insert a Node with Hierarchy Year/Month/Day for Tomorrow Under the Tree Root
    - `tree_node_date_tomorrow_sel` Insert Tomorro_w's Node Under Selected Node — Insert a Node with Hierarchy Year/Month/Day for Tomorrow Under the Selected Node
  - `—` (separator)
  - `tree_node_prop` C_hange Node Properties... `F2` — Edit the Properties of the Selected Node
  - `tree_node_toggle_ro` Toggle _Read Only `<shift><alt>r` — Toggle the Read Only Property of the Selected Node
  - `tree_node_link` Cop_y Link to Node — Copy Link to the Selected Node to Clipboard
  - `child_nodes_inherit_syntax` Children _Inherit Syntax — Change the Selected Node's Children Syntax Highlighting to the Parent's Syntax Highlighting
  - `—` (separator)
  - **B_ookmarks** (`BookmarksSubMenu`)
  - `node_bookmark` Add to Boo_kmarks `<control><shift>k` — Add the Current Node to the Bookmarks List
  - `node_unbookmark` Remove from Boo_kmarks `<shift><alt>k` — Remove the Current Node from the Bookmarks List
  - `—` (separator)
  - `nodes_all_expand` E_xpand All Nodes `<control><shift>e` — Expand All the Tree Nodes
  - `nodes_all_collapse` _Collapse All Nodes `<control><shift>l` — Collapse All the Tree Nodes
  - `—` (separator)
  - **Node _Move** (`TreeMoveSubMenu`)
    - `tree_node_up` Node _Up `<shift><alt>Up` — Move the Selected Node Up
    - `tree_node_down` Node _Down `<shift><alt>Down` — Move the Selected Node Down
    - `tree_node_left` Node _Left `<shift><alt>Left` — Move the Selected Node Left
    - `tree_node_right` Node _Right `<shift><alt>Right` — Move the Selected Node Right
    - `tree_node_new_father` Node Change _Parent... `<shift><alt>j` — Change the Selected Node's Parent
  - **Nod_es Sort** (`TreeSortSubMenu`)
    - `tree_sibl_sort_asc` Sort Siblings A_scending — Sort all the Siblings of the Selected Node Ascending
    - `tree_sibl_sort_desc` Sort Siblings D_escending — Sort all the Siblings of the Selected Node Descending
    - `—` (separator)
    - `tree_all_sort_asc` Sort Tree _Ascending — Sort the Tree Ascending
    - `tree_all_sort_desc` Sort Tree _Descending — Sort the Tree Descending
  - `—` (separator)
  - `tree_node_del` De_lete Node — Delete the Selected Node
- **_Search** (`SearchMenu`)
  - `select_node` _Quick Node Selection... `<control><shift>g` — Quick Node Selection
  - `find_in_node_names` Find in _Nodes Names and Tags... `<control>t` — Find in Nodes Names and Tags
  - `find_in_node` _Find in Node Content... `<control>f` — Find into the Selected Node Content
  - `find_in_allnodes` Find _in Multiple Nodes... `<control><shift>f` — Find in Multiple Nodes
  - `find_iter_fw` Find _Again `F3` — Iterate the Last Find Operation
  - `find_iter_bw` Find _Back `F4` — Iterate the Last Find Operation in Opposite Direction
  - `—` (separator)
  - `replace_in_node` _Replace in Node Content... `<control>h` — Replace into the Selected Node Content
  - `replace_in_allnodes` Replace in _Multiple Nodes... `<control><shift>h` — Replace in Multiple Nodes
  - `replace_iter_fw` Replace A_gain `F6` — Iterate the Last Replace Operation
  - `—` (separator)
  - `tree_clear_exclude_from_search` _Clear All Exclusions From Search — Clear All Tree Nodes Properties of Exclusions From Search
  - `—` (separator)
  - `toggle_show_allmatches_dlg` Show All Matches _Dialog... `<control><shift>a` — Show Search All Matches Dialog
- **_View** (`ViewMenu`)
  - `toggle_show_tree` Show/Hide _Tree Explorer `F9` — Toggle Show/Hide Tree
  - `toggle_show_treelines` Show/Hide _Lines Node Parent to Children — Toggle Show/Hide Lines Between Node Parent and Children
  - `toggle_show_menubar` Show/Hide _Menubar `F12` — Toggle Show/Hide Menubar
  - `toggle_show_toolbar` Show/Hide Tool_bar — Toggle Show/Hide Toolbar
  - `toggle_show_statusbar` Show/Hide _Statusbar — Toggle Show/Hide Statusbar
  - `toggle_show_node_name_head` Show/Hide Node Name _Header — Toggle Show/Hide Node Name Header
  - `toggle_show_vte` Show/Hide Te_rminal `<control>F9` — Toggle Show/Hide Terminal
  - `—` (separator)
  - `menubar_in_titlebar` Enable Menubar i_n Titlebar — Place the Menubar in the Titlebar
  - `toggle_fullscreen` Full Screen _On/Off `F11` — Toggle Full Screen On/Off
  - `toggle_always_on_top` _Always On Top On/Off — Always On Top On/Off
  - `—` (separator)
  - `toggle_focus_tree_text` Toggle _Focus Tree/Text `<control>Tab` — Toggle Focus Between Tree and Text
  - `toggle_focus_vte_text` Toggle Focus Terminal/Te_xt `<control><shift>t` — Toggle Focus Between Terminal and Text
  - `—` (separator)
  - `toolbar_icons_size_p` _Increase Toolbar Icons Size — Increase the Size of the Toolbar Icons
  - `toolbar_icons_size_m` _Decrease Toolbar Icons Size — Decrease the Size of the Toolbar Icons
  - `—` (separator)
  - `more_visit_nnh` More Last _Visited Nodes on Node Name Header — Increase the Number of Last Visited Nodes on Node Name Header
  - `less_visit_nnh` L_ess Last Visited Nodes on Node Name Header — Decrease the Number of Last Visited Nodes on Node Name Header
- **_Bookmarks** (`BookmarksMenu`)
- **_Help** (`HelpMenu`)
  - `ct_check_newer` _Check Newer Version — Check for a Newer Version Available Online
  - `—` (separator)
  - `ct_homepage` _Website — Visit CherryTree's Website
  - `ct_github` _Source Code — Browse CherryTree's Source Code Online
  - `ct_issues` _Report a Bug — Report a Bug in CherryTree
  - `ct_donate` _Donate — Donate to Support CherryTree
  - `ct_help` Online _Manual `F1` — CherryTree's Online Manual
  - `—` (separator)
  - `ct_about` _About — About CherryTree

## 2. 右键弹出菜单

### 2.1 富文本（Text）

- `—` (separator)
- `cut_plain` Cu_t as Plain Text `<control><shift>x` — Cut as Plain Text, Discard the Rich Text Formatting
- `copy_plain` _Copy as Plain Text `<control><shift>c` — Copy as Plain Text, Discard the Rich Text Formatting
- `paste_plain` _Paste as Plain Text `<control><shift>v` — Paste as Plain Text, Discard the Rich Text Formatting
- `—` (separator)
- **Ro_w** (`RowSubMenu`)
  - `cut_row` C_ut Row `<shift><alt>x` — Cut the Current Row/Selected Rows
  - `copy_row` C_opy Row `<shift><alt>c` — Copy the Current Row/Selected Rows
  - `dup_row` _Duplicate Row `<control>d` — Duplicate the Current Row/Selection
  - `mv_up_row` _Move Up Row `<alt>Up` — Move Up the Current Row/Selected Rows
  - `mv_down_row` Mo_ve Down Row `<alt>Down` — Move Down the Current Row/Selected Rows
  - `del_row` De_lete Row `<control>k` — Delete the Current Row/Selected Rows
- **F_ormat** (`FormattingSubMenu`)
  - `fmt_clone` Format Clo_ne — Clone the Text Format Type at Cursor
  - `fmt_latest` Repeat _Last Format `F7` — Repeat Latest Text Format Type
  - `fmt_rm` _Remove Formatting `<control><shift>r` — Remove the Formatting from the Selected Text
  - `—` (separator)
  - `—` (separator)
  - `fmt_color_fg` Text _Color Foreground `<shift><alt>f` — Change the Color of the Selected Text Foreground
  - `fmt_color_bg` Text C_olor Background `<shift><alt>b` — Change the Color of the Selected Text Background
  - `—` (separator)
  - **Toggle _Font Property** (`FontSubMenu`)
    - `fmt_bold` Toggle _Bold Property `<control>b` — Toggle Bold Property of the Selected Text
    - `fmt_italic` Toggle _Italic Property `<control>i` — Toggle Italic Property of the Selected Text
    - `fmt_underline` Toggle _Underline Property `<control>u` — Toggle Underline Property of the Selected Text
    - `fmt_strikethrough` Toggle Stri_kethrough Property `<control>e` — Toggle Strikethrough Property of the Selected Text
    - `fmt_monospace` Toggle _Monospace Property `<control>m` — Toggle Monospace Property of the Selected Text
    - `fmt_small` Toggle _Small Property `<control>7` — Toggle Small Property of the Selected Text
    - `fmt_subscript` Toggle Su_bscript Property `<control>8` — Toggle Subscript Property of the Selected Text
    - `fmt_superscript` Toggle Su_perscript Property `<control>9` — Toggle Superscript Property of the Selected Text
  - **C_hange Case** (`ChangeCaseSubMenu`)
    - `case_down` _Lower Case of Selection/Word `<control>w` — Lower the Case of the Selection/the Underlying Word
    - `case_up` _Upper Case of Selection/Word `<control><shift>w` — Upper the Case of the Selection/the Underlying Word
    - `case_tggl` _Toggle Case of Selection/Word `<control>g` — Toggle the Case of the Selection/the Underlying Word
  - **_Toggle Heading Property** (`HeadingSubMenu`)
    - `fmt_h1` Toggle h_1 Property `<control>1` — Toggle h1 Property of the Selected Text
    - `fmt_h2` Toggle h_2 Property `<control>2` — Toggle h2 Property of the Selected Text
    - `fmt_h3` Toggle h_3 Property `<control>3` — Toggle h3 Property of the Selected Text
    - `fmt_h4` Toggle h_4 Property `<control>4` — Toggle h4 Property of the Selected Text
    - `fmt_h5` Toggle h_5 Property `<control>5` — Toggle h5 Property of the Selected Text
    - `fmt_h6` Toggle h_6 Property `<control>6` — Toggle h6 Property of the Selected Text
  - `—` (separator)
  - `fmt_indent` _Indent Paragraph `<control>greater` — Indent the Current Paragraph
  - `fmt_unindent` _Unindent Paragraph `<control>less` — Unindent the Current Paragraph
  - `—` (separator)
  - `head_expand` _Expand TOC Headers — Expand TOC Headers
  - `head_collapse` _Collapse TOC Headers — Collapse TOC Headers
  - `—` (separator)
  - **_Justify** (`JustifySubMenu`)
    - `fmt_justify_left` Justify _Left — Justify Left the Current Paragraph
    - `fmt_justify_center` Justify _Center — Justify Center the Current Paragraph
    - `fmt_justify_right` Justify _Right — Justify Right the Current Paragraph
    - `fmt_justify_fill` Justify _Fill — Justify Fill the Current Paragraph
- **I_nsert** (`InsertSubMenu`)
  - `handle_image` Insert I_mage... `<shift><alt>i` — Insert an Image
  - `handle_table` Insert _Table... `<shift><alt>h` — Insert a Table
  - `handle_codebox` Insert _CodeBox... `<shift><alt>d` — Insert a CodeBox
  - `handle_latex` Insert Late_x... `<shift><alt>g` — Insert LatexBox
  - `handle_embfile` Insert _File... `<shift><alt>e` — Insert File
  - `handle_link` Insert/Edit _Link... `<control>l` — Insert a Link/Edit the Underlying Link
  - `handle_anchor` Insert _Anchor... `<shift><alt>a` — Insert an Anchor
  - `insert_toc` Insert T_OC and Headers Collapsors... — Insert Table of Contents and Headers Collapsors/Expanders
  - `insert_timestamp` Insert Timestam_p `<shift><alt>m` — Insert Timestamp
  - `insert_special_char` Insert _Special Character... — Insert a Special Character
  - `insert_horiz_rule` Insert _Horizontal Rule `<control>r` — Insert Horizontal Rule
  - **L_ist** (`ListSubMenu`)
    - `handle_bull_list` Set/Unset _Bulleted List `<shift><alt>l` — Set/Unset the Current Paragraph/Selection as a Bulleted List
    - `handle_num_list` Set/Unset _Numbered List `<shift><alt>n` — Set/Unset the Current Paragraph/Selection as a Numbered List
    - `handle_todo_list` Set/Unset _To-Do List `<shift><alt>t` — Set/Unset the Current Paragraph/Selection as a To-Do List
- `exec_code_los` E_xecute Code Line or Selection `<control>F5` — Execute Code from Current Line or Selected Text
- `exec_code_all` _Execute Code All `F5` — Execute All Code in CodeBox or Node
- `strip_trail_spaces` Stri_p Trailing Spaces — Strip Trailing Spaces
- `—` (separator)
- **_Find** (`FindSubMenu`)
  - `find_in_node` _Find in Node Content... `<control>f` — Find into the Selected Node Content
  - `find_in_allnodes` Find _in Multiple Nodes... `<control><shift>f` — Find in Multiple Nodes
  - `find_in_node_names` Find in _Nodes Names and Tags... `<control>t` — Find in Nodes Names and Tags
  - `find_iter_fw` Find _Again `F3` — Iterate the Last Find Operation
  - `find_iter_bw` Find _Back `F4` — Iterate the Last Find Operation in Opposite Direction
- **_Replace** (`ReplaceSubMenu`)
  - `replace_in_node` _Replace in Node Content... `<control>h` — Replace into the Selected Node Content
  - `replace_in_allnodes` Replace in _Multiple Nodes... `<control><shift>h` — Replace in Multiple Nodes
  - `replace_iter_fw` Replace A_gain `F6` — Iterate the Last Replace Operation

### 2.2 代码框文本（Code）

- `—` (separator)
- `cut_plain` Cu_t as Plain Text `<control><shift>x` — Cut as Plain Text, Discard the Rich Text Formatting
- `copy_plain` _Copy as Plain Text `<control><shift>c` — Copy as Plain Text, Discard the Rich Text Formatting
- `—` (separator)
- `exec_code_los` E_xecute Code Line or Selection `<control>F5` — Execute Code from Current Line or Selected Text
- `exec_code_all` _Execute Code All `F5` — Execute All Code in CodeBox or Node
- `strip_trail_spaces` Stri_p Trailing Spaces — Strip Trailing Spaces
- `repl_tabs_spaces` _Replace Tabs with Spaces — Replace Tabs with Spaces
- **I_nsert** (`InsertSubMenu`)
  - `insert_timestamp` Insert Timestam_p `<shift><alt>m` — Insert Timestamp
  - `insert_special_char` Insert _Special Character... — Insert a Special Character
  - `insert_horiz_rule` Insert _Horizontal Rule `<control>r` — Insert Horizontal Rule
- **C_hange Case** (`ChangeCaseSubMenu`)
  - `case_down` _Lower Case of Selection/Word `<control>w` — Lower the Case of the Selection/the Underlying Word
  - `case_up` _Upper Case of Selection/Word `<control><shift>w` — Upper the Case of the Selection/the Underlying Word
  - `case_tggl` _Toggle Case of Selection/Word `<control>g` — Toggle the Case of the Selection/the Underlying Word
- **Ro_w** (`RowSubMenu`)
  - `cut_row` C_ut Row `<shift><alt>x` — Cut the Current Row/Selected Rows
  - `copy_row` C_opy Row `<shift><alt>c` — Copy the Current Row/Selected Rows
  - `del_row` De_lete Row `<control>k` — Delete the Current Row/Selected Rows
  - `dup_row` _Duplicate Row `<control>d` — Duplicate the Current Row/Selection
  - `mv_up_row` _Move Up Row `<alt>Up` — Move Up the Current Row/Selected Rows
  - `mv_down_row` Mo_ve Down Row `<alt>Down` — Move Down the Current Row/Selected Rows
- `—` (separator)
- **_Find** (`FindSubMenu`)
  - `find_in_node` _Find in Node Content... `<control>f` — Find into the Selected Node Content
  - `find_in_allnodes` Find _in Multiple Nodes... `<control><shift>f` — Find in Multiple Nodes
  - `find_in_node_names` Find in _Nodes Names and Tags... `<control>t` — Find in Nodes Names and Tags
  - `find_iter_fw` Find _Again `F3` — Iterate the Last Find Operation
  - `find_iter_bw` Find _Back `F4` — Iterate the Last Find Operation in Opposite Direction
- **_Replace** (`ReplaceSubMenu`)
  - `replace_in_node` _Replace in Node Content... `<control>h` — Replace into the Selected Node Content
  - `replace_in_allnodes` Replace in _Multiple Nodes... `<control><shift>h` — Replace in Multiple Nodes
  - `replace_iter_fw` Replace A_gain `F6` — Iterate the Last Replace Operation

### 2.3 图片（Image）

- `img_cut` C_ut Image — Cut the Selected Image
- `img_copy` _Copy Image — Copy the Selected Image
- `img_del` _Delete Image — Delete the Selected Image
- `—` (separator)
- `img_edit` _Edit Image... — Edit the Selected Image
- `img_save` _Save Image as PNG... — Save the Selected Image as a PNG file
- `—` (separator)
- `img_link_edit` Edit _Link... — Edit the Link Associated to the Image
- `img_link_dismiss` D_ismiss Link — Dismiss the Link Associated to the Image

### 2.4 LaTeX（Latex）

- `tex_cut` C_ut LatexBox — Cut the Selected LatexBox
- `tex_copy` _Copy LatexBox — Copy the Selected LatexBox
- `tex_del` _Delete LatexBox — Delete the Selected LatexBox
- `—` (separator)
- `tex_edit` _Edit LatexBox... — Edit the Selected LatexBox
- `tex_save` _Save LatexBox as PNG... — Save the Selected LatexBox as a PNG file

### 2.5 锚点（Anchor）

- `anch_cut` C_ut Anchor — Cut the Selected Anchor
- `anch_copy` _Copy Anchor — Copy the Selected Anchor
- `anch_del` _Delete Anchor — Delete the Selected Anchor
- `—` (separator)
- `anch_link` Copy Anchor Link — Copy Link to the Underlying Anchor to Clipboard
- `anch_edit` Edit _Anchor... — Edit the Underlying Anchor

### 2.6 嵌入文件（EmbFile）

- `emb_file_cut` C_ut Embedded File — Cut the Selected Embedded File
- `emb_file_copy` _Copy Embedded File — Copy the Selected Embedded File
- `emb_file_del` _Delete Embedded File — Delete the Selected Embedded File
- `—` (separator)
- `emb_file_open` _Open File... — Open Embedded File
- `emb_file_save` Save _As... — Save File As
- `—` (separator)
- `emb_file_rename` _Rename — Rename Embedded File

### 2.7 终端（Terminal）

- `term_copy` Copy Selection or All `<control><shift>c` — Copy Selection or All
- `term_paste` Paste `<control><shift>v` — Paste
- `term_reset` Reset — Reset

### 2.8 链接（Link）

来源：`src/ct/ct_menu.cc:812-820`（分隔符在前；动作依次为）

- `apply_tag_link` Edit _Link... — Edit the Underlying Link
- `link_cut` C_ut Link — Cut the Selected Link
- `link_copy` _Copy Link — Copy the Selected Link
- `link_dismiss` D_ismiss Link — Dismiss the Selected Link
- `link_delete` _Delete Link — Delete the Selected Link

### 2.9 代码框（Codebox）

来源：`src/ct/ct_menu.cc:821-846`（分组间有分隔符）

- `cut_plain` Cu_t as Plain Text `<control><shift>x` — Cut as Plain Text, Discard the Rich Text Formatting
- `copy_plain` _Copy as Plain Text `<control><shift>c` — Copy as Plain Text, Discard the Rich Text Formatting
- `codebox_load_from_file` CodeBox _Load From Text File... — Load the CodeBox Content From a Text File
- `codebox_save_to_file` CodeBox _Save To Text File... — Save the CodeBox Content To a Text File
- `codebox_cut` C_ut CodeBox — Cut the Selected CodeBox
- `codebox_copy` _Copy CodeBox — Copy the Selected CodeBox
- `codebox_copy_content` _Copy CodeBox Content — Copy the Content of the Selected CodeBox
- `codebox_delete` _Delete CodeBox — Delete the Selected CodeBox
- `codebox_delete_keeping_text` Delete CodeBox _Keep Content — Delete the Selected CodeBox But Keep Its Content
- `codebox_increase_width` Increase CodeBox Width `<alt>parenright` — Increase the Width of the CodeBox
- `codebox_decrease_width` Decrease CodeBox Width `<alt>parenleft` — Decrease the Width of the CodeBox
- `codebox_increase_height` Increase CodeBox Height `<control><shift>i` — Increase the Height of the CodeBox
- `codebox_decrease_height` Decrease CodeBox Height `<control><shift>u` — Decrease the Height of the CodeBox
- `exec_code_all` _Execute Code All `F5` — Execute All Code in CodeBox or Node
- `exec_code_los` E_xecute Code Line or Selection `<control>F5` — Execute Code from Current Line or Selected Text
- `strip_trail_spaces` Stri_p Trailing Spaces — Strip Trailing Spaces
- `repl_tabs_spaces` _Replace Tabs with Spaces — Replace Tabs with Spaces
- `codebox_change_properties` Change CodeBox _Properties... `<shift><alt>u` — Edit the Properties of the CodeBox

### 2.10 表格单元格（Table cell）

来源：`src/ct/ct_menu.cc:852-888`（分组间有分隔符；条件项见备注）

- `table_cut` C_ut Table — Cut the Selected Table
- `table_copy` _Copy Table — Copy the Selected Table
- `table_delete` _Delete Table — Delete the Selected Table
- `table_column_add` _Add Column — Add a Table Column
- `table_column_cut` Cu_t Column — Cut a Table Column
- `table_column_copy` _Copy Column — Copy a Table Column
- `table_column_paste` _Paste Column — Paste a Table Column
- `table_column_delete` De_lete Column — Delete the Selected Table Column
- `table_column_left` Move Column _Left `<control><shift>b` — Move the Selected Column Left；仅当非首列（`not first_col`）
- `table_column_right` Move Column _Right `<control><shift>m` — Move the Selected Column Right；仅当非末列（`not last_col`）
- `table_column_increase_width` Increase Column Width `<alt>greater` — Increase the Width of the Column
- `table_column_decrease_width` Decrease Column Width `<alt>less` — Decrease the Width of the Column
- `table_row_add` _Add Row `<control>comma` — Add a Table Row
- `table_row_cut` Cu_t Row — Cut a Table Row
- `table_row_copy` _Copy Row — Copy a Table Row
- `table_row_paste` _Paste Row — Paste a Table Row
- `table_row_delete` De_lete Row `<shift><alt>q` — Delete the Selected Table Row
- `table_row_up` Move Row _Up `<control><shift>j` — Move the Selected Row Up；仅当非首行（`not first_row`）
- `table_row_down` Move Row _Down `<control>j` — Move the Selected Row Down；仅当非末行（`not last_row`）
- `table_rows_sort_ascending` Sort Rows As_cending — Sort all the Rows Ascending
- `table_rows_sort_descending` Sort Rows De_scending — Sort all the Rows Descending
- `table_edit_properties` _Edit Table Properties... — Edit the Table Properties
- `table_export` _Table Export... — Export Table as CSV File

### 2.11 节点（Node）

复用 Tree 子树：`src/ct/ct_menu.cc:804`（xpath `/menubar/menu[@action='TreeMenu']/*`），即 §1 **_Tree** 菜单全部条目。

## 3. 运行期动态填充子菜单

| 子菜单 id | 位置 | 填充来源 | 证据 |
| --- | --- | --- | --- |
| `RecentDocsSubMenu` | File > Recent Documents | 最近文档列表（最多 10 条）+ 从列表移除子菜单 | `ct_menu.cc:731-776`、`ct_menu_actions.cc:60-61` |
| `BookmarksSubMenu` | Tree > Bookmarks | 当前书签列表（节点名 + 跳转） | `ct_menu.cc:694-727`、`ct_menu_actions.cc:56` |
| `BookmarksMenu` | 顶部 Bookmarks 菜单 | 同上书签列表 | `ct_menu.cc:694-727`、`ct_menu_actions.cc:49` |

## 4. 条件 / 平台相关动作

| action id | 条件 | 说明 | 证据 |
| --- | --- | --- | --- |
| `vim_mode_toggle` | GtkSourceView ≥ 5.4 | 启用/禁用 VIM 模式 | `ct_menu_actions.cc:307-310` |
| `toggle_show_vte` | `HAVE_VTE` | 显示/隐藏终端面板 | `ct_menu_actions.cc:421-423` |
| `toggle_focus_vte_text` | `HAVE_VTE` | 终端/文本焦点切换 | `ct_menu_actions.cc:424-425` |
| `toggle_always_on_top` | GTK3 构建 | 窗口置顶开关 | `ct_menu_actions.cc:449-452` |
| `menubar_in_titlebar` | 配置 `menubarInTitlebar` | 标签/图标随配置在“启用/禁用菜单栏入标题栏”间切换 | `ct_menu_actions.cc:453-460` |
| `toggle_show_mainwin` | 托盘场景 | 显示/隐藏主窗口（驻留托盘时） | `ct_menu_actions.cc:593-594` |
