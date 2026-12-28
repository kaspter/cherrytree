# 快捷键表（上游 CherryTree 1.7.4 冻结）

> 证据等级：[S] 上游源码。来源：`src/ct/ct_menu_actions.cc:38-618`（`CtMenuAction` 第 5 字段 `built_in_shortcut`）；自定义覆盖存于 `customKbShortcuts` 映射（`ct_config.h:285`、`ct_config.cc:828`），在首选项 > Keyboard Shortcuts 页编辑（`ct_pref_dlg_kb_shortcuts.cc:55`）。

## 1. 记法

| 写法 | 含义 |
| --- | --- |
| `<control>` | Ctrl |
| `<shift>` | Shift |
| `<alt>` | Alt |
| `<meta>` | Meta（Win/Command 键） |
| `F1`–`F12` | 功能键 |
| `Up`/`Down`/`Left`/`Right` | 方向键 |
| `comma` `parenleft` `parenright` `greater` `less` | GDK keysym：`,` `(` `)` `>` `<` |

> 自定义快捷键经 `CtMenuAction::get_shortcut()` 优先取配置覆盖，缺省回退内置值（`ct_menu.cc:587-591`）。

## 2. 内置快捷键表（有绑定的动作）

| action id | 分类 | 标签 | 内置快捷键 | 说明 | 源码行 |
| --- | --- | --- | --- | --- | --- |
| `term_copy` |  | Copy Selection or All | `<control><shift>c` | Copy Selection or All | 611 |
| `term_paste` |  | Paste | `<control><shift>v` | Paste | 613 |
| `act_undo` | Edit/Insert | _Undo | `<control>z` | Undo Last Operation | 111 |
| `act_redo` | Edit/Insert | _Redo | `<control>y` | Redo Previously Discarded Operation | 113 |
| `handle_image` | Edit/Insert | Insert I_mage... | `<shift><alt>i` | Insert an Image | 115 |
| `handle_latex` | Edit/Insert | Insert Late_x... | `<shift><alt>g` | Insert LatexBox | 117 |
| `handle_table` | Edit/Insert | Insert _Table... | `<shift><alt>h` | Insert a Table | 119 |
| `handle_codebox` | Edit/Insert | Insert _CodeBox... | `<shift><alt>d` | Insert a CodeBox | 121 |
| `handle_embfile` | Edit/Insert | Insert _File... | `<shift><alt>e` | Insert File | 123 |
| `handle_link` | Edit/Insert | Insert/Edit _Link... | `<control>l` | Insert a Link/Edit the Underlying Link | 125 |
| `handle_anchor` | Edit/Insert | Insert _Anchor... | `<shift><alt>a` | Insert an Anchor | 127 |
| `insert_timestamp` | Edit/Insert | Insert Timestam_p | `<shift><alt>m` | Insert Timestamp | 131 |
| `insert_horiz_rule` | Edit/Insert | Insert _Horizontal Rule | `<control>r` | Insert Horizontal Rule | 135 |
| `case_down` | Edit/Insert | _Lower Case of Selection/Word | `<control>w` | Lower the Case of the Selection/the Underlying Word | 137 |
| `case_up` | Edit/Insert | _Upper Case of Selection/Word | `<control><shift>w` | Upper the Case of the Selection/the Underlying Word | 139 |
| `case_tggl` | Edit/Insert | _Toggle Case of Selection/Word | `<control>g` | Toggle the Case of the Selection/the Underlying Word | 141 |
| `cut_plain` | Edit/Insert | Cu_t as Plain Text | `<control><shift>x` | Cut as Plain Text, Discard the Rich Text Formatting | 143 |
| `copy_plain` | Edit/Insert | _Copy as Plain Text | `<control><shift>c` | Copy as Plain Text, Discard the Rich Text Formatting | 145 |
| `paste_plain` | Edit/Insert | _Paste as Plain Text | `<control><shift>v` | Paste as Plain Text, Discard the Rich Text Formatting | 147 |
| `cut_row` | Edit/Insert | C_ut Row | `<shift><alt>x` | Cut the Current Row/Selected Rows | 149 |
| `copy_row` | Edit/Insert | C_opy Row | `<shift><alt>c` | Copy the Current Row/Selected Rows | 151 |
| `del_row` | Edit/Insert | De_lete Row | `<control>k` | Delete the Current Row/Selected Rows | 153 |
| `dup_row` | Edit/Insert | _Duplicate Row | `<control>d` | Duplicate the Current Row/Selection | 155 |
| `mv_up_row` | Edit/Insert | _Move Up Row | `<alt>Up` | Move Up the Current Row/Selected Rows | 157 |
| `mv_down_row` | Edit/Insert | Mo_ve Down Row | `<alt>Down` | Move Down the Current Row/Selected Rows | 159 |
| `table_column_left` | Edit/Insert | Move Column _Left | `<control><shift>b` | Move the Selected Column Left | 178 |
| `table_column_right` | Edit/Insert | Move Column _Right | `<control><shift>m` | Move the Selected Column Right | 180 |
| `table_column_increase_width` | Edit/Insert | Increase Column Width | `<alt>greater` | Increase the Width of the Column | 182 |
| `table_column_decrease_width` | Edit/Insert | Decrease Column Width | `<alt>less` | Decrease the Width of the Column | 185 |
| `table_row_add` | Edit/Insert | _Add Row | `<control>comma` | Add a Table Row | 188 |
| `table_row_delete` | Edit/Insert | De_lete Row | `<shift><alt>q` | Delete the Selected Table Row | 196 |
| `table_row_up` | Edit/Insert | Move Row _Up | `<control><shift>j` | Move the Selected Row Up | 198 |
| `table_row_down` | Edit/Insert | Move Row _Down | `<control>j` | Move the Selected Row Down | 200 |
| `codebox_change_properties` | Edit/Insert | Change CodeBox _Properties... | `<shift><alt>u` | Edit the Properties of the CodeBox | 211 |
| `codebox_increase_width` | Edit/Insert | Increase CodeBox Width | `<alt>parenright` | Increase the Width of the CodeBox | 227 |
| `codebox_decrease_width` | Edit/Insert | Decrease CodeBox Width | `<alt>parenleft` | Decrease the Width of the CodeBox | 230 |
| `codebox_increase_height` | Edit/Insert | Increase CodeBox Height | `<control><shift>i` | Increase the Height of the CodeBox | 233 |
| `codebox_decrease_height` | Edit/Insert | Decrease CodeBox Height | `<control><shift>u` | Decrease the Height of the CodeBox | 236 |
| `ct_open_file` | File | _Open File... | `<control>o` | Open a CherryTree File | 80 |
| `ct_open_folder` | File | Open Fo_lder... | `<control><shift>o` | Open a CherryTree Folder | 82 |
| `ct_save` | File | _Save | `<control>s` | Save File | 84 |
| `ct_save_as` | File | Save _As... | `<control><shift>s` | Save File As | 88 |
| `do_print` | File | P_rint... | `<control>p` | Print | 92 |
| `preferences_dlg` | File | _Preferences | `<shift><alt>p` | Preferences | 94 |
| `quit_app` | File | _Quit | `<control>q` | Quit the Application | 104 |
| `exit_app` | File | E_xit CherryTree | `<control><shift>q` | Exit from CherryTree | 106 |
| `select_node` | Find/Replace | _Quick Node Selection... | `<control><shift>g` | Quick Node Selection | 392 |
| `find_in_node_names` | Find/Replace | Find in _Nodes Names and Tags... | `<control>t` | Find in Nodes Names and Tags | 394 |
| `find_in_node` | Find/Replace | _Find in Node Content... | `<control>f` | Find into the Selected Node Content | 396 |
| `find_in_allnodes` | Find/Replace | Find _in Multiple Nodes... | `<control><shift>f` | Find in Multiple Nodes | 398 |
| `find_iter_fw` | Find/Replace | Find _Again | `F3` | Iterate the Last Find Operation | 400 |
| `find_iter_bw` | Find/Replace | Find _Back | `F4` | Iterate the Last Find Operation in Opposite Direction | 402 |
| `replace_in_node` | Find/Replace | _Replace in Node Content... | `<control>h` | Replace into the Selected Node Content | 404 |
| `replace_in_allnodes` | Find/Replace | Replace in _Multiple Nodes... | `<control><shift>h` | Replace in Multiple Nodes | 406 |
| `replace_iter_fw` | Find/Replace | Replace A_gain | `F6` | Iterate the Last Replace Operation | 409 |
| `toggle_show_allmatches_dlg` | Find/Replace | Show All Matches _Dialog... | `<control><shift>a` | Show Search All Matches Dialog | 411 |
| `fmt_latest` | Format | Repeat _Last Format | `F7` | Repeat Latest Text Format Type | 244 |
| `fmt_rm` | Format | _Remove Formatting | `<control><shift>r` | Remove the Formatting from the Selected Text | 246 |
| `fmt_color_fg` | Format | Text _Color Foreground | `<shift><alt>f` | Change the Color of the Selected Text Foreground | 248 |
| `fmt_color_bg` | Format | Text C_olor Background | `<shift><alt>b` | Change the Color of the Selected Text Background | 250 |
| `fmt_bold` | Format | Toggle _Bold Property | `<control>b` | Toggle Bold Property of the Selected Text | 252 |
| `fmt_italic` | Format | Toggle _Italic Property | `<control>i` | Toggle Italic Property of the Selected Text | 254 |
| `fmt_underline` | Format | Toggle _Underline Property | `<control>u` | Toggle Underline Property of the Selected Text | 256 |
| `fmt_strikethrough` | Format | Toggle Stri_kethrough Property | `<control>e` | Toggle Strikethrough Property of the Selected Text | 258 |
| `fmt_h1` | Format | Toggle h_1 Property | `<control>1` | Toggle h1 Property of the Selected Text | 260 |
| `fmt_h2` | Format | Toggle h_2 Property | `<control>2` | Toggle h2 Property of the Selected Text | 262 |
| `fmt_h3` | Format | Toggle h_3 Property | `<control>3` | Toggle h3 Property of the Selected Text | 264 |
| `fmt_h4` | Format | Toggle h_4 Property | `<control>4` | Toggle h4 Property of the Selected Text | 266 |
| `fmt_h5` | Format | Toggle h_5 Property | `<control>5` | Toggle h5 Property of the Selected Text | 268 |
| `fmt_h6` | Format | Toggle h_6 Property | `<control>6` | Toggle h6 Property of the Selected Text | 270 |
| `fmt_small` | Format | Toggle _Small Property | `<control>7` | Toggle Small Property of the Selected Text | 272 |
| `fmt_subscript` | Format | Toggle Su_bscript Property | `<control>8` | Toggle Subscript Property of the Selected Text | 274 |
| `fmt_superscript` | Format | Toggle Su_perscript Property | `<control>9` | Toggle Superscript Property of the Selected Text | 276 |
| `fmt_monospace` | Format | Toggle _Monospace Property | `<control>m` | Toggle Monospace Property of the Selected Text | 278 |
| `handle_bull_list` | Format | Set/Unset _Bulleted List | `<shift><alt>l` | Set/Unset the Current Paragraph/Selection as a Bulleted List | 280 |
| `handle_num_list` | Format | Set/Unset _Numbered List | `<shift><alt>n` | Set/Unset the Current Paragraph/Selection as a Numbered List | 282 |
| `handle_todo_list` | Format | Set/Unset _To-Do List | `<shift><alt>t` | Set/Unset the Current Paragraph/Selection as a To-Do List | 284 |
| `fmt_indent` | Format | _Indent Paragraph | `<control>greater` | Indent the Current Paragraph | 294 |
| `fmt_unindent` | Format | _Unindent Paragraph | `<control>less` | Unindent the Current Paragraph | 296 |
| `ct_help` | Help | Online _Manual | `F1` | CherryTree's Online Manual | 531 |
| `spellcheck_toggle` | Tools | Enable/Disable _Spell Check | `<shift><alt>s` | Toggle Enable/Disable Spell Check | 305 |
| `command_palette` | Tools | _Command Palette... | `<control><shift>p` | Command Palette | 315 |
| `exec_code_all` | Tools | _Execute Code All | `F5` | Execute All Code in CodeBox or Node | 317 |
| `exec_code_los` | Tools | E_xecute Code Line or Selection | `<control>F5` | Execute Code from Current Line or Selected Text | 319 |
| `go_node_prev` | Tree | Go _Back | `<alt>Left` | Go to the Previous Visited Node | 324 |
| `go_node_next` | Tree | Go _Forward | `<alt>Right` | Go to the Next Visited Node | 326 |
| `tree_add_node` | Tree | Add _Node... | `<control>n` | Add a Node having the same Parent of the Selected Node | 328 |
| `tree_add_subnode` | Tree | Add _Subnode... | `<control><shift>n` | Add a Child Node to the Selected Node | 330 |
| `tree_dup_node` | Tree | _Duplicate Node | `<control><shift>d` | Duplicate the Selected Node | 332 |
| `tree_node_date_root` | Tree | Insert _Today's Node Under Tree Root | `F8` | Insert a Node with Hierarchy Year/Month/Day for Today Under the Tree Root | 342 |
| `tree_node_date_sel` | Tree | Insert Toda_y's Node Under Selected Node | `<control>F8` | Insert a Node with Hierarchy Year/Month/Day for Today Under the Selected Node | 344 |
| `tree_node_prop` | Tree | C_hange Node Properties... | `F2` | Edit the Properties of the Selected Node | 350 |
| `tree_node_toggle_ro` | Tree | Toggle _Read Only | `<shift><alt>r` | Toggle the Read Only Property of the Selected Node | 352 |
| `node_bookmark` | Tree | Add to Boo_kmarks | `<control><shift>k` | Add the Current Node to the Bookmarks List | 361 |
| `node_unbookmark` | Tree | Remove from Boo_kmarks | `<shift><alt>k` | Remove the Current Node from the Bookmarks List | 363 |
| `nodes_all_expand` | Tree | E_xpand All Nodes | `<control><shift>e` | Expand All the Tree Nodes | 365 |
| `nodes_all_collapse` | Tree | _Collapse All Nodes | `<control><shift>l` | Collapse All the Tree Nodes | 367 |
| `tree_node_up` | Tree | Node _Up | `<shift><alt>Up` | Move the Selected Node Up | 369 |
| `tree_node_down` | Tree | Node _Down | `<shift><alt>Down` | Move the Selected Node Down | 371 |
| `tree_node_left` | Tree | Node _Left | `<shift><alt>Left` | Move the Selected Node Left | 373 |
| `tree_node_right` | Tree | Node _Right | `<shift><alt>Right` | Move the Selected Node Right | 375 |
| `tree_node_new_father` | Tree | Node Change _Parent... | `<shift><alt>j` | Change the Selected Node's Parent | 377 |
| `toggle_show_tree` | View | Show/Hide _Tree Explorer | `F9` | Toggle Show/Hide Tree | 419 |
| `toggle_show_vte` | View | Show/Hide Te_rminal | `<control>F9` | Toggle Show/Hide Terminal | 422 |
| `toggle_focus_vte_text` | View | Toggle Focus Terminal/Te_xt | `<control><shift>t` | Toggle Focus Between Terminal and Text | 424 |
| `toggle_show_menubar` | View | Show/Hide _Menubar | `F12` | Toggle Show/Hide Menubar | 427 |
| `toggle_focus_tree_text` | View | Toggle _Focus Tree/Text | `<control>Tab` | Toggle Focus Between Tree and Text | 437 |
| `toggle_fullscreen` | View | Full Screen _On/Off | `F11` | Toggle Full Screen On/Off | 447 |

## 3. 无内置快捷键的动作（156 项）

供 P0.3 parity matrix 标注；这些动作仅由菜单/工具栏/弹出菜单触发。

| action id | 分类 | 标签 | 说明 | 源码行 |
| --- | --- | --- | --- | --- |
| `FileMenu` |  | _File |  | 41 |
| `EditMenu` |  | _Edit |  | 42 |
| `InsertMenu` |  | _Insert |  | 43 |
| `FormatMenu` |  | F_ormat |  | 44 |
| `TreeMenu` |  | _Tree |  | 45 |
| `ToolsMenu` |  | Too_ls |  | 46 |
| `SearchMenu` |  | _Search |  | 47 |
| `ViewMenu` |  | _View |  | 48 |
| `BookmarksMenu` |  | _Bookmarks |  | 49 |
| `HelpMenu` |  | _Help |  | 50 |
| `TreeDateSubMenu` |  | Insert _Date Node |  | 53 |
| `TreeMoveSubMenu` |  | Node _Move |  | 54 |
| `TreeSortSubMenu` |  | Nod_es Sort |  | 55 |
| `BookmarksSubMenu` |  | B_ookmarks |  | 56 |
| `ImportSubMenu` |  | _Import |  | 57 |
| `ExportSubMenu` |  | _Export |  | 58 |
| `PrefSubMenu` |  | _Preferences |  | 59 |
| `RecentDocsSubMenu` |  | _Recent Documents | Open a Recent CherryTree Document | 60 |
| `ChangeCaseSubMenu` |  | C_hange Case |  | 62 |
| `ListSubMenu` |  | L_ist |  | 63 |
| `JustifySubMenu` |  | _Justify |  | 64 |
| `FontSubMenu` |  | Toggle _Font Property |  | 65 |
| `HeadingSubMenu` |  | _Toggle Heading Property |  | 66 |
| `InsertSubMenu` |  | I_nsert |  | 67 |
| `FindSubMenu` |  | _Find |  | 68 |
| `ReplaceSubMenu` |  | _Replace |  | 69 |
| `RowSubMenu` |  | Ro_w |  | 70 |
| `TableSubMenu` |  | _Table |  | 71 |
| `CodeBoxSubMenu` |  | _CodeBox |  | 72 |
| `FormattingSubMenu` |  | F_ormat |  | 73 |
| `anch_cut` |  | C_ut Anchor | Cut the Selected Anchor | 547 |
| `anch_copy` |  | _Copy Anchor | Copy the Selected Anchor | 549 |
| `anch_del` |  | _Delete Anchor | Delete the Selected Anchor | 551 |
| `anch_edit` |  | Edit _Anchor... | Edit the Underlying Anchor | 553 |
| `anch_link` |  | Copy Anchor Link | Copy Link to the Underlying Anchor to Clipboard | 555 |
| `emb_file_cut` |  | C_ut Embedded File | Cut the Selected Embedded File | 557 |
| `emb_file_copy` |  | _Copy Embedded File | Copy the Selected Embedded File | 559 |
| `emb_file_del` |  | _Delete Embedded File | Delete the Selected Embedded File | 561 |
| `emb_file_save` |  | Save _As... | Save File As | 563 |
| `emb_file_open` |  | _Open File... | Open Embedded File | 565 |
| `emb_file_rename` |  | _Rename | Rename Embedded File | 567 |
| `tex_save` |  | _Save LatexBox as PNG... | Save the Selected LatexBox as a PNG file | 569 |
| `tex_edit` |  | _Edit LatexBox... | Edit the Selected LatexBox | 571 |
| `tex_cut` |  | C_ut LatexBox | Cut the Selected LatexBox | 573 |
| `tex_copy` |  | _Copy LatexBox | Copy the Selected LatexBox | 575 |
| `tex_del` |  | _Delete LatexBox | Delete the Selected LatexBox | 577 |
| `img_save` |  | _Save Image as PNG... | Save the Selected Image as a PNG file | 579 |
| `img_edit` |  | _Edit Image... | Edit the Selected Image | 581 |
| `img_cut` |  | C_ut Image | Cut the Selected Image | 583 |
| `img_copy` |  | _Copy Image | Copy the Selected Image | 585 |
| `img_del` |  | _Delete Image | Delete the Selected Image | 587 |
| `img_link_edit` |  | Edit _Link... | Edit the Link Associated to the Image | 589 |
| `img_link_dismiss` |  | D_ismiss Link | Dismiss the Link Associated to the Image | 591 |
| `toggle_show_mainwin` |  | Show/Hide _CherryTree | Toggle Show/Hide CherryTree | 593 |
| `apply_tag_link` |  | Edit _Link... | Edit the Underlying Link | 598 |
| `link_cut` |  | C_ut Link | Cut the Selected Link | 600 |
| `link_copy` |  | _Copy Link | Copy the Selected Link | 602 |
| `link_dismiss` |  | D_ismiss Link | Dismiss the Selected Link | 604 |
| `link_delete` |  | _Delete Link | Delete the Selected Link | 606 |
| `term_reset` |  | Reset | Reset | 615 |
| `insert_toc` | Edit/Insert | Insert T_OC and Headers Collapsors... | Insert Table of Contents and Headers Collapsors/Expanders | 129 |
| `insert_special_char` | Edit/Insert | Insert _Special Character... | Insert a Special Character | 133 |
| `table_cut` | Edit/Insert | C_ut Table | Cut the Selected Table | 162 |
| `table_copy` | Edit/Insert | _Copy Table | Copy the Selected Table | 164 |
| `table_delete` | Edit/Insert | _Delete Table | Delete the Selected Table | 166 |
| `table_column_add` | Edit/Insert | _Add Column | Add a Table Column | 168 |
| `table_column_cut` | Edit/Insert | Cu_t Column | Cut a Table Column | 170 |
| `table_column_copy` | Edit/Insert | _Copy Column | Copy a Table Column | 172 |
| `table_column_paste` | Edit/Insert | _Paste Column | Paste a Table Column | 174 |
| `table_column_delete` | Edit/Insert | De_lete Column | Delete the Selected Table Column | 176 |
| `table_row_cut` | Edit/Insert | Cu_t Row | Cut a Table Row | 190 |
| `table_row_copy` | Edit/Insert | _Copy Row | Copy a Table Row | 192 |
| `table_row_paste` | Edit/Insert | _Paste Row | Paste a Table Row | 194 |
| `table_rows_sort_descending` | Edit/Insert | Sort Rows De_scending | Sort all the Rows Descending | 202 |
| `table_rows_sort_ascending` | Edit/Insert | Sort Rows As_cending | Sort all the Rows Ascending | 204 |
| `table_edit_properties` | Edit/Insert | _Edit Table Properties... | Edit the Table Properties | 206 |
| `table_export` | Edit/Insert | _Table Export... | Export Table as CSV File | 208 |
| `codebox_load_from_file` | Edit/Insert | CodeBox _Load From Text File... | Load the CodeBox Content From a Text File | 213 |
| `codebox_save_to_file` | Edit/Insert | CodeBox _Save To Text File... | Save the CodeBox Content To a Text File | 215 |
| `codebox_cut` | Edit/Insert | C_ut CodeBox | Cut the Selected CodeBox | 217 |
| `codebox_copy` | Edit/Insert | _Copy CodeBox | Copy the Selected CodeBox | 219 |
| `codebox_copy_content` | Edit/Insert | _Copy CodeBox Content | Copy the Content of the Selected CodeBox | 221 |
| `codebox_delete` | Edit/Insert | _Delete CodeBox | Delete the Selected CodeBox | 223 |
| `codebox_delete_keeping_text` | Edit/Insert | Delete CodeBox _Keep Content | Delete the Selected CodeBox But Keep Its Content | 225 |
| `export_pdf` | Export | Export To _PDF | Export To PDF | 510 |
| `export_html` | Export | Export To _HTML | Export To HTML | 512 |
| `export_txt` | Export | Export to Plain _Text | Export to Plain Text | 514 |
| `export_ct` | Export | _Export To CherryTree | Export To CherryTree File or Folder | 516 |
| `ct_new_inst` | File | _New Instance... | Start a New Instance of CherryTree | 78 |
| `ct_vacuum` | File | Save and _Vacuum | Save File and Vacuum | 86 |
| `print_page_setup` | File | Pa_ge Setup... | Set up the Page for Printing | 90 |
| `pref_import` | File | _Import Preferences... | Import Preferences | 96 |
| `pref_export` | File | _Export Preferences... | Export Preferences | 98 |
| `tree_parse_info` | File | Tree In_fo | Tree Summary Information | 100 |
| `doc_path_clip` | File | _Document Path to Clipboard | Copy Document Path to Clipboard | 102 |
| `tree_clear_exclude_from_search` | Find/Replace | _Clear All Exclusions From Search | Clear All Tree Nodes Properties of Exclusions From Search | 414 |
| `fmt_clone` | Format | Format Clo_ne | Clone the Text Format Type at Cursor | 242 |
| `fmt_justify_left` | Format | Justify _Left | Justify Left the Current Paragraph | 286 |
| `fmt_justify_center` | Format | Justify _Center | Justify Center the Current Paragraph | 288 |
| `fmt_justify_right` | Format | Justify _Right | Justify Right the Current Paragraph | 290 |
| `fmt_justify_fill` | Format | Justify _Fill | Justify Fill the Current Paragraph | 292 |
| `head_expand` | Format | _Expand TOC Headers | Expand TOC Headers | 298 |
| `head_collapse` | Format | _Collapse TOC Headers | Collapse TOC Headers | 300 |
| `ct_check_newer` | Help | _Check Newer Version | Check for a Newer Version Available Online | 521 |
| `ct_homepage` | Help | _Website | Visit CherryTree's Website | 523 |
| `ct_github` | Help | _Source Code | Browse CherryTree's Source Code Online | 525 |
| `ct_issues` | Help | _Report a Bug | Report a Bug in CherryTree | 527 |
| `ct_donate` | Help | _Donate | Donate to Support CherryTree | 529 |
| `ct_about` | Help | _About | About CherryTree | 533 |
| `open_cfg_folder` | Help | _Open Preferences Directory | Open the Directory with Preferences Files | 535 |
| `import_ct_file` | Import | From _CherryTree File | Add Nodes of a CherryTree File to the Current Tree | 464 |
| `import_ct_folder` | Import | From _CherryTree Folder | Add Nodes of a CherryTree Folder to the Current Tree | 466 |
| `import_indented_list` | Import | From _Indented List File | Add Nodes from an Indented List File to the Current Tree | 468 |
| `import_txt_file` | Import | From _Plain Text File | Add Node from a Plain Text File to the Current Tree | 471 |
| `import_txt_folder` | Import | From _Folder of Plain Text Files | Add Nodes from a Folder of Plain Text Files to the Current Tree | 473 |
| `import_html_file` | Import | From _HTML File | Add Node from an HTML File to the Current Tree | 476 |
| `import_html_folder` | Import | From _Folder of HTML Files | Add Nodes from a Folder of HTML Files to the Current Tree | 478 |
| `import_md_file` | Import | From _Markdown File | Add a node from a Markdown File to the Current Tree | 481 |
| `import_md_folder` | Import | From _Folder of Markdown Files | Add Nodes from a Folder of Markdown Files to the Current Tree | 483 |
| `import_gnote` | Import | From _Gnote Folder | Add Nodes of a Gnote Folder to the Current Tree | 486 |
| `import_keepnote` | Import | From _KeepNote Folder | Add Nodes of a KeepNote Folder to the Current Tree | 488 |
| `import_leo` | Import | From _Leo File | Add Nodes of a Leo File to the Current Tree | 491 |
| `import_mempad` | Import | From _Mempad File | Add Nodes of a Mempad File to the Current Tree | 493 |
| `import_notecase` | Import | From _NoteCase HTML File | Add Nodes of a NoteCase HTML File to the Current Tree | 495 |
| `import_rednotebook` | Import | From _RedNotebook HTML File | Add Nodes of a RedNotebook HTML file to the Current Tree | 497 |
| `import_tomboy` | Import | From T_omboy Folder | Add Nodes of a Tomboy Folder to the Current Tree | 500 |
| `import_treepad` | Import | From T_reepad Lite File | Add Nodes of a Treepad Lite File to the Current Tree | 502 |
| `import_zim` | Import | From _Zim Folder | Add Nodes of a Zim Folder to the Current Tree | 504 |
| `vim_mode_toggle` | Tools | Enable/Disable _VIM Mode | Toggle Enable/Disable VIM Mode；GtkSourceView ≥ 5.4 | 308 |
| `strip_trail_spaces` | Tools | Stri_p Trailing Spaces | Strip Trailing Spaces | 311 |
| `repl_tabs_spaces` | Tools | _Replace Tabs with Spaces | Replace Tabs with Spaces | 313 |
| `tree_dup_node_subnodes` | Tree | Duplicate Node _and Subnodes | Duplicate the Selected Node and the Subnodes | 334 |
| `tree_shared_node` | Tree | _Create Shared Node | Create a New Node Sharing the Same Data of the Selected Node | 336 |
| `tree_copy_node_subnodes` | Tree | Copy Node and S_ubnodes | Copy the Selected Node and the Subnodes | 338 |
| `tree_paste_node_subnodes` | Tree | _Paste Node and Subnodes | Paste the Copied Node and Subnodes | 340 |
| `tree_node_date_tomorrow_root` | Tree | Insert T_omorrow's Node Under Tree Root | Insert a Node with Hierarchy Year/Month/Day for Tomorrow Under the Tree Root | 346 |
| `tree_node_date_tomorrow_sel` | Tree | Insert Tomorro_w's Node Under Selected Node | Insert a Node with Hierarchy Year/Month/Day for Tomorrow Under the Selected Node | 348 |
| `tree_node_link` | Tree | Cop_y Link to Node | Copy Link to the Selected Node to Clipboard | 354 |
| `child_nodes_inherit_syntax` | Tree | Children _Inherit Syntax | Change the Selected Node's Children Syntax Highlighting to the Parent's Syntax Highlighting | 356 |
| `handle_bookmarks` | Tree | _Handle Bookmarks... | Handle the Bookmarks List | 359 |
| `tree_all_sort_asc` | Tree | Sort Tree _Ascending | Sort the Tree Ascending | 379 |
| `tree_all_sort_desc` | Tree | Sort Tree _Descending | Sort the Tree Descending | 381 |
| `tree_sibl_sort_asc` | Tree | Sort Siblings A_scending | Sort all the Siblings of the Selected Node Ascending | 383 |
| `tree_sibl_sort_desc` | Tree | Sort Siblings D_escending | Sort all the Siblings of the Selected Node Descending | 385 |
| `tree_node_del` | Tree | De_lete Node | Delete the Selected Node | 387 |
| `toggle_show_toolbar` | View | Show/Hide Tool_bar | Toggle Show/Hide Toolbar | 429 |
| `toggle_show_statusbar` | View | Show/Hide _Statusbar | Toggle Show/Hide Statusbar | 431 |
| `toggle_show_treelines` | View | Show/Hide _Lines Node Parent to Children | Toggle Show/Hide Lines Between Node Parent and Children | 433 |
| `toggle_show_node_name_head` | View | Show/Hide Node Name _Header | Toggle Show/Hide Node Name Header | 435 |
| `toolbar_icons_size_p` | View | _Increase Toolbar Icons Size | Increase the Size of the Toolbar Icons | 439 |
| `toolbar_icons_size_m` | View | _Decrease Toolbar Icons Size | Decrease the Size of the Toolbar Icons | 441 |
| `more_visit_nnh` | View | More Last _Visited Nodes on Node Name Header | Increase the Number of Last Visited Nodes on Node Name Header | 443 |
| `less_visit_nnh` | View | L_ess Last Visited Nodes on Node Name Header | Decrease the Number of Last Visited Nodes on Node Name Header | 445 |
| `toggle_always_on_top` | View | _Always On Top On/Off | Always On Top On/Off；GTK3 构建 | 450 |
| `menubar_in_titlebar` | View | Disable Menubar i_n Titlebar | Do Not Place the Menubar in the Titlebar；配置 `menubarInTitlebar`（运行期二选一） | 454 |
| `menubar_in_titlebar` | View | Enable Menubar i_n Titlebar | Place the Menubar in the Titlebar；配置 `menubarInTitlebar`（运行期二选一） | 458 |
