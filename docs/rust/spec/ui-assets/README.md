# P0.2 上游设计资产冻结（ui-assets）

> 任务 **P0.2「上游 CherryTree v1.7.4 设计资产提取与冻结」**。基线：`out/oracle-src`（上游 master @ `1d4923ea0997987979b201077e1e514940441ac6`，版本 1.7.4，见 [`../../oracle.md`](../../oracle.md)）。本目录只入库文本/索引，不复制二进制或 >1MB 文件。

## 1. 证据等级

| 等级 | 含义 | 本任务取证方式 |
| --- | --- | --- |
| `[S]` | 上游源码 / 资源（`out/oracle-src`） | 解析源码与资源文件，记录行号与 SHA-256 台账 |
| `[H]` | 本仓库计划 / 规格文档 | 引用 `docs/rust/` 下既有规格，不重复展开 |
| `[O]` | oracle 运行期观察 | 本任务未做运行期取证；动作行为/控件状态以源码为准，运行期留待后续任务核对 |

## 2. 提取方法（可复现）

1. 解析 `ct_menu_actions.cc` 动作注册表：分类 / id / 图标 / 标签 msgid / 内置快捷键 / tooltip / 源码行号，产出机器可读的 `actions.json` 与各 Markdown 表。
2. 解析 `ct_menu_ui.cc` 中 `R"MARKUP(...)"` 块：菜单栏与 7 组 XML 弹出菜单；工具栏元素清单取自 `ct_const.h` 默认向量；代码装配的 Link/Codebox/TableCell/Node 弹出菜单按 `ct_menu.cc:801-888` 逐条列出。
3. 解析 `po/cherrytree.pot` 与 33 个 `po/*.po`：条目数 / 未译 / fuzzy / 复数 / 上下文；`zh_CN.po` 全量 msgid→msgstr 入 `actions.json`。
4. 盘点 `icons/`、`styles/`、`data/` 资源路径、数量与用途；关键上游文件计算 SHA-256 写入 §4 台账。
5. 生成器为只读解析，不修改上游、不引入依赖；上游文件未改动时台账哈希保持不变。

> 解析脚本运行于本仓库之外的 agent 工作区，不入库；复刻口径见各文件“口径/来源”小节与 §4 台账。

## 3. 资产文件索引

| 文件 | 内容 | 主要证据 |
| --- | --- | --- |
| `menus.md` | 完整菜单栏树 + 11 组弹出菜单 + 动态填充子菜单 + 条件动作 | `ct_menu_ui.cc`、`ct_menu_actions.cc`、`ct_menu.cc` |
| `toolbars.md` | 默认工具栏布局、按钮图标/标签/tooltip、定制入口 | `ct_const.h:261-270`、`ct_menu_ui.cc`、`ct_pref_dlg_toolbar.cc` |
| `shortcuts.md` | 全量快捷键表（108 项有内置绑定）+ 无绑定动作清单 + 记法说明 | `ct_menu_actions.cc`、`ct_config.h:285` |
| `dialogs.md` | 首选项 12 页 + 33 个文档/对象/通用对话框目录与用途 | `ct_pref_dlg.cc:79-91`、`ct_dialogs*.cc` |
| `themes-css.md` | 树配色 token、12 个语法方案、动态 CSS 部件类、字体默认值、HTML 导出 CSS | `ct_const.h`、`ct_config.h:116-119`、`ct_main_win.cc:867-920`、`styles/*.xml`、`data/styles4.css` |
| `icons.md` | 372 内置图标清单、动作图标对照、节点樱桃图标、Breeze 备选集、未解析项 | `icons.gresource.xml`、`ct_const.h:49-59,587-598` |
| `i18n.md` | 语言清单、po 覆盖统计、zh_CN 动作标签译文索引、工具链 | `ct_const.h:273-276`、`ct_pref_dlg.cc:39-72`、`po/` |
| `actions.json` | 机器可读动作注册表（264 条）+ po 统计 + zh_CN 全量条目；供 P0.3 parity matrix 消费 | `ct_menu_actions.cc`、`po/` |

## 4. 上游源文件哈希台账

> SHA-256 全值；行号为基线快照行数。若上游文件变更，需重算并更新本表。

| 源文件 | 行数 | SHA-256 | 喂给 |
| --- | --- | --- | --- |
| `src/ct/ct_menu.cc` | 1103 | `57dccec2b45336a85f1da4a0af5ae82b570bfde931029bd9519eb737226a7b45` | 主菜单/弹出菜单装配、动态子菜单、最近文档、Bookmarks 填充 |
| `src/ct/ct_menu.h` | 203 | `61ca273ef59c175ace52d6c9da6f693ebb81df65045c6094515549675e43be63` | 菜单/动作声明与 UI 字符串接口 |
| `src/ct/ct_menu_ui.cc` | 628 | `5dfc4bbb44f747ec507696c2d2ec881684279e3a5b1a1e0c9c92a1c853c87a32` | 菜单栏/工具栏/弹出菜单 GtkBuilder XML（R"MARKUP" 块） |
| `src/ct/ct_menu_actions.cc` | 618 | `a5ad7038229ef263ba41eadafd0186c8fb9f879991a2d213b648ededddb308ba` | 动作注册表（id/分类/图标/标签/内置快捷键/tooltip） |
| `src/ct/ct_const.h` | 709 | `bb0eb05efc04da3613b5a6d52ad11e36898894fd2f39caa9e24663287dfec919` | 默认工具栏、语言清单、配色/字体/节点樱桃图标等常量 |
| `src/ct/ct_config.h` | 360 | `9e9b89d5fafb2ada8ceaec56a6eae1a1e1375cc2490eeb5cb368ad6153aabc7f` | 字体/语法方案/工具栏/快捷键等配置默认值 |
| `src/ct/ct_pref_dlg.cc` | 783 | `7e7a22c67ce8f7170b2f47ee716ad4ac64d22777834edfbb78bd969cb73c3554` | 首选项对话框 12 页骨架与语言下拉 |
| `src/ct/ct_pref_dlg_theme.cc` | 566 | `12c9eac7d60cbf216a017ecc17a51bd9010416fee24bb5bab795ed16061a2b81` | Theme 页：树配色/方案/图标主题/用户样式 |
| `src/ct/ct_pref_dlg_toolbar.cc` | 300 | `5cba76d4513fd3d1922db22c809196e4f600b455aa0556fed2c50353e41ab023` | Toolbar 页：工具栏元素定制 |
| `src/ct/ct_pref_dlg_kb_shortcuts.cc` | 394 | `d86afb4702305885954e4f6d07f77c64ee29282ee8874176417549ff33bbad68` | Keyboard Shortcuts 页：快捷键查看/编辑 |
| `src/ct/ct_dialogs.cc` | 1320 | `26d1ff5325e9e2f389e2ed83a918bdb9304a9e951dfcbf3ba0cb7b6a8c62ee99` | 启动/书签/存储类型/退出/执行确认/关于/汇总对话框 |
| `src/ct/ct_dialogs_find.cc` | 1354 | `2717a457238994d03944e49f6aab180c67019c09b0eb35abe7a81450471d5be5` | 查找/替换/命中列表/迭代对话框 |
| `src/ct/ct_dialogs_gen_purp.cc` | 903 | `9a9d88bd75d3972fbf1447933be19556f074969b00ef207fae11d0371b890537` | 条目/日期/颜色/消息/文件/文件夹通用对话框 |
| `src/ct/ct_dialogs_link.cc` | 693 | `7325eea5ef39ccc48a8f17cb471e9a00b65c86e588db9bd67acb40401d794183` | 链接编辑对话框 |
| `src/ct/ct_dialogs_sel_node.cc` | 432 | `66bc9d25e9c4d395713a91b01cc8059d114986d1618f547ae936f274ce5257f4` | 快速节点选择对话框 |
| `src/ct/ct_dialogs_tree.cc` | 1017 | `520a191b4ec821a4aca6fc5f67322bf4f3644c95f9759a255e0e48f937d7f12a` | 节点属性/选节点/导出范围对话框 |
| `src/ct/ct_dialogs_cmd_palette.cc` | 255 | `c257ee5776f8d0e3de2b7eaf8654896b4bb38b37569f25e11d1edd6e0a9c0d11` | 命令面板对话框 |
| `src/ct/ct_dialogs_anch_widg.cc` | 927 | `710d5fc4b0d065f2769d17322aa7ead874157cf603c3c7af065f08ccfc99929b` | LaTeX/图片/代码框/表格编辑对话框 |
| `data/styles4.css` | 256 | `c51b7d57261816132e6007a98050a60c6cb60cdc6ffb59f426a90d13e2720fb4` | HTML 导出样式表 |
| `data/user-style.xml` | 11 | `9453a9c426abec511e20438f13a07913c7202a08d2e4587a2a077934c824b7a8` | 用户 style scheme 骨架 |
| `data/script3.js` | 99 | `b4e14caaff39b79f28aa67758fbfe9777d6ce07a9b19ad0f59cd8366f2086ad3` | HTML 导出目录折叠脚本 |
| `icons.gresource.xml` | 1 | `0355b9ae94adf9a3aaa417a69be250c2600fe6d20fc01d73a2975b5c5a892311` | 内置图标 gresource 清单（前缀 /icons） |
| `po/cherrytree.pot` | 3219 | `eb81ab192447b5fa3438823a838b92c9a09385b772db17409c166fd6ab3fe84d` | 翻译模板 |
| `po/zh_CN.po` | 3280 | `22d23f6ce3b94e46994db6fd6835ed0789c5f869b805befb713c56e686feef00` | 简体中文目录（动作标签译文索引来源） |

## 5. 冻结统计快照

| 指标 | 值 |
| --- | --- |
| 注册表动作条目 | 264（唯一 id 263；`menubar_in_titlebar` 为配置双变体） |
| 有内置快捷键动作 | 108 |
| 菜单栏顶层菜单 | 10（File / Edit / Insert / Format / Tools / Tree / Search / View / Bookmarks / Help） |
| XML 弹出菜单块 | 7（Text / Code / Image / Latex / Anchor / EmbFile / Terminal） |
| 代码装配弹出菜单 | 4（Link / Codebox / TableCell / Node） |
| 首选项页面 | 12 |
| 对话框目录条目 | 33 |
| 语法高亮方案 | 12 |
| 内置 SVG 图标 | 372（gresource 条目 372） |
| po 目录 | 33（.po + .mo）；POT msgid 1037 |

## 6. 关联规格

- 数据模型契约：[`../core-model.md`](../core-model.md)；旧 schema 兼容：[`../ctb-schema.md`](../ctb-schema.md)
- 首选项控件/键映射：[`../prefs-dialog.md`](../prefs-dialog.md)；UI 骨架：[`../ui-shell.md`](../ui-shell.md)
- i18n Rust 契约：[`../i18n.md`](../i18n.md)
- 本任务执行记录与缺口：[`../../reports/P0.2.md`](../../reports/P0.2.md)
