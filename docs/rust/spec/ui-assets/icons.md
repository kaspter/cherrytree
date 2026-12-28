# 图标资产索引（上游 CherryTree 1.7.4 冻结）

> 证据等级：[S] 上游源码/资源。**只入库路径与用途索引，不复制 SVG/ICO 二进制**；复刻时从 `out/oracle-src/icons/` 按文件名还原。

## 1. 来源目录清单

| 目录 / 文件 | 数量 | 用途 | 打包 / 安装 |
| --- | --- | --- | --- |
| `icons/*.svg` | 372 | 应用动作图标、节点图标、语言/天气/品牌等内置图标 | `icons.gresource.xml` 清单（372 项），gresource 前缀 `/icons`，`preprocess="xml-stripblanks" compressed="true"` |
| `icons/cherrytree.svg` | 1 | 应用主 logo | gresource；桌面/关于对话框引用 |
| `icons/cherrytree.ico` | 1 | Windows 应用图标（本任务不移植） | 未纳入 gresource |
| `icons/cherry_*.svg` | 11 | 节点樱桃色图标（节点图标面板樱桃色组） | gresource；映射 `CtConst::NODE_CHERRY_ICONS` |
| `icons/Breeze_Light_icons/` | 155 SVG | 备选亮色图标集（Breeze Light） | 选中时复制到配置目录 `icons/`（`ct_pref_dlg_theme.cc:491-516`） |
| `icons/Breeze_Dark_icons/` | 155 SVG | 备选暗色图标集（Breeze Dark） | 同上（`ct_pref_dlg_theme.cc:491-516`） |
| `icons/48px/` | 164 SVG + 1 ICO | 遗留打包快照；未被 CMake 安装规则引用 | 仅作历史留存，复刻时不沿用 |

> 校验：根目录 SVG 数与 `icons.gresource.xml` 条目数均为 372；动作注册表引用的图标 stem 均能在根目录 SVG 中解析（见 §3）。

## 2. 节点樱桃图标映射（`ct_const.h:49-59, 587-598`）

| 序号 | 常量 | 图标文件 |
| --- | --- | --- |
| 0 | `CHERRY_RED` | `icons/cherry_red.svg` |
| 1 | `CHERRY_BLUE` | `icons/cherry_blue.svg` |
| 2 | `CHERRY_ORANGE` | `icons/cherry_orange.svg` |
| 3 | `CHERRY_CYAN` | `icons/cherry_cyan.svg` |
| 4 | `CHERRY_ORANGE_DARK` | `icons/cherry_orange_dark.svg` |
| 5 | `CHERRY_SHERBERT` | `icons/cherry_sherbert.svg` |
| 6 | `CHERRY_YELLOW` | `icons/cherry_yellow.svg` |
| 7 | `CHERRY_GREEN` | `icons/cherry_green.svg` |
| 8 | `CHERRY_PURPLE` | `icons/cherry_purple.svg` |
| 9 | `CHERRY_BLACK` | `icons/cherry_black.svg` |
| 10 | `CHERRY_GRAY` | `icons/cherry_grey.svg` |

## 3. 动作图标对照（注册表 `image` 字段）

共 135 个被引用图标；下表按图标 stem 列出消费它的动作 id 与用途（tooltip）。

| 图标（SVG stem） | 消费动作 id | 用途（首个动作 tooltip） |
| --- | --- | --- |
| `CtConst::APP_NAME` | `toggle_show_mainwin` | Toggle Show/Hide CherryTree |
| `ct_about` | `ct_about` | About CherryTree |
| `ct_add` | `dup_row`, `table_column_add`, `table_row_add`, `toolbar_icons_size_p`, `more_visit_nnh` | Duplicate the Current Row/Selection |
| `ct_anchor_edit` | `anch_edit` | Edit the Underlying Anchor |
| `ct_anchor_insert` | `handle_anchor` | Insert an Anchor |
| `ct_anchor_link` | `anch_link` | Copy Link to the Underlying Anchor to Clipboard |
| `ct_arrow-down` | `head_expand` | Expand TOC Headers |
| `ct_arrow-left` | `head_collapse` | Collapse TOC Headers |
| `ct_bug` | `ct_issues` | Report a Bug in CherryTree |
| `ct_calendar` | `TreeDateSubMenu`, `tree_node_date_root`, `tree_node_date_sel`, `tree_node_date_tomorrow_root`, `tree_node_date_tomorrow_sel` | Insert _Date Node |
| `ct_case_lower` | `case_down` | Lower the Case of the Selection/the Underlying Word |
| `ct_case_toggle` | `ChangeCaseSubMenu`, `case_tggl` | C_hange Case |
| `ct_case_upper` | `case_up` | Upper the Case of the Selection/the Underlying Word |
| `ct_cherries` | `toggle_show_tree` | Toggle Show/Hide Tree |
| `ct_cherry_edit` | `tree_node_prop` | Edit the Properties of the Selected Node |
| `ct_clear` | `ct_vacuum`, `strip_trail_spaces`, `tree_clear_exclude_from_search`, `img_link_dismiss`, `link_dismiss`, `term_reset` | Save File and Vacuum |
| `ct_codebox_edit` | `CodeBoxSubMenu`, `codebox_change_properties` | _CodeBox |
| `ct_codebox_insert` | `handle_codebox` | Insert a CodeBox |
| `ct_color_bg` | `fmt_color_bg` | Change the Color of the Selected Text Background |
| `ct_color_fg` | `fmt_color_fg` | Change the Color of the Selected Text Foreground |
| `ct_directory` | `open_cfg_folder` | Open the Directory with Preferences Files |
| `ct_edit` | `RowSubMenu`, `handle_bookmarks`, `emb_file_rename` | Ro_w |
| `ct_edit_copy` | `doc_path_clip`, `copy_plain`, `copy_row`, `table_copy`, `table_column_copy`, `table_row_copy`, `codebox_copy`, `codebox_copy_content`, `tree_copy_node_subnodes`, `anch_copy`, `emb_file_copy`, `tex_copy`, `img_copy`, `link_copy`, `term_copy` | Copy Document Path to Clipboard |
| `ct_edit_cut` | `cut_plain`, `cut_row`, `table_cut`, `table_column_cut`, `table_row_cut`, `codebox_cut`, `anch_cut`, `emb_file_cut`, `tex_cut`, `img_cut`, `link_cut` | Cut as Plain Text, Discard the Rich Text Formatting |
| `ct_edit_delete` | `del_row`, `table_delete`, `table_column_delete`, `table_row_delete`, `codebox_delete`, `codebox_delete_keeping_text`, `tree_node_del`, `anch_del`, `emb_file_del`, `tex_del`, `img_del`, `link_delete` | Delete the Current Row/Selected Rows |
| `ct_edit_paste` | `paste_plain`, `table_column_paste`, `table_row_paste`, `tree_paste_node_subnodes`, `term_paste` | Paste as Plain Text, Discard the Rich Text Formatting |
| `ct_execute` | `command_palette`, `child_nodes_inherit_syntax` | Command Palette |
| `ct_export_from_cherrytree` | `ExportSubMenu`, `pref_export` | _Export |
| `ct_file_icon` | `handle_embfile` | Insert File |
| `ct_find` | `FindSubMenu`, `select_node`, `find_in_node_names`, `toggle_show_allmatches_dlg` | _Find |
| `ct_find_again` | `find_iter_fw` | Iterate the Last Find Operation |
| `ct_find_all` | `find_in_allnodes` | Find in Multiple Nodes |
| `ct_find_back` | `find_iter_bw` | Iterate the Last Find Operation in Opposite Direction |
| `ct_find_replace` | `ReplaceSubMenu`, `repl_tabs_spaces` | _Replace |
| `ct_find_sel` | `find_in_node` | Find into the Selected Node Content |
| `ct_fmt-indent` | `fmt_indent` | Indent the Current Paragraph |
| `ct_fmt-txt` | `FormattingSubMenu` | F_ormat |
| `ct_fmt-txt-bold` | `fmt_bold` | Toggle Bold Property of the Selected Text |
| `ct_fmt-txt-clear` | `fmt_rm` | Remove the Formatting from the Selected Text |
| `ct_fmt-txt-clone` | `fmt_clone` | Clone the Text Format Type at Cursor |
| `ct_fmt-txt-h1` | `HeadingSubMenu`, `fmt_h1` | _Toggle Heading Property |
| `ct_fmt-txt-h2` | `fmt_h2` | Toggle h2 Property of the Selected Text |
| `ct_fmt-txt-h3` | `fmt_h3` | Toggle h3 Property of the Selected Text |
| `ct_fmt-txt-h4` | `fmt_h4` | Toggle h4 Property of the Selected Text |
| `ct_fmt-txt-h5` | `fmt_h5` | Toggle h5 Property of the Selected Text |
| `ct_fmt-txt-h6` | `fmt_h6` | Toggle h6 Property of the Selected Text |
| `ct_fmt-txt-italic` | `fmt_italic` | Toggle Italic Property of the Selected Text |
| `ct_fmt-txt-latest` | `fmt_latest` | Repeat Latest Text Format Type |
| `ct_fmt-txt-monospace` | `fmt_monospace` | Toggle Monospace Property of the Selected Text |
| `ct_fmt-txt-small` | `fmt_small` | Toggle Small Property of the Selected Text |
| `ct_fmt-txt-strikethrough` | `fmt_strikethrough` | Toggle Strikethrough Property of the Selected Text |
| `ct_fmt-txt-subscript` | `fmt_subscript` | Toggle Subscript Property of the Selected Text |
| `ct_fmt-txt-superscript` | `fmt_superscript` | Toggle Superscript Property of the Selected Text |
| `ct_fmt-txt-underline` | `fmt_underline` | Toggle Underline Property of the Selected Text |
| `ct_fmt-unindent` | `fmt_unindent` | Unindent the Current Paragraph |
| `ct_fonts` | `FontSubMenu` | Toggle _Font Property |
| `ct_from_cherrytree` | `import_ct_file`, `import_ct_folder` | Add Nodes of a CherryTree File to the Current Tree |
| `ct_from_html` | `import_html_file`, `import_html_folder` | Add Node from an HTML File to the Current Tree |
| `ct_from_txt` | `codebox_load_from_file`, `import_indented_list`, `import_txt_file`, `import_txt_folder` | Load the CodeBox Content From a Text File |
| `ct_fullscreen` | `toggle_fullscreen` | Toggle Full Screen On/Off |
| `ct_github` | `ct_github` | Browse CherryTree's Source Code Online |
| `ct_globe` | `ct_homepage` | Visit CherryTree's Website |
| `ct_go-back` | `table_column_left`, `table_column_decrease_width`, `codebox_decrease_width`, `go_node_prev`, `tree_node_left` | Move the Selected Column Left |
| `ct_go-down` | `mv_down_row`, `table_row_down`, `codebox_increase_height`, `tree_node_down` | Move Down the Current Row/Selected Rows |
| `ct_go-forward` | `table_column_right`, `table_column_increase_width`, `codebox_increase_width`, `go_node_next`, `tree_node_right` | Move the Selected Column Right |
| `ct_go-jump` | `TreeMoveSubMenu`, `tree_node_new_father`, `toggle_focus_vte_text`, `toggle_focus_tree_text` | Node _Move |
| `ct_go-up` | `mv_up_row`, `table_row_up`, `codebox_decrease_height`, `tree_node_up` | Move Up the Current Row/Selected Rows |
| `ct_heart` | `ct_donate` | Donate to Support CherryTree |
| `ct_help` | `ct_help` | CherryTree's Online Manual |
| `ct_horiz_rule` | `insert_horiz_rule` | Insert Horizontal Rule |
| `ct_image_edit` | `img_edit` | Edit the Selected Image |
| `ct_image_insert` | `handle_image` | Insert an Image |
| `ct_image_save` | `img_save` | Save the Selected Image as a PNG file |
| `ct_import_in_cherrytree` | `ImportSubMenu`, `pref_import`, `import_md_file`, `import_md_folder`, `import_gnote`, `import_keepnote`, `import_leo`, `import_mempad`, `import_notecase`, `import_rednotebook`, `import_tomboy`, `import_treepad`, `import_zim` | _Import |
| `ct_index` | `insert_toc` | Insert Table of Contents and Headers Collapsors/Expanders |
| `ct_info` | `tree_parse_info` | Tree Summary Information |
| `ct_insert` | `InsertSubMenu`, `insert_special_char` | I_nsert |
| `ct_justify-center` | `JustifySubMenu`, `fmt_justify_center` | _Justify |
| `ct_justify-fill` | `fmt_justify_fill` | Justify Fill the Current Paragraph |
| `ct_justify-left` | `fmt_justify_left` | Justify Left the Current Paragraph |
| `ct_justify-right` | `fmt_justify_right` | Justify Right the Current Paragraph |
| `ct_latex_edit` | `tex_edit` | Edit the Selected LatexBox |
| `ct_latex_insert` | `handle_latex` | Insert LatexBox |
| `ct_latex_save` | `tex_save` | Save the Selected LatexBox as a PNG file |
| `ct_link_handle` | `handle_link`, `img_link_edit`, `apply_tag_link` | Insert a Link/Edit the Underlying Link |
| `ct_list_bulleted` | `ListSubMenu`, `handle_bull_list` | L_ist |
| `ct_list_numbered` | `handle_num_list` | Set/Unset the Current Paragraph/Selection as a Numbered List |
| `ct_list_todo` | `handle_todo_list` | Set/Unset the Current Paragraph/Selection as a To-Do List |
| `ct_locked` | `tree_node_toggle_ro` | Toggle the Read Only Property of the Selected Node |
| `ct_mb_in_tb_no` | `menubar_in_titlebar` | Do Not Place the Menubar in the Titlebar |
| `ct_mb_in_tb_yes` | `menubar_in_titlebar` | Place the Menubar in the Titlebar |
| `ct_menubar` | `toggle_show_menubar` | Toggle Show/Hide Menubar |
| `ct_network` | `ct_check_newer` | Check for a Newer Version Available Online |
| `ct_new-instance` | `ct_new_inst` | Start a New Instance of CherryTree |
| `ct_node_link` | `tree_node_link` | Copy Link to the Selected Node to Clipboard |
| `ct_node_name_header` | `toggle_show_node_name_head` | Toggle Show/Hide Node Name Header |
| `ct_open` | `RecentDocsSubMenu`, `ct_open_file`, `ct_open_folder`, `emb_file_open` | Open a Recent CherryTree Document |
| `ct_pin` | `BookmarksSubMenu`, `toggle_always_on_top` | B_ookmarks |
| `ct_pin-add` | `node_bookmark` | Add the Current Node to the Bookmarks List |
| `ct_pin-remove` | `node_unbookmark` | Remove the Current Node from the Bookmarks List |
| `ct_play` | `exec_code_all`, `exec_code_los` | Execute All Code in CodeBox or Node |
| `ct_preferences` | `PrefSubMenu`, `preferences_dlg` | _Preferences |
| `ct_print` | `print_page_setup`, `do_print` | Set up the Page for Printing |
| `ct_quit-app` | `quit_app`, `exit_app` | Quit the Application |
| `ct_redo` | `act_redo` | Redo Previously Discarded Operation |
| `ct_remove` | `toolbar_icons_size_m`, `less_visit_nnh` | Decrease the Size of the Toolbar Icons |
| `ct_replace_again` | `replace_iter_fw` | Iterate the Last Replace Operation |
| `ct_replace_all` | `replace_in_allnodes` | Replace in Multiple Nodes |
| `ct_replace_sel` | `replace_in_node` | Replace into the Selected Node Content |
| `ct_save` | `ct_save` | Save File |
| `ct_save-as` | `ct_save_as`, `emb_file_save` | Save File As |
| `ct_sort-asc` | `TreeSortSubMenu`, `table_rows_sort_ascending`, `tree_all_sort_asc`, `tree_sibl_sort_asc` | Nod_es Sort |
| `ct_sort-desc` | `table_rows_sort_descending`, `tree_all_sort_desc`, `tree_sibl_sort_desc` | Sort all the Rows Descending |
| `ct_spell-check` | `spellcheck_toggle` | Toggle Enable/Disable Spell Check |
| `ct_statusbar` | `toggle_show_statusbar` | Toggle Show/Hide Statusbar |
| `ct_table_edit` | `TableSubMenu`, `table_edit_properties` | _Table |
| `ct_table_insert` | `handle_table` | Insert a Table |
| `ct_table_save` | `table_export` | Export Table as CSV File |
| `ct_term` | `toggle_show_vte` | Toggle Show/Hide Terminal |
| `ct_timestamp` | `insert_timestamp` | Insert Timestamp |
| `ct_to_cherrytree` | `export_ct` | Export To CherryTree File or Folder |
| `ct_to_html` | `export_html` | Export To HTML |
| `ct_to_pdf` | `export_pdf` | Export To PDF |
| `ct_to_txt` | `codebox_save_to_file`, `export_txt` | Save the CodeBox Content To a Text File |
| `ct_toolbar` | `toggle_show_toolbar` | Toggle Show/Hide Toolbar |
| `ct_tree-node-add` | `tree_add_node` | Add a Node having the same Parent of the Selected Node |
| `ct_tree-node-dupl` | `tree_dup_node` | Duplicate the Selected Node |
| `ct_tree-node-shared` | `tree_shared_node` | Create a New Node Sharing the Same Data of the Selected Node |
| `ct_tree-nodesub-dupl` | `tree_dup_node_subnodes` | Duplicate the Selected Node and the Subnodes |
| `ct_tree-subnode-add` | `tree_add_subnode` | Add a Child Node to the Selected Node |
| `ct_treelines` | `toggle_show_treelines` | Toggle Show/Hide Lines Between Node Parent and Children |
| `ct_undo` | `act_undo` | Undo Last Operation |
| `ct_vim` | `vim_mode_toggle` | Toggle Enable/Disable VIM Mode |
| `ct_zoom-in` | `nodes_all_expand` | Expand All the Tree Nodes |
| `ct_zoom-out` | `nodes_all_collapse` | Collapse All the Tree Nodes |

## 4. 未解析项

| 注册表引用 | 解析结果 | 说明 |
| --- | --- | --- |
| `CtConst::APP_NAME` | `icons/cherrytree.svg` | `APP_NAME` 由 CMake `PACKAGE_NAME` 派生为 `cherrytree`（`ct_const.h` / `CMakeLists.txt` project）；用于关于/窗口图标 |

## 5. 复刻备注

- 图标名即 gresource 资源名（去掉 `.svg`）；GTK 侧通过 `Gtk::Image::new_from_icon_name` 或资源路径加载。
- Breeze 两套图标集与根目录同名 stem 存在重叠；切换图标主题时以配置目录 `icons/` 覆盖内置资源。
- 节点图标面板完整可选集合 = 根目录 372 个 SVG（含品牌/语言/天气/动物/符号等分类），节点属性对话框按 `CtConst` 图标枚举 id 选取。
