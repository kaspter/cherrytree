# 工具栏清单（上游 CherryTree 1.7.4 冻结）

> 证据等级：[S] 上游源码/资源。来源：`src/ct/ct_const.h:261-270`（`TOOLBAR_VEC_DEFAULT`）、`src/ct/ct_menu_ui.cc:29-108`（工具栏 UI 生成）、`src/ct/ct_menu_actions.cc`（图标/标签/tooltip）。配置键 `toolbar_ui_list`：`src/ct/ct_config.cc:431,791`。

## 1. 默认布局

上游默认配置为**单条工具栏**（默认列表中无 `toolbar_split` 分段符）。元素按下列顺序排列；
`separator` 为竖直分隔符，`*` 为“打开文件 + 最近文档”分体按钮（split button）。

| # | 元素 | 动作 id | 图标 | 标签 | 提示（tooltip） |
| --- | --- | --- | --- | --- | --- |
| 1 | 按钮 | `tree_add_node` | `ct_tree-node-add` | Add _Node... | Add a Node having the same Parent of the Selected Node（<control>n） |
| 2 | 按钮 | `tree_add_subnode` | `ct_tree-subnode-add` | Add _Subnode... | Add a Child Node to the Selected Node（<control><shift>n） |
| 3 | separator | — | — | — | 竖直分隔符 |
| 4 | 按钮 | `go_node_prev` | `ct_go-back` | Go _Back | Go to the Previous Visited Node（<alt>Left） |
| 5 | 按钮 | `go_node_next` | `ct_go-forward` | Go _Forward | Go to the Next Visited Node（<alt>Right） |
| 6 | separator | — | — | — | 竖直分隔符 |
| 7 | 按钮 | `ct_open_folder` | `ct_open` | Open Fo_lder... | Open a CherryTree Folder（<control><shift>o） |
| 8 | `*` 分体按钮 | `ct_open_file`（主按钮）+ 最近文档下拉 | `ct_open` | _Open File... | Open a CherryTree File；下拉为 Recent Documents |
| 9 | 按钮 | `ct_save` | `ct_save` | _Save | Save File（<control>s） |
| 10 | 按钮 | `export_pdf` | `ct_to_pdf` | Export To _PDF | Export To PDF |
| 11 | separator | — | — | — | 竖直分隔符 |
| 12 | 按钮 | `find_in_allnodes` | `ct_find_all` | Find _in Multiple Nodes... | Find in Multiple Nodes（<control><shift>f） |
| 13 | separator | — | — | — | 竖直分隔符 |
| 14 | 按钮 | `handle_bull_list` | `ct_list_bulleted` | Set/Unset _Bulleted List | Set/Unset the Current Paragraph/Selection as a Bulleted List（<shift><alt>l） |
| 15 | 按钮 | `handle_num_list` | `ct_list_numbered` | Set/Unset _Numbered List | Set/Unset the Current Paragraph/Selection as a Numbered List（<shift><alt>n） |
| 16 | 按钮 | `handle_todo_list` | `ct_list_todo` | Set/Unset _To-Do List | Set/Unset the Current Paragraph/Selection as a To-Do List（<shift><alt>t） |
| 17 | 按钮 | `fmt_indent` | `ct_fmt-indent` | _Indent Paragraph | Indent the Current Paragraph（<control>greater） |
| 18 | 按钮 | `fmt_unindent` | `ct_fmt-unindent` | _Unindent Paragraph | Unindent the Current Paragraph（<control>less） |
| 19 | separator | — | — | — | 竖直分隔符 |
| 20 | 按钮 | `handle_image` | `ct_image_insert` | Insert I_mage... | Insert an Image（<shift><alt>i） |
| 21 | 按钮 | `handle_table` | `ct_table_insert` | Insert _Table... | Insert a Table（<shift><alt>h） |
| 22 | 按钮 | `handle_codebox` | `ct_codebox_insert` | Insert _CodeBox... | Insert a CodeBox（<shift><alt>d） |
| 23 | 按钮 | `handle_latex` | `ct_latex_insert` | Insert Late_x... | Insert LatexBox（<shift><alt>g） |
| 24 | 按钮 | `handle_embfile` | `ct_file_icon` | Insert _File... | Insert File（<shift><alt>e） |
| 25 | 按钮 | `handle_link` | `ct_link_handle` | Insert/Edit _Link... | Insert a Link/Edit the Underlying Link（<control>l） |
| 26 | 按钮 | `handle_anchor` | `ct_anchor_insert` | Insert _Anchor... | Insert an Anchor（<shift><alt>a） |
| 27 | separator | — | — | — | 竖直分隔符 |
| 28 | 按钮 | `fmt_clone` | `ct_fmt-txt-clone` | Format Clo_ne | Clone the Text Format Type at Cursor |
| 29 | 按钮 | `fmt_latest` | `ct_fmt-txt-latest` | Repeat _Last Format | Repeat Latest Text Format Type（F7） |
| 30 | 按钮 | `fmt_rm` | `ct_fmt-txt-clear` | _Remove Formatting | Remove the Formatting from the Selected Text（<control><shift>r） |
| 31 | 按钮 | `fmt_color_fg` | `ct_color_fg` | Text _Color Foreground | Change the Color of the Selected Text Foreground（<shift><alt>f） |
| 32 | 按钮 | `fmt_color_bg` | `ct_color_bg` | Text C_olor Background | Change the Color of the Selected Text Background（<shift><alt>b） |
| 33 | 按钮 | `fmt_bold` | `ct_fmt-txt-bold` | Toggle _Bold Property | Toggle Bold Property of the Selected Text（<control>b） |
| 34 | 按钮 | `fmt_italic` | `ct_fmt-txt-italic` | Toggle _Italic Property | Toggle Italic Property of the Selected Text（<control>i） |
| 35 | 按钮 | `fmt_underline` | `ct_fmt-txt-underline` | Toggle _Underline Property | Toggle Underline Property of the Selected Text（<control>u） |
| 36 | 按钮 | `fmt_strikethrough` | `ct_fmt-txt-strikethrough` | Toggle Stri_kethrough Property | Toggle Strikethrough Property of the Selected Text（<control>e） |
| 37 | 按钮 | `fmt_h1` | `ct_fmt-txt-h1` | Toggle h_1 Property | Toggle h1 Property of the Selected Text（<control>1） |
| 38 | 按钮 | `fmt_h2` | `ct_fmt-txt-h2` | Toggle h_2 Property | Toggle h2 Property of the Selected Text（<control>2） |
| 39 | 按钮 | `fmt_h3` | `ct_fmt-txt-h3` | Toggle h_3 Property | Toggle h3 Property of the Selected Text（<control>3） |
| 40 | 按钮 | `fmt_small` | `ct_fmt-txt-small` | Toggle _Small Property | Toggle Small Property of the Selected Text（<control>7） |
| 41 | 按钮 | `fmt_subscript` | `ct_fmt-txt-subscript` | Toggle Su_bscript Property | Toggle Subscript Property of the Selected Text（<control>8） |
| 42 | 按钮 | `fmt_superscript` | `ct_fmt-txt-superscript` | Toggle Su_perscript Property | Toggle Superscript Property of the Selected Text（<control>9） |
| 43 | 按钮 | `fmt_monospace` | `ct_fmt-txt-monospace` | Toggle _Monospace Property | Toggle Monospace Property of the Selected Text（<control>m） |

## 2. 工具栏定制入口

| 项 | 说明 | 证据 |
| --- | --- | --- |
| 首选项 > Toolbar 页 | 工具栏元素增删/排序（`build_tab_toolbar`） | `src/ct/ct_pref_dlg_toolbar.cc:27` |
| View > Increase/Decrease Toolbar Icons Size | 工具栏图标放大/缩小 | 动作 `toolbar_icons_size_p` / `toolbar_icons_size_m`，`ct_menu_actions.cc:439-442` |
| 配置键 `toolbar_ui_list` | 逗号分隔元素；`separator` 分隔符；`toolbar_split` 工具栏分段；`*` 最近文档按钮 | `ct_const.h:160,216,260`；`ct_menu_ui.cc:29-108` |
| 工具栏 tooltip 开关 | 配置 `toolbarTooltips`；关闭时 tooltip 为空 | `ct_menu_ui.cc:48-50` |

## 3. 备注

- 工具栏按钮图标取自动作注册表 `image` 字段（图标名 → SVG 文件名见 `icons.md`）；无图标时回退为标签按钮。
- 最近文档下拉最多列 10 条；条目含“从列表移除”子菜单（`ct_menu.cc:731-776`）。
- GTK3 路径工具栏由 `GtkToolbar` + `GtkToolButton`/`GtkMenuToolButton` 构建（`ct_menu.cc:664-681`）；GTK4 路径为水平 `GtkBox` 按钮组（`ct_menu.cc:32-166`），元素清单同源。
