# UI Parity Matrix（P0.3）

> 任务：P0.3「UI parity matrix 与依赖/风险审计」
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4，2026-12-24），源码快照 `out/oracle-src/`
> Rust 基线：`reimpl`（本审计只读；未改业务代码 / status / decisions / 已有报告，未提交 / 推送 / 写飞书）
> 审计日期：2026-12-28
> 配套报告：[`docs/rust/reports/P0.3.md`](../reports/P0.3.md)

## 0. 状态口径（严格四态，禁止把 placeholder 标 implemented）

| 状态 | 判定口径 |
| --- | --- |
| `implemented` | 真实 GPUI 部件已装配进当前 shell（`crates/ct-ui/src/app.rs` 挂载真实 Entity/View），且在当前构建中可见或可交互；证据落到具体模块/视图。 |
| `logic-only` | 纯逻辑模型 / 控制器 / 服务 / 规则已落地并通过 headless 单测，但 shell 中**无对应 GPUI 部件**、无事件接线、无动作派发；适配器/接口已留位。 |
| `missing` | 仓库内不存在对应实现代码（上游功能无任何 Rust 侧落点）。 |
| `blocked` | 依赖、审批或环境阻塞；现有代码为降级占位；解锁条件（A0 审批 / 联网拉取 / 上游 API 补齐）在备注中写明。 |

> 判定边界：
> - 注册表数据（命令 id / 标签 / 快捷键 / 描述 / 图标名）属于 `logic-only`：它不是菜单、不是按钮、不可点击。
> - headless 编辑器服务（字符格式、表格、代码框、列表、对象、剪贴板、事务、查找会话）属于 `logic-only`：未挂接 GPUI 视图前不构成可用编辑界面。
> - 截图、二进制、产物不在仓库；视觉逐项像素对照留待 M8/M12 固定尺寸截图场景（P0.1 未完成）。

## 1. 主窗 / 窗口生命周期

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 1.1 | GPUI 主窗口启动、居中、窗口标题、show/focus | `implemented` | `crates/ct-ui/src/main.rs`（`Application::new().run(...)`）；`crates/ct-ui/src/app.rs`（`WindowOptions::default()`、`cx.open_window`）；上游 `out/oracle-src/src/ct/ct_main_win.cc` | M8 | 窗口标题取自当前节点层级标题（`app.rs:255 header_title`） |
| 1.2 | 几何状态持久化（位置/尺寸、最大化/全屏恢复） | `missing` | 无窗口几何写回代码；`crates/ct-ui/src/config.rs` 仅存 `UiConfig` 可见性/主题色；上游 `ct_config.cc` 存窗口尺寸/位置 | M8 | 上游 `config.cfg` 对应键待 P0.4 冻结 |
| 1.3 | 启动时加载文档（命令行文件 / 环境变量） | `logic-only` | `main.rs`：从 `CT_FILE` 环境变量/参数取路径并 `load`；无应用内打开流程；上游 `ct_app.cc`、`ct_main_win.cc` `file_open` | M8 | 应用内打开见 1.5 |
| 1.4 | 新实例（New Instance，多进程/多窗口） | `logic-only` | 命令 `ct_new_inst` 在注册表 `commands.rs`（File 类）；无窗口创建派发；上游 `ct_actions_file.cc:59 emit_app_new_instance` | M8 | 多窗口/secondary session 模型未建 |
| 1.5 | 应用内打开文件 / 打开文件夹 | `logic-only` | 命令 `ct_open_file` / `ct_open_folder` 在注册表；`import_export.rs` 不承载文件选择；无 GPUI 打开对话框；上游 `ct_actions_file.cc:143-166` | M11 | 文件选择器依赖 `rfd`（见 §23），当前 blocked |
| 1.6 | 保存 / 另存为 / Save and Vacuum | `logic-only` | 命令 `ct_save` / `ct_save_as` / `ct_vacuum` 在注册表；存储写路径在 `crates/ct-storage/src/{ctb,ctd,crypt,multifile}/write*.rs`；shell 未接保存动作派发；上游 `ct_actions_file.cc:44-140` | M8 | 保存对话框/覆盖确认见 §14、§15 |
| 1.7 | 最近文档菜单（Recent Documents） | `missing` | 无最近文档模型；`config_keys.rs` 仅登记 `rememberRecentDocs` 等键；上游 `ct_config.h`、`ct_actions_file.cc` | M8 | 需新建 recent-doc 持久化与菜单装配 |
| 1.8 | 退出 / 隐藏窗口（Quit / Exit CherryTree） | `logic-only` | 命令 `quit_app` / `exit_app` 在注册表；无窗口关闭/进程退出派发；上游 `ct_actions_file.cc:169-176` | M8 | 未保存变更确认对话框见 §14 |
| 1.9 | 关闭节点 / 关闭文档（单窗口内切换） | `missing` | 无 close-document 状态；上游 `ct_main_win.cc` 节点切换链路 | M9 | — |
| 1.10 | 窗口置顶开关（Always On Top） | `logic-only` | 命令 `toggle_always_on_top` 在注册表（View 类）；窗口无置顶属性；上游 `ct_config.h` | M8 | GPUI 窗口置顶 API 待联网核验 |
| 1.11 | 菜单栏并入标题栏（menubar in titlebar，GTK 开关） | `logic-only` | 命令 `menubar_in_titlebar` 启用/停用在注册表；无窗口装饰装配；上游 `ct_pref_dlg_misc.cc`、`ct_main_win.cc` | M12 | GPUI 窗口装饰能力待核验 |
| 1.12 | 全屏切换（Full Screen） | `logic-only` | 命令 `toggle_fullscreen` 在注册表；无全屏派发；上游 View 类动作 | M8 | — |
| 1.13 | 启动冒烟：无参启动行为对齐上游（GUI vs 退出码） | `blocked` | KD-CLI-03：当前无参退出 2；CLI 入口在 `crates/ct-cli`；GUI 壳未与 CLI 合并；上游 `ct_app.cc` | M8 | 解锁：M8 主窗口装配后接 CLI 启动分流 |

## 2. 菜单栏

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 2.1 | 真实可点击菜单栏（File/Edit/Insert/Format/Tools/Tree/Search/View/Bookmarks/Help） | `missing` | `app.rs:478` 渲染占位文本 `"Menu bar (T4.1 shell placeholder)"`；菜单树来自 `out/oracle-src/src/ct/ct_menu_ui.cc` MARKUP（10 个一级菜单、30 个子菜单/分组） | M8 | 注册表数据见 2.2，不等于菜单部件 |
| 2.2 | 命令注册表（id/类别/上下文/标签/快捷键/描述/图标名/可编辑位） | `logic-only` | `crates/ct-ui/src/commands.rs`：153 条内置命令（10 类），`CommandRegistry::lookup_binding` / `by_category` / `by_id`；上游 `ct_menu_actions.cc` 234 条真实动作（另 30 条菜单/分组桩） | M8 | 覆盖率 153/234；缺 81 条清单见报告 §2.3 |
| 2.3 | 菜单状态/敏感度按可编辑性与上下文置灰 | `logic-only` | `crates/ct-ui/src/readonly.rs`：`action_class` / `allows` 判定命令上下文；注册表 `ActionContext`；上游 `ct_main_win.cc` 菜单 `_validate_*` 链 | M8 | 无 GPUI 菜单部件消费这些判定 |
| 2.4 | 子菜单、分隔线、菜单项勾选态 | `missing` | 无菜单模型；MARKUP 层级未解析；上游 `ct_menu_ui.cc` | M8 | — |
| 2.5 | 书签顶级菜单（Add/Remove Bookmarks、Bookmarks 对话框） | `logic-only` | `bookmarks.rs` 书签集合模型；命令 `node_bookmark` / `node_unbookmark` 在注册表；`handle_bookmarks`（Bookmarks 对话框）未入注册表；上游 `ct_actions_tree.cc` | M8 | 书签对话框见 §14 |
| 2.6 | 最近文档子菜单 | `missing` | 见 1.7 | M8 | — |
| 2.7 | 帮助菜单（Check Newer Version / Website / Source Code / Report Bug / Donate / Online Manual / About / Open Preferences Folder） | `logic-only` | Help 类命令 8 条全部在注册表；无链接派发与关于对话框装配；上游 `ct_menu_actions.cc:521-536` | M8 | 外部链接派发见 9.6；关于对话框见 14.1 |

## 3. 工具栏

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 3.1 | 真实工具栏（按钮组、图标、tooltip、置灰态） | `missing` | `app.rs:483` 渲染占位文本 `"Toolbar (T4.1 shell placeholder)"`；上游默认工具组 `out/oracle-src/src/ct/ct_const.h` `TOOLBAR_VEC_DEFAULT` | M8 | — |
| 3.2 | 工具栏可定制（拖拽增删按钮、显示/隐藏工具组） | `missing` | 无工具栏模型；上游 `ct_config.cc` `toolbarUiList`、`ct_pref_dlg` Toolbar 页 | M12 | 首选项 Toolbar 页描述符见 §13 |
| 3.3 | 工具栏图标大小增减 | `logic-only` | 命令 `toolbar_icons_size_p` / `toolbar_icons_size_m` 未入注册表（View 类，缺 9 条 View 之一）；上游 `ct_config.h` 图标尺寸键 | M12 | — |
| 3.4 | 工具栏 tooltip / 图标与主题明暗变体 | `missing` | 图标资产缺口见 §20；无 tooltip 部件；上游 `ct_main_win.cc` | M12 | — |

## 4. 状态栏

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 4.1 | 状态栏可见性开关 | `logic-only` | `shell_state.rs` `StatusbarSlot`；`config.rs` `statusbar_visible`；命令 `toggle_show_statusbar` 在注册表；上游 `ct_config.cc` `statusbarVisible` | M8 | 无 GPUI 状态栏部件消费可见性 |
| 4.2 | 状态栏信息文本（节点类型/标签/拼写语言/字数/创建时间/修改时间/子节点数） | `implemented` | `statusbar.rs`：`node_info_text` 聚合类型、tags、spell、word count、created/modified、direct/descendant 子节点；`app.rs:247 statusbar_text` 装配为单行文本；上游 `ct_main_win.cc:1618-1672` | M8 | 字数统计为空白分词（`count_words`），上游细粒度分词延后；非选中节点文案与上游对齐 |
| 4.3 | 状态栏光标行列位置（r, c） | `implemented` | `statusbar.rs` `StatusbarModel::update_cursor`；T9.5 `doc_session.rs`/`app.rs` 经 `EditablePane::on_selection_changed` 投影 0-based `CursorPos`（表格单元格 None）；上游 `ct_text_view.cc` 光标回调 | M8 | M9 闭环：键入/选区后光标行列实时更新（e2e 取证） |
| 4.4 | 头部标记（只读 / 书签 / 排除搜索）图标 | `logic-only` | `app.rs:239 header_markers`；`statusbar.rs` 标记模型；当前以中文前缀文本呈现（`app.rs:443-451`），未渲染标记图标；上游节点位域 `ct_const.h` | M8 | 标记图标映射见 §20 |
| 4.5 | 节点名头部（Node Name Header，最近访问节点横向栏） | `missing` | 无头部栏部件；命令 `more_visit_nnh` / `less_visit_nnh` 未入注册表；上游 `ct_main_win.cc` `nnh` 容器 | M8 | 最近访问记录模型未建 |
| 4.6 | 状态栏消息提示（错误/信息/确认） | `logic-only` | `navigation.rs` `OpenerOutcome` 映射为信息/错误文本；`app.rs` 状态栏消息槽；上游 `ct_dialogs_gen_purp.cc` 消息对话框链路 | M8 | 阻塞式消息框见 §14 |

## 5. 树侧栏

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 5.1 | 树模型投影（虚拟列表、行高、滚动） | `implemented` | `tree/view.rs`：`TreeView` uniform_list 渲染；`tree/model.rs` `data_holder`；`tests/tree_perf.rs` 万节点合成树；上游 `ct_treestore.cc` | M9 | 万节点滚动性能基线待 M6 基准复核 |
| 5.2 | 单击选中 / 定位到节点（reveal + select） | `implemented` | `tree/view.rs` 行 `on_click` → `activate_row`；`navigation.rs` 内部节点 reveal 决策；上游 `ct_main_win_events.cc` | M9 | — |
| 5.3 | 展开 / 折叠（箭头点击与节点点击） | `implemented` | `tree/view.rs` 箭头独立热区 + Left/Right 展开折叠 + `TreeView::toggle_expand`；`tree/model.rs` 展开集；T9.2 测试；上游 `ct_treestore.cc` 树态 | M9 | 鼠标点箭头受 KD-ENV-04 限制 NOT VERIFIED；键盘/handler 已测 |
| 5.4 | 键盘导航（↑↓←→、Home/End、Enter、修饰键） | `implemented` | `tree/view.rs` `on_key_down`：↑↓←→/Home/End/Enter/F2 键位映射；T9.2 `tree_interactions` 单测；T9.5 焦点链 `toggle_focus_tree_text`；上游 `ct_main_win_events.cc` 键盘链 | M9 | Xvfb 无鼠标下树焦点按键直入受限（KD-ENV-04）；handler 单测覆盖 |
| 5.5 | 多选（光标/锚点/选中集/选中根） | `implemented` | `tree/selection.rs` 四概念 + `tree/view.rs` 行点击/Ctrl/Shift 多选回调；T9.2 测试；上游 `MULTI_NODE_EDITOR.md` Selection Flow | M9 | 真实鼠标修饰键点选受 KD-ENV-04 限制 NOT VERIFIED；选择模型单测通过 |
| 5.6 | 拖拽重排（drop 位置 Before/After/Into、环检测、跨父校验） | `implemented` | `tree/view.rs` GPUI `on_drag`/`on_drag_move`/`on_drop` 落点三分位 + `tree/dnd.rs` + `tree/ops.rs` `TreeOp::Drop`（环/跨父整批拒绝）；T9.2 测试；上游 `ct_main_win_events.cc:705-760` | M9 | 鼠标拖拽手势在 Xvfb 记 NOT VERIFIED（KD-ENV-04）；drop 落点解析/写回单测通过 |
| 5.7 | 树图标（主图标 + 辅助图标 8 组合） | `implemented` | `tree/icons.rs` 主/辅图标映射 + `tree/view.rs` 行内主/辅图标渲染（书签/只读辅助位）；`tree_model`/`tree_interactions` 测试；上游 `ct_treestore.cc:1166-1365` | M9 | 明暗主题变体缺口见 §20；SVG 着色继承见 KD-M8-03 |
| 5.8 | 树线（父→子连接线）显隐 | `logic-only` | 命令 `toggle_show_treelines` 在注册表；配置键 `treeLinesVisible`；视图未画线；上游 `ct_config.cc` | M12 | — |
| 5.9 | 树右侧布局 / 长名换行 / 会话展开状态恢复 | `missing` | 无对应视图配置；上游 `ct_config.h` 布局/换行/恢复键 | M12 | — |
| 5.10 | 节点操作：新增/子节点/重命名/删除/共享节点/重复/日期节点/上移下移改父/排序/继承语法 | `implemented` | `tree/ops.rs` `apply_tree_op`（AddChild/AddSibling/Rename/Delete/MoveUp/MoveDown/Indent/Outdent/Drop/ToggleBookmark）+ T9.5 `ShellApp` `TreeAction` 执行器写回/脏标记/错误提示；T9.2/T9.5 测试；上游 `ct_actions_tree.cc` | M9 | F2 内联重命名/树删除键盘入口在 Xvfb 受限（RESTRICTED，见 KD-T9.5-01/03）；节点属性对话框与右键菜单归 M11；仍缺 8 条树动作 |
| 5.11 | 树提示（tooltip 节点名/路径） | `missing` | 无 tooltip 部件；上游 `ct_treestore.cc` | M12 | — |
| 5.12 | 自定义节点图标（cherry_* 配色 + 用户图标） | `missing` | 图标映射仅覆盖内置类型；自定义 `custom_icon_id` 未消费；上游 `ct_const.h:285-420` `_NODE_CUSTOM_ICONS` | M10 | — |

## 6. 编辑区 / 富文本

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 6.1 | 只读富文本渲染（段落/标题/粗斜下划线删除线/等宽/上下标/字号/前后景色/背景/链接） | `implemented` | `crates/ct-editor/src/render/builder.rs` + `style_map.rs` + `model.rs`；`readonly.rs` `ReadonlyPane` viewer 策略；`app.rs:159` 挂载；上游 `ct_text_view.cc`、`ct_const.h` | M9 | gpui-rich 0.1.0-pre.3 viewer 策略；中文渲染见 spike `gpui-linux.md` |
| 6.2 | 可编辑 GPUI 视图（光标、选区、输入规则、鼠标拖拽选择） | `implemented` | `ct-editor/src/render/editable.rs` `EditablePane`（gpui-rich `InteractionPolicy::editable()` 门控）+ `app.rs` 可编辑/只读双面板；T9.3 `editable_pane`/T9.5 e2e（键入 PERSIST9、Home/Shift+End、Ctrl+B、Ctrl+Z/Y、保存重开）；上游 `ct_text_view.cc` | M9 | Left/Right 范围选区与 Shift+Alt 和弦受限（KD-T9.5-04）；真实 IME/系统剪贴板沿用 B7/B2 |
| 6.3 | 文档桥（core ↔ gpui-rich 双向映射） | `implemented` | `ct-editor/src/bridge.rs` `core_to_rich`/`rich_to_core` 由 `EditablePane::show_node` 与 `on_content_changed` 真实调用；e2e 保存重开持久化；上游 `MULTI_NODE_EDITOR.md` | M9 | 大文档增量同步策略沿用既有桥接实现 |
| 6.4 | 事务与撤销重做（用户动作分组、dirty 标记） | `implemented` | gpui-rich 内建事务历史经 `EditablePane::undo/redo` 接线 Ctrl+Z/Y（`install_editor_keybindings`）；e2e Undo/Redo 取证；`txn.rs` 历史保留；上游 `ct_state_machine.cc` | M9 | 跨节点全局撤销历史不做（每节点历史独立，见 KD-T9.3-05） |
| 6.5 | 字符格式全套（粗/斜/下划线/删除线/前后景色/缩放/等宽/上下标/链接） | `implemented` | T10.3 `EditablePane::{set_inline_style,clear_formatting}`（gpui-rich 原生格式命令，用户门控）+ T10.5 `rich_ops::classify_command_id` Char 分类 + T10.6 `app.rs::dispatch_char_format`/`wiring.rs` READY_IDS 接线；`tests/rich_edit.rs` 16 用例、`tests/rich_ops_wiring.rs` 14 用例；M9 e2e Ctrl+B + T10.6 e2e 文本变换落盘；上游 `ct_actions_edit.cc` | M10 | M10 闭环：粗/斜/下划线/删除线/等宽/上下标/清除格式经主窗路由至真实可编辑面板；字号/前景背景色/克隆/重复格式走状态提示（属性对话框归 M11）；按整节点非选区精确（KD-T10.6-01）；颜色/缩放未在 e2e 逐键取证 |
| 6.6 | 段落格式（对齐/缩进/换行合并） | `implemented` | T10.3 `EditablePane::{set_heading,set_text_align,indent,outdent,toggle_blockquote,insert_soft_break,split_block,insert_horizontal_rule}` + T10.5 分类 + T10.6 `app.rs::dispatch_paragraph`/READY_IDS（`fmt_h1`–`fmt_h6`/四向对齐/indent/unindent/insert_horiz_rule）；上游 `ct_actions_edit.cc` | M10 | M10 闭环：标题/对齐/缩进反缩进/引用/软换行/拆块/分隔线经主窗路由；路由与分类由 headless 用例覆盖，未在 e2e 逐键取证 |
| 6.7 | 文本输入、选区、IME 预编辑 | `implemented` | gpui-rich editable 文本输入/选区接线（`EditablePane` + `install_editor_keybindings`）；e2e ASCII 键入/Home/Shift+End 选区；`text_input.rs`/`ime.rs` headless 保留；上游 `ct_text_view.cc` | M9 | 真实 IME 预编辑/候选窗 NOT VERIFIED（B7 环境阻塞）；中文直接输入未在 Xvfb 取证 |
| 6.8 | 剪贴板（富文本 HTML/RTF/图片/文件双向、拖拽） | `blocked` | `clipboard_provider.rs` `NullProvider`（read/write 均 `BackendUnavailable`）；`clipboard.rs`；KD-CB-03、`[OBS-03]`；`arboard` 未入 `Cargo.toml`/`Cargo.lock`；上游 `ct_clipboard.cc` | M10 | 解锁：A0 审批 `arboard` 3.7.0；X11/Wayland 选区域边界在后端内处理 |
| 6.9 | 多节点分节编辑（多选节点分节显示、焦点编辑器与树游标分离） | `logic-only` | `crates/ct-ui/src/multi_node/model.rs`；`ct-editor/src/section/`；`multi_node.rs` 单测；上游 `MULTI_NODE_EDITOR.md`、`ct_main_win_multi_node_events.cc` | M9 | GPUI 分节装配未接 |
| 6.10 | 拼写检查（错误标记、右键候选、语言切换） | `blocked` | 无拼写引擎；`enable_spell_check` / `spell_check_lang` 键已登记；spike `spellcheck.md`：`zspell` 0.5.5 / `hunspell-rs` 0.4.0 离线缓存缺失；上游 `ct_actions_edit.cc:582-606`、libspelling | M10 | 解锁：联网后 A0 审批纯 Rust `zspell`；词典资源（上游 `hunspell/` 20 语言 39 文件）随包策略待批 |
| 6.11 | 大小写转换（Lower/Upper/Toggle） | `implemented` | T10.5 `rich_ops::{TextTransform,apply_text_transform}` + T10.6 `commands.rs` 补登记 `case_down`/`case_up`/`case_tggl`（Ctrl+W / Ctrl+Shift+W / Ctrl+G）+ `DocSession::transform_node_content` 写回；T10.6 e2e `persist-transform-on-disk`/`reopen-list-persist`（italic→ITALIC 落盘并重载保留）；上游 `ct_actions_edit.cc` | M10 | M10 闭环；作用域为整节点内容非选区（KD-T10.6-01）；ToggleCase 按 `str::swapcase` 语义 |
| 6.12 | 去尾空格 / 空格替换制表符 | `implemented` | `strip_trail_spaces`/`repl_tabs_spaces` 经 `rich_ops` 分类 → `Cmd` 文本变换写回；`tests/rich_ops.rs` 31 用例 + `rich_ops_wiring` 14 用例覆盖去尾空格/去尾 Tab/保留行首/Tab→空格；T10.6 e2e 取证同一文本变换写回落盘通道；上游 `ct_actions_edit.cc` | M10 | M10 闭环；`SpacesToTabs` 无上游菜单命令，仅纯函数提供（KD-T10.5-01）；整节点非选区 |

## 7. 表格

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 7.1 | 只读表格渲染（重表 grid / 轻表文本内标记、边框、表头背景、单元格背景） | `implemented` | `render/table_grid.rs` `Grid`/解析；`builder.rs:208 build_table` `TableBlock`；上游 `ct_table.cc`、`ct_table_light.cc` | 已落地（M4/M5） | gpui-rich 内置表格渲染 |
| 7.2 | 表格编辑服务（行列增删、剪切/复制/粘贴行列、排序、列宽、属性） | `implemented` | T10.2b 模型层 InsertTable/行列增删往返 + T10.3 `EditablePane::{table_insert,table_insert_row,table_delete_row,table_insert_column,table_delete_column,table_set_columns,table_merge_cells,table_split_cell,table_navigate_cell}` + T10.6 `app.rs::dispatch_table` 与命令面板入口（Add Column 无加速键）；T10.6 e2e：插表 `tables 2→3 rows 6→8 cells 12→16`、增行 `rows→9 cells 18`、增列 `cells→21 rows 9`、重开 `3/9/21` 持久化；上游 `ct_column_edit.cc`、`ct_table.cc` | M10 | M10 闭环（插表/增删行列/合并拆分/列规格命令面）；行列移动/删表/重复行无 gpui-rich 原生命令（状态提示，KD-T10.6-02）；行列剪切复制粘贴/排序/属性对话框、删列预留、格内富文本归 M11（KD-BR-05/08、KD-T10.6-02/03/04） |
| 7.3 | 单元格内编辑、Tab 跨格导航 | `implemented` | gpui-rich 表格网格可编辑（`EditablePane` 真实 `RichDocumentView`）；T10.3 `table_navigate_cell`（`NavigateTableCell`）；T10.6 e2e 光标在格内执行增行/增列并落盘（`ActiveTableContext` 生效）；上游 `ct_table_light.cc` | M10 | 格内文本键入/Tab 跨格未在 e2e 逐键取证；嵌套表不落盘（KD-T10.6-03）；格内富文本纯文本口径（KD-BR-08） |

## 8. 代码框

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 8.1 | 只读代码框渲染（等宽块、语言标签） | `implemented` | `builder.rs:176 add_code_block(language, ...)`；语言名保留；上游 `ct_codebox.cc` | 已落地（M4/M5） | 无语法高亮/行号（见 8.2-8.4） |
| 8.2 | 语法高亮（SourceView 语言规范配色） | `blocked` | 无高亮引擎；上游 8 个 `out/oracle-src/language-specs/*.lang` 未入库；`syntect` 5.x / `two-face` 未入 `Cargo.lock`；上游 `gtksourceview-4` | M10 | 解锁：联网拉取 `syntect`+`two-face` 并审批；`.lang` 规范资产迁移方案待批 |
| 8.3 | 行号槽 / 括号自动高亮 | `missing` | gpui-rich `code_line_number_gutter_pt` 槽宽开关未配置；括号高亮无实现；上游 `ct_codebox.cc:134-203` | M10 | — |
| 8.4 | 代码框编辑（进出、宽高调整、载入/保存文本文件、属性） | `implemented` | T10.3 `EditablePane::{toggle_code_block,set_code_block_language,activate_code_block_language,copy_code_block}` + T10.6 `app.rs::dispatch_codebox`（`handle_codebox` 切换代码块）；T10.4 只读渲染代码框语言标签/等宽；上游 `ct_codebox.cc`、`ct_actions_edit.cc` | M10 | M10 接线切换/代码框块进出；属性/语言选择/删除/宽高调整/载入保存文本文件归 M11 对话框（状态提示，KD-T10.6-04）；语法高亮/行号/括号高亮 blocked/missing（8.2/8.3、KD-BR-04） |
| 8.5 | 代码执行（全部/行或选区投递终端） | `missing` | 命令 `exec_code_all` / `exec_code_los` 在注册表；执行状态机未实现；上游 `ct_actions_edit.cc`、`ct_state_machine.cc` | M10 | 投递终端链路依赖 §22 |

## 9. 图片 / 锚点 / 嵌入文件

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 9.1 | 只读 PNG 内嵌图渲染（base64 data URI、alt、宽高、垂直对齐） | `implemented` | `builder.rs:128 png_asset`；`png` crate 读 IHDR；`render/model.rs` `ImagePng`；上游 `ct_image.cc:102-235` | 已落地（M4/M5） | 外链图片/图片破损占位见 9.4 |
| 9.2 | 只读锚点静态提示 | `implemented` | `builder.rs:152 ImageAnchor` 静态 Chip；`anchor_label` 三态；上游 `ct_dialogs_anch_widg.cc:409` | 已落地（M4/M5） | — |
| 9.3 | 嵌入文件只读标签 | `implemented` | `builder.rs:EmbeddedFile` 标签 `[file] <name>`；不可打开；上游 `ct_dialogs_anch_widg.cc:594` | 已落地（M4/M5） | — |
| 9.4 | 破损图片占位 / 外链图片加载 | `missing` | gpui-rich `ImageAssetId` Linked 路径未接；上游 `ct_image.cc:240-315,411-600` | M10 | 图片原生尺寸 API 路径待联网核验（spike `gpui-rich-render.md` §8） |
| 9.5 | 对象编辑服务（图片属性/编辑/另存 PNG/旋转裁剪；锚点编辑/复制链接；嵌入文件打开/重命名/另存；LaTeX 编辑/另存 PNG） | `logic-only` | `object_edit.rs` 服务；`object_edit.rs` 单测；上游 `ct_dialogs_anch_widg.cc`、`ct_dialogs_link.cc` | M10 | 缺 29 条对象动作（锚点 5、嵌文件 6、LaTeX 5、图片 5、图片链接 2、链接 4、标签链接 1、显隐主窗 1） |
| 9.6 | 外部链接派发（webs / node / fold / file / 自定义命令 argv） | `logic-only` | `navigation.rs`：链接分类 `ct-format/src/link.rs`；`Opener` trait 留位；无真实子进程启动（注释：不拼 shell 串）；上游 `ct_actions_others.cc`、`ct_dialogs_link.cc` | M9 | 解锁：`open` 5.4.5（已在 lock，传递依赖，直接接入待审批）；node 链接 reveal 见 5.2 |
| 9.7 | 链接属性对话框（URL/标签/样式/节点链接选择） | `missing` | 对话框未装配；上游 `ct_dialogs_link.cc:66,349` | M11 | — |
| 9.8 | 锚点 / 嵌入文件 / LaTeX 属性对话框 | `missing` | 对话框未装配；上游 `ct_dialogs_anch_widg.cc` | M11 | — |

## 10. 列表 / 待办

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 10.1 | 只读列表呈现（无序 / 有序 / 待办三态，缩进层级） | `implemented` | T10.2b 列表前缀剥离/元数据映射 + T10.4 `render/builder.rs` 真实列表块（gpui-rich 自绘项目符号/复选框，只读剥前缀）+ T10.6 e2e `toggle-bullet`/`toggle-checklist` 单符号无重影、前缀落盘与重开保留；上游 `ct_list.cc`、`ct_const.h:92-94` | M10 | M10 闭环；有序编号按层级栈重编号近似，字形变体/显式序号/字母罗马等不可逆（KD-T10.2-01/02） |
| 10.2 | 列表编辑（切换类型、缩进、编号重排、待办三态循环） | `implemented` | T10.3 `EditablePane::{toggle_list,toggle_checklist_item,indent,outdent}` + T10.5 分类 + T10.6 `app.rs::dispatch_list`（`handle_bull_list`/`handle_num_list`/`handle_todo_list`）；T10.6 e2e 无序/待办切换落盘 `.ctd` 并重开保留；上游 `ct_list.cc`、`tests_lists.cpp` | M10 | M10 闭环（无序/有序/待办切换 + 缩进）；☒ 第三态归 ☑（KD-T10.2-02） |
| 10.3 | 待办复选框点击切换 | `logic-only` | T10.3 `EditablePane::toggle_checklist_item`（`ToggleChecklistItem`）已落地并经 `rich_edit` 测试；T10.5 预留意图未接命令 ID；指针命中测试在 Xvfb 不可验证 | M10 | 复选框指针点击 NOT VERIFIED（KD-ENV-04）；键盘/命令入口待 M11 接线（KD-T10.5-01） |

## 11. LaTeX

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 11.1 | 只读 LaTeX 块呈现 | `logic-only` | `builder.rs:194 ImageLatex` 占位标签 `[LaTeX] <截断 200 字>`；KD-RO-02；上游 `ct_image.cc` LaTeX 渲染链路 | M10 | 占位标签不构成可视化 |
| 11.2 | LaTeX 编译为 PNG（公式渲染） | `blocked` | 无 LaTeX/PNG 后端；上游 `latex` + `dvipng`/TeX 链路；决策 D3 允许降级；基线 `typst` 0.15.1 未入 lock（已排除） | M10 | 解锁：A0 审批后端（typst 或外部 latex 工具链）；离线环境先做降级占位 |

## 12. 查找替换

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 12.1 | 查找/替换引擎（节点内容、节点名/标签、多节点、替换、再次查找） | `implemented` | `ct-search` + `ct-editor/src/find.rs` 会话经 `EditablePane::{find,find_next,replace_current,replace_all}` 接入 `FindBarHost`；T9.4/T9.5 测试；e2e Ctrl+F `ciao` 1/1、F3；上游 `ct_actions_find.cc` | M9 | 正则引擎 deferred（KD-S1）；全部匹配视图 M11 |
| 12.2 | 查找/替换对话框（输入框、匹配导航、替换、全部替换、全部匹配视图） | `implemented` | `ct-ui/src/find_bar.rs` `FindBarView` 真实行内条（查询/替换/计数/选项/Prev/Next/Replace/ReplaceAll/Close）+ `TreeLocateBar`；T9.4 28 测试 + T9.5 e2e（Ctrl+F 1/1、Ctrl+T 过滤切面板）；上游 `ct_dialogs_find.cc` | M11 | 完整模态查找对话框/全部匹配 ShowAllMatches 归 M11（KD-T9.4-1/5）；替换第二录入框键盘受限（KD-T9.5-02） |
| 12.3 | 查找会话接入编辑区（高亮、当前命中、选中替换） | `implemented` | `EditablePane::on_content_changed` + 查找条结果高亮/当前命中；e2e Ctrl+F `ciao` 1/1 高亮、F3 迭代、定位后右栏切换；上游 `ct_text_view.cc` 查找回调 | M9 | find 键入不实时重搜（Enter/F3 触发，KD-T9.4-4） |
| 12.4 | 排除节点出搜索 / 清除排除 | `missing` | 无排除标记消费；上游 `ct_actions_find.cc` 排除链路 | M11 | — |

## 13. 首选项

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 13.1 | 首选项 12 页静态结构（Text and Code / Rich Text / Format / Plain Text and Code / Special Characters / Tree Explorer / Theme / Interface / Links / Toolbar / Keyboard Shortcuts / Miscellaneous） | `logic-only` | `prefs/registry.rs`：12 页、89 个描述符；`prefs/controller.rs` 读取/delta 写回/校验/重启分类；`prefs/model.rs`、`value.rs`；上游 `ct_pref_dlg.cc:80-91`、`ct_pref_dlg_*.cc` | M11 | 无 GPUI notebook 装配 |
| 13.2 | 配置键全量映射（类型/默认值/允许值/GKeyFile 序列化） | `logic-only` | `crates/ct-storage/src/config_keys.rs`；`docs/rust/spec/config-keys.md`；上游 `ct_config.h/cc` | M11 | 键值读写经 `ct-storage` 配置层 |
| 13.3 | 即时生效广播（apply for each window） | `missing` | 控制器无跨窗口广播；上游 `ct_pref_dlg.cc:772-782` `apply_for_each_window` | M11 | 多窗口模型未建（1.4） |
| 13.4 | 重启原因位掩码与首次弹窗提示 | `logic-only` | 控制器重启分类位；上游 `ct_pref_dlg.h:56-64` `RESTART_REASON` | M11 | 弹窗部件见 §14 |
| 13.5 | 快捷键自定义页（绑定表、冲突检测、恢复默认） | `logic-only` | `keys.rs` 加速器解析/归一化/冲突检测；注册表内置绑定；无编辑持久化 UI；上游 `ct_pref_dlg_kb_shortcuts.cc` | M12 | — |
| 13.6 | 特殊字符页（自定义字符集） | `logic-only` | 描述符在 registry；无字符选择器；上游 `ct_pref_dlg_special_chars.cc` | M11 | — |
| 13.7 | 导入 / 导出首选项 | `logic-only` | 命令 `pref_import` / `pref_export` 在注册表；无文件选择与装配；上游 `ct_config.cc` | M11 | 文件选择器见 §23 |

## 14. 对话框

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 14.1 | 关于对话框（About，版本/许可证/作者/链接） | `missing` | 命令 `ct_about` 在注册表；无对话框；上游 `ct_dialogs.cc:1136` | M8 | 版本信息取自 `Cargo.toml` |
| 14.2 | 节点属性对话框（类型/名称/语法/只读/书签/排除搜索/图标/日期） | `missing` | 命令 `tree_node_prop` 在注册表；无 GPUI 表单；上游 `ct_dialogs_tree.cc:76` | M11 | — |
| 14.3 | 书签对话框（书签节点列表、跳转、移除） | `missing` | `bookmarks.rs` 集合模型；`handle_bookmarks` 未入注册表；上游 `ct_dialogs_tree.cc:354` | M11 | — |
| 14.4 | 选择节点对话框（Quick Node Selection） | `missing` | 命令 `select_node` 在注册表；无对话框；上游 `ct_dialogs_sel_node.cc` | M11 | — |
| 14.5 | 涉及节点对话框（Involved Nodes） | `missing` | 无代码；上游 `ct_dialogs_tree.cc:800,918` | M11 | — |
| 14.6 | 消息对话框（确认/信息/警告/错误，Yes/No/OK 按钮） | `missing` | `navigation.rs` 仅映射文本级别；无阻塞式 `Gtk::MessageDialog` 等价物；上游 `ct_dialogs_gen_purp.cc:647-720` | M11 | GPUI 模态对话框部件待核验 |
| 14.7 | 链接 / 锚点 / 图片 / 嵌入文件 / LaTeX / 代码框 / 表格属性对话框 | `missing` | 见 §9.7、§9.8、§8.4、§7.2；上游 `ct_dialogs_link.cc`、`ct_dialogs_anch_widg.cc`、`ct_dialogs_tree.cc` | M11 | — |
| 14.8 | 命令面板弹出层（模糊匹配、分组、快捷键提示、执行） | `logic-only` | `command_palette.rs` 模型：排序/过滤/`CommandExecutor` 适配器留位；无 GPUI 弹出层；上游 `ct_dialogs_cmd_palette.cc` | M8 | — |
| 14.9 | 未保存变更 / 覆盖 / 执行确认对话框 | `missing` | 无确认链路；上游 `ct_dialogs_gen_purp.cc:647-670` | M11 | — |
| 14.10 | 导入/导出对话框（格式选择、父节点、编码、覆盖确认） | `missing` | 见 §15；上游 `ct_actions_import.cc` | M11 | — |

## 15. 导入导出

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 15.1 | 12 个导入器（HTML/Tomboy/Zim/纯文本/Markdown/KeepNote/Mempad/IndentedList/Treepad/Leo/RedNotebook/NoteCase） | `logic-only` | `crates/ct-import/src/` 12 模块；`import_export.rs` 控制器分发；上游 `ct_imports.h` | M11 | headless 导入已测；应用内导入对话框/父节点选择见 15.3 |
| 15.2 | 导出 txt / html / pdf（目录/单文件、资源清单） | `logic-only` | `crates/ct-export/src/txt.rs`、`html.rs`、`pdf.rs`；`import_export.rs` 控制器；上游 `ct_actions_export.cc` | M11 | CherryTree 原生格式写路径在 `ct-storage`（T2.1-T2.3） |
| 15.3 | 导入/导出 GPUI 对话框（格式下拉、目标节点、编码选择、覆盖确认） | `missing` | 无对话框；控制器由调用方传路径；上游 `ct_actions_import.cc`、`ct_dialogs_gen_purp.cc` 文件选择 | M11 | 文件选择器 blocked（§23） |
| 15.4 | 文件夹批量导入（纯文本/HTML/Markdown 文件夹） | `missing` | 缺 3 条导入动作（`import_txt_folder` / `import_html_folder` / `import_md_folder`）；无批量链路；上游 `ct_actions_import.cc` | M11 | — |
| 15.5 | 导入编码自动探测（uchardet） | `logic-only` | `encoding_rs` 已在 lock；`ct-import` 编码处理；上游 `ct_actions_import.cc` uchardet 适配 | M11 | — |

## 16. 打印

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 16.1 | PDF 导出（排版、链接、图片、中文字体） | `logic-only` | `ct-export/src/pdf.rs`（`printpdf` 0.14.0）；spike `pdf-typography.md`；上游 `ct_actions_export.cc`、Pango/Cairo | M11 | 版式不做逐像素要求；中文字体嵌入待复核 |
| 16.2 | 打印页面设置（Page Setup：纸张/边距/方向） | `logic-only` | 命令 `print_page_setup` 在注册表；无设置对话框；上游 `ct_actions_export.cc`、`print.cfg` | M11 | `print.cfg` 读写在 T2.6 |
| 16.3 | 真实打印到打印机（GTK 打印链路） | `missing` | 无打印后端；上游 GTK `PrintOperation` | M11 | 解锁：GPUI/系统打印能力核验；v1 可先仅 PDF |

## 17. 命令面板

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 17.1 | 命令面板模型（命令索引、模糊过滤、分组、快捷键回显、执行回调） | `logic-only` | `command_palette.rs`：`CommandEntry`、`filtered`、`CommandExecutor` trait；上游 `ct_dialogs_cmd_palette.cc` | M8 | — |
| 17.2 | 命令面板弹出层与键盘聚焦（Esc 关闭、回车执行、上下选择） | `missing` | 无 GPUI 弹出层；无键盘事件接线 | M8 | — |

## 18. 快捷键

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 18.1 | 加速器解析 / 归一化 / 冲突检测 | `logic-only` | `keys.rs`：`KeyBinding` 解析、`normalize`、冲突探测；`commands.rs` 内置绑定表；上游 `ct_actions.h`、`ct_pref_dlg_kb_shortcuts.cc` | M8 | — |
| 18.2 | 全局快捷键分发（GPUI keymap → 命令动作） | `missing` | `ct-ui` 无 `on_key_down` / keymap 装配；注册表绑定未被消费 | M8 | — |
| 18.3 | 内置快捷键表与上游一致 | `logic-only` | 注册表 153 条带绑定；缺 81 条动作（报告 §2.3）；上游 `ct_menu_actions.cc` shortcut 列 | M12 | 逐键对照留待 M12 截图/走查 |
| 18.4 | 快捷键持久化自定义与恢复默认 | `missing` | 见 13.5；上游 `ct_config.cc` 快捷键键 | M12 | — |

## 19. 主题 / CSS

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 19.1 | 12 个方案 XML 解析与加载 | `logic-only` | `theme.rs` `ThemeRegistry`；`crates/ct-ui/assets/themes/` 12 个 XML（与上游 `out/oracle-src/styles/` 12 个一一对应）；上游 `ct_theme.cc` | M8 | 方案切换在 headless 层 |
| 19.2 | 主题→编辑器 token 映射（前景/背景/注释/关键字/字符串等） | `logic-only` | `style_map.rs` 消费基础配色；壳层前景/背景启发式；上游 `ct_text_view.cc` 配色链 | M12 | 代码框/标签/链接 token 映射待全量对齐 |
| 19.3 | 按节点自定义颜色 / 自定义字体 | `missing` | 未消费节点位域自定义色；上游 `ct_config.h`、`ct_text_view.cc` | M10 | — |
| 19.4 | GTK CSS 应用样式（`styles4.css`、`user-style.xml`） | `missing` | Rust 侧无 CSS 资产/解析；上游 `out/oracle-src/data/styles4.css`、`data/user-style.xml` | M12 | GPUI 样式表能力待联网核验 |
| 19.5 | 主题编辑器 / 主题在线编辑 | `missing` | 无代码；上游 `ct_pref_dlg.cc` Theme 页 | M12 | — |
| 19.6 | 主题明暗变体（图标/配色随主题切换） | `missing` | 见 §20；上游 `icons/Breeze_Light_icons`、`Breeze_Dark_icons` | M12 | — |

## 20. 图标

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 20.1 | 顶层 stock 图标（`ct_*` / `cherry_*` SVG） | `implemented` | `crates/ct-ui/assets/icons/` 372 个 SVG；与上游 `out/oracle-src/icons/*.svg` 372 个同名一一对应（`comm` 无缺失） | M12 | 资产已入库；GPUI 图标渲染链路待 M8 核验 |
| 20.2 | 48px 高分辨率图标集（165 个） | `missing` | 未入库；上游 `out/oracle-src/icons/48px/` | M12 | 高 DPI 缩放策略待批 |
| 20.3 | 明暗主题 Breeze 图标集（Light 155 / Dark 155） | `missing` | 未入库；上游 `icons/Breeze_Light_icons/`、`icons/Breeze_Dark_icons/` | M12 | 主题联动替换链待接 |
| 20.4 | 窗口图标（`cherrytree.ico`） | `missing` | Rust assets 无 `.ico`；上游 `icons/cherrytree.ico` | M12 | 打包时窗口图标/任务栏图标 |
| 20.5 | 节点自定义配色图标（cherry 10 色系列） | `logic-only` | `tree/icons.rs` 内置类型映射；自定义图标 id 未消费；上游 `ct_const.h:587-599` `NODE_CHERRY_ICONS` | M10 | — |
| 20.6 | 图标 tooltip 与菜单/工具栏图标显隐 | `missing` | 见 3.4、5.11；上游 `ct_config.h` 图标显隐键 | M12 | — |

## 21. i18n

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 21.1 | `.po` 子集解析器（msgid/msgstr、续行、转义、注释、空串回退、中文目录查找） | `logic-only` | `i18n.rs`；`tests/i18n.rs` 13 例；上游 `po/*.po` | M8 | — |
| 21.2 | 内嵌 zh_CN 目录（1037 条 msgid） | `implemented` | `crates/ct-ui/assets/po/zh_CN.po` 1037 条；`i18n.rs` 嵌入加载；上游 `po/zh_CN.po` | M8 | 英文 identity 回退；缺条目回退 msgid |
| 21.3 | 其余 32 个语言目录 | `missing` | 仅嵌 zh_CN；上游 `po/` 33 个目录（`po_stats`：每目录 1037 msgid）；KD-I18N-01；spike `i18n-gettext.md` | M12 | `gettext-rs` v1 已否决（FFI/unsafe 冲突、离线不可得）；后续语言扩展先扩纯 Rust 解析器，重新引入需 A0 审批 |
| 21.4 | 复数形式 / msgctxt / 索引占位符 / `.mo` 编译 / 运行期重载 | `missing` | `i18n.rs` 仅单数 msgstr；无 plural/context 支持；上游 `po/*.po` | M12 | — |
| 21.5 | 语言选择 UI（首选项语言页、重启提示） | `missing` | 无语言下拉；上游 `ct_pref_dlg.cc` Language 键 | M12 | — |
| 21.6 | 命令注册表标签批量翻译 | `missing` | 注册表标签当前为英文常量；`i18n` 接入点未接；上游 `_("...")` 链 | M12 | — |

## 22. 终端

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 22.1 | 终端面板可见性状态 / 配置快照（shell/字体/投递开关/自定义终端命令） | `logic-only` | `terminal_panel.rs`：`TerminalPanelState` / `TerminalPanelConfig`；spike `terminal-panel.md`；上游 `ct_main_win_vte.cc` | M11 | 纯逻辑降级占位，无 PTY/部件 |
| 22.2 | 真实终端部件（VTE 等价：emulator、PTY、滚动、复制/粘贴/重置、字体、词字符） | `blocked` | 无 GPUI 终端 widget；`vt100` 0.18.1 / `portable-pty` 0.9.0 离线缓存缺失；D3 允许降级；上游 `libvte` `HAVE_VTE` | M11 | 解锁：联网拉取 `vt100`+`portable-pty` 并审批；沙箱内不 spawn shell |
| 22.3 | 终端上下文菜单（复制/粘贴/重置） | `missing` | 缺 3 条 terminal 动作（`term_copy/paste/reset`）；上游 `ct_main_win_vte.cc:157-165` | M11 | — |
| 22.4 | 代码执行结果投递终端 | `missing` | 见 8.5；上游 `ct_main_win_vte.cc:234-245` | M11 | — |

## 23. 文件选择器

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 23.1 | 打开文件 / 选择文件夹 / 另存为 / 保存到文件夹（native chooser） | `blocked` | 无 GPUI 文件选择部件；`rfd` 0.18.0 未入 `Cargo.toml`/`Cargo.lock`；上游 `ct_dialogs_gen_purp.cc:729-887` `FileChooserNative`/`FileChooserDialog` | M11 | 解锁：A0 审批 `rfd`；Linux 下 native portal/GTK 选择器能力待联网核验 |
| 23.2 | 选择器当前目录记忆 / 文件类型过滤 / 覆盖确认 | `missing` | 无代码；上游 `ct_dialogs_gen_purp.cc:51-72,819-876` | M11 | — |
| 23.3 | 首选项目录打开（Open Preferences Folder） | `missing` | 命令 `open_cfg_folder` 已在注册表；无目录打开派发；上游 `ct_dialogs_gen_purp.cc` | M11 | 依赖 §23.1 文件选择/目录打开能力 |

## 24. 其他

| # | 上游功能 / 资产 | Rust 状态 | 证据（Rust 路径 / 上游路径） | 目标波次 | 备注 / 审批项 |
| --- | --- | --- | --- | --- | --- |
| 24.1 | 树右键菜单（节点：新增/删除/重命名/共享/复制/粘贴/排序/书签/属性…） | `missing` | T9.2 仅提供右键语义入口 `TreeAction::ContextMenu`（不造占位菜单）；无上下文菜单模型；上游 `ct_main_win_multi_node_events.cc`、`ct_actions_tree.cc` | M11 | 完整树右键菜单归 M11；鼠标右键在 Xvfb 受 KD-ENV-04 限制 |
| 24.2 | 编辑区右键菜单（格式/对象/链接/拼写/代码框/表格…） | `missing` | 上游 `ct_text_view.cc` 菜单模型 | M10 | — |
| 24.3 | 对象右键菜单（链接/锚点/图片/嵌文件/LaTeX/表格/代码框） | `missing` | 缺 29 条对象上下文动作（§9.5）；上游 `ct_dialogs_anch_widg.cc` | M10 | — |
| 24.4 | VIM 模式开关 | `missing` | 命令 `vim_mode_toggle` 未入注册表；无模式状态；上游 `ct_config.h` | M12 | — |
| 24.5 | 节点名层级标题（窗口标题/书签/链接目标层级拼接） | `implemented` | `statusbar.rs` `header_title`；`app.rs:255`；上游 `ct_main_win.cc` 标题链 | M8 | — |
| 24.6 | 排除搜索位域（节点/子节点排除） | `logic-only` | 位域在 `ct-core` 节点模型；UI 标记与消费未接；上游 `ct_const.h` 位域 | M10 | — |
| 24.7 | 会话恢复（退出时打开的节点/展开状态） | `missing` | 无恢复持久化；上游 `ct_config.cc` 会话键 | M8 | — |
| 24.8 | 备份与恢复触发链路 | `logic-only` | `ct-storage/src/backup*.rs` 备份规则；无 UI 触发；上游 `ct_storage_xml.cc` 备份链 | M11 | — |

## 25. 汇总

> 计数由本文件 §1–§24 各行状态统计；口径见 §0。逐项动作覆盖率见报告 `docs/rust/reports/P0.3.md` §2.3。

| 状态 | 行数 | 占比 |
| --- | --- | --- |
| `implemented` | 36 | 25.17% |
| `logic-only` | 44 | 30.77% |
| `missing` | 56 | 39.16% |
| `blocked` | 7 | 4.90% |
| 合计 | 143 | 100.00% |

**AH/北仑确认（2026-12-30）：确认 M9 更新统计（implemented 27 / logic-only 50 / missing 59 / blocked 7，合计 143）。**

**M10 更新（2026-12-31，待 AH 确认）**：M10 富内容编辑界面收口后统计更新为 implemented 36 / logic-only 44 / missing 56 / blocked 7（合计 143）。本次状态变更行：6.5、6.6、6.11、6.12、7.2、7.3、8.4、10.1、10.2 → `implemented`（真实 GPUI 主窗接线 + T10.6 e2e / T10.3–T10.5 headless 证据）；10.3 → `logic-only`（`EditablePane::toggle_checklist_item` 已落地，指针命中 NOT VERIFIED、命令入口待 M11）。其余 M10 目标行（6.8/6.10 blocked，8.2 blocked，9.4/9.5/9.8/10.3/11.2/24.x 等）保持原状态，差异见 `known-diffs.md` §4.15。
