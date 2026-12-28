# 对话框 / 首选项清单（上游 CherryTree 1.7.4 冻结）

> 证据等级：[S] 上游源码。本文件只做对话框目录与用途索引；首选项各页控件/配置键的详细映射见 [`prefs-dialog.md`](../prefs-dialog.md)。

## 1. 首选项对话框（Preferences）

对话框标题 `Preferences`，12 个 notebook 页面（左排标签），构建顺序见 `src/ct/ct_pref_dlg.cc:79-91`。

| # | 页面标签 | 构建器 | 来源文件:行 |
| --- | --- | --- | --- |
| 1 | Text and Code | `build_tab_text_n_code` | `ct_pref_dlg_text_n_code.cc:27` |
| 2 | Rich Text | `build_tab_rich_text` | `ct_pref_dlg_rich_text.cc:30` |
| 3 | Format | `build_tab_format` | `ct_pref_dlg_rich_text.cc:356` |
| 4 | Plain Text and Code | `build_tab_plain_text_n_code` | `ct_pref_dlg_plain_text_n_code.cc:27` |
| 5 | Special Characters | `build_tab_special_characters` | `ct_pref_dlg_special_chars.cc:27` |
| 6 | Tree Explorer | `build_tab_tree` | `ct_pref_dlg_tree.cc:27` |
| 7 | Theme | `build_tab_theme` | `ct_pref_dlg_theme.cc:28` |
| 8 | Interface | `build_tab_interface` | `ct_pref_dlg.cc:117` |
| 9 | Links | `build_tab_links` | `ct_pref_dlg.cc:609` |
| 10 | Toolbar | `build_tab_toolbar` | `ct_pref_dlg_toolbar.cc:27` |
| 11 | Keyboard Shortcuts | `build_tab_kb_shortcuts` | `ct_pref_dlg_kb_shortcuts.cc:55` |
| 12 | Miscellaneous | `build_tab_misc` | `ct_pref_dlg_misc.cc:27` |

## 2. 文档 / 对象编辑对话框

| 对话框 | 动作函数 | 标题 | 来源文件:行 | 用途 |
| --- | --- | --- | --- | --- |
| Start dialog | `start_dialog` | Start in CherryTree | `ct_dialogs.cc:102` | 启动时新建/打开文档入口（文件选择） |
| Bookmarks manager | `bookmarks_handle_dialog` | Handle the Bookmarks List | `ct_dialogs.cc:301` | 书签列表管理（跳转/移除） |
| Storage type / protection | `choose_data_storage_dialog` | Choose Storage Type | `ct_dialogs.cc:623` | 选择文档类型（ctb/ctd/ctx/ctz）与加密口令 |
| Exit / save prompt | `exit_save_dialog` | Exit Save | `ct_dialogs.cc:1001` | 退出时保存/丢弃/取消三态询问 |
| Exec code confirm | `exec_code_confirm_dialog` | Exec Code Confirm | `ct_dialogs.cc:1053` | 执行代码前确认（语法/代码文本） |
| About | `dialog_about` | About CherryTree | `ct_dialogs.cc:1136` | 关于对话框（版本/许可证/作者） |
| Tree summary info | `summary_info_dialog` | Tree Summary Information | `ct_dialogs.cc:1245` | 节点/字符/图片/表格/代码框等统计汇总 |
| Find / Replace | `dialog_search` | Find / Replace | `ct_dialogs_find.cc:91` | 节点内/多节点查找替换主对话框 |
| No matches | `no_matches_dialog` | No Matches | `ct_dialogs_find.cc:806` | 查找无结果提示 |
| Match list | `match_dialog` | All Matches | `ct_dialogs_find.cc:1004` | 全部命中列表对话框 |
| Iterated find | `iterated_find_dialog` | Find Again | `ct_dialogs_find.cc:1252` | 上一个/下一个命中迭代对话框 |
| Choose item | `choose_item_dialog` | Choose Item | `ct_dialogs_gen_purp.cc:142` | 通用条目/颜色/节点选择列表 |
| Text entry (anchor/name) | `img_n_entry_dialog` | Entry | `ct_dialogs_gen_purp.cc:261` | 锚点名/短文本输入（带图标） |
| Date select | `date_select_dialog` | Date Select | `ct_dialogs_gen_purp.cc:317` | 日期选择（节点日期层级） |
| Color pick | `colour_pick_dialog` | Color Picker | `ct_dialogs_gen_purp.cc:397` | 前景/背景/边框颜色选择 |
| Question | `question_dialog` | Question | `ct_dialogs_gen_purp.cc:643` | 是/否询问 |
| Info | `info_dialog` | Information | `ct_dialogs_gen_purp.cc:669` | 信息提示 |
| Warning | `warning_dialog` | Warning | `ct_dialogs_gen_purp.cc:688` | 警告提示 |
| Error | `error_dialog` | Error | `ct_dialogs_gen_purp.cc:707` | 错误提示 |
| File select | `file_select_dialog` | Open File | `ct_dialogs_gen_purp.cc:726` | 打开文件（含过滤器/记住最近） |
| Folder select | `folder_select_dialog` | Open Folder | `ct_dialogs_gen_purp.cc:782` | 打开文件夹 |
| File save as | `file_save_as_dialog` | Save As | `ct_dialogs_gen_purp.cc:816` | 文件另存为（覆盖确认） |
| Folder save as | `folder_save_as_dialog` | Save Folder As | `ct_dialogs_gen_purp.cc:873` | 文件夹另存为 |
| Link edit | `link_handle_dialog` | Link | `ct_dialogs_link.cc:55` | 插入/编辑链接（网页/节点/文件/书签） |
| Quick node selection | `dialog_selnode` | Quick Node Selection | `ct_dialogs_sel_node.cc:57` | 命令式快速跳转节点 |
| Node properties | `node_prop_dialog` | Node Properties | `ct_dialogs_tree.cc:69` | 节点名/图标/语法/只读/标签/锚点等属性 |
| Choose node | `choose_node_dialog` | Choose Node | `ct_dialogs_tree.cc:671` | 从树中选择目标节点 |
| Export selection | `selnode_selnodeandsub_alltree_dialog` | Export Selection | `ct_dialogs_tree.cc:789` | 导出范围选择（含子节点/子文件夹/单文件等） |
| Command palette | `dialog_palette` | Command Palette | `ct_dialogs_cmd_palette.cc:30` | 命令面板搜索执行 |
| Latex edit | `latex_handle_dialog` | LatexBox | `ct_dialogs_anch_widg.cc:29` | 插入/编辑 LaTeX 公式框 |
| Image edit | `image_handle_dialog` | Image | `ct_dialogs_anch_widg.cc:242` | 插入/编辑图片（缩放/链接/保存 PNG） |
| CodeBox edit | `codeboxhandle_dialog` | CodeBox | `ct_dialogs_anch_widg.cc:406` | 插入/编辑代码框（语法/宽度高度/字号） |
| Table edit | `table_handle_dialog` | Table | `ct_dialogs_anch_widg.cc:589` | 插入/编辑表格（行列/表头/浅色表） |

## 3. 消息与通用对话框备注

- `question_dialog` / `info_dialog` / `warning_dialog` / `error_dialog` 为模态基础消息框，父窗口传入 `Gtk::Window&`（`ct_dialogs_gen_purp.cc:643-725`）。
- 文件/文件夹选择对话框支持过滤器（`CtFileSelectArgs.filter_name/filter_pattern/filter_mime`）与覆盖确认（`ct_dialogs_gen_purp.cc:186-215`）。
- 导出范围对话框 `selnode_selnodeandsub_alltree_dialog` 含：是否含子节点、是否含子文件夹、节点名是否入页、是否单文件、排除节点等勾选项（`ct_dialogs_tree.cc:789`）。

## 4. 条件 / 平台相关对话框入口

| 动作 | 条件 | 证据 |
| --- | --- | --- |
| 终端面板相关（显示/焦点切换） | `HAVE_VTE` | `ct_menu_actions.cc:421-425` |
| VIM 模式开关 | GtkSourceView ≥ 5.4 | `ct_menu_actions.cc:307-310` |
