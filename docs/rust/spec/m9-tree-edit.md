# M9 树侧栏与编辑交互闭环规格（v1.0，2026-12-29 冻结）

> 范围：M9「树侧栏与编辑交互闭环」波次的实现契约。上游 CherryTree v1.7.4 行为为规格来源；现有 `docs/rust/spec/tree-sidebar.md`（T4.2 v1.0）、`editor-bridge.md`、`char-format-edit.md`、`find-replace-edit.md`、`text-input-ime.md`、`readonly-render.md` 的既有契约继续有效，本文件只冻结 M9 的接线边界、任务拆分、写域与验收口径。
> 本文件由 T9.1 冻结；T9.2–T9.5 的 worker 不得修改本文件，差异通过 handoff/report 提报 A0/AV。

## 1. 里程碑目标与不变约束

- 目标（计划 §17.5）：真实树侧栏（节点增删改/拖拽或移动/排序/书签/过滤/搜索定位）、节点属性入口、富文本编辑视图真实交互（选区、字符格式、撤销/重做、查找替换 UI 接线、剪贴板基础）与端到端编辑闭环；固定尺寸截图对照与真实交互验证。
- 六条完成标准（计划 §17.1）逐条适用：真实界面可见、端到端可操作、与上游一致或登记差异、固定 1280×800 截图对照、门禁不降级、禁止 placeholder/logic-only 进 Gate。
- 禁止：`unsafe`、新三方依赖（需 SH 审批，未批一律用既有依赖/标准库实现并登记）、placeholder 控件、假数据、未接线命令冒充完成、修改 `tests/data_данные/**`/fixtures/Cargo.lock。
- 已知阻塞（P0.3 §6）继续有效：B1 终端、B2 系统剪贴板 `arboard`、B3 拼写、B4 语法高亮、B5 文件选择器、B6 LaTeX、B7 真实 IME 候选窗、B8 Wayland。M9 **不得**自行引入；剪贴板基础仅使用 gpui-rich 自带 Copy/Cut/Paste 与进程内剪贴板，跨应用系统剪贴板记 `NOT VERIFIED/blocked`（B2），不计阻塞。
- `open` crate 直接接入（链接 9.6）需审批；本波次外部链接继续 `open_external_links=false` + 现有回调，不新增依赖。
- 鼠标/菜单展开/tooltip 在 Xvfb 下的真实指针取证受 KD-ENV-04 限制（XTest 鼠标不产生 XI2 ButtonPress）；键盘路径必须做端到端验证，鼠标路径做 handler 单测 + 如实 `NOT VERIFIED`，不得伪造。

## 2. B9 可编辑视图关键路径（KD-ED-10 / T9.1 核对结论）

**结论：B9 关键路径可行，无需新增三方依赖，M9 按 gpui-rich 0.1.0-pre.3 内建可编辑层接入。**

证据（源码直读 + 既有构建依赖）：

1. `gpui-rich-0.1.0-pre.3/src/gpui/view.rs`：`RichDocumentView::new_with_config(document, ViewConfig, cx)` 已支持 `ViewConfig::with_policy(InteractionPolicy::editable())`；`new` 默认为 `viewer()`，当前 T4.3 `ReadonlyPane` 即使用 viewer 策略。
2. `gpui-rich-0.1.0-pre.3/src/gpui/view/actions.rs`：`register_default_keybindings(cx)` 提供 `RICH_DOCUMENT_KEY_CONTEXT = "RichDocument"` 下的箭头/选区、Home/End、Backspace/Delete、Enter、Tab/Indent、`ctrl-a/c/x/v/z/y/b/i/u/shift-x/\\`、块级命令等默认绑定（Linux 平台分支）。
3. `gpui-rich-0.1.0-pre.3/src/model/command.rs`：`RichCommand` 覆盖 `SetSelection/ClearSelection/SelectAll/MoveCaret/CopySelection/Undo/Redo/InsertText/ReplaceText/Delete/SplitBlock/ToggleMark/SetInlineStyle/ClearFormatting/AdjustFontSize/...`。
4. `gpui-rich-0.1.0-pre.3/src/gpui/view/commands.rs`：`dispatch_command(command, cx)`（用户门控）与 `dispatch_programmatic_command(command, cx)`（绕过用户门控）均为公开入口。
5. `gpui-rich-0.1.0-pre.3/src/gpui/view/actions.rs`：`RichDocumentEvent` 含 `SelectionChanged { selection }`、`DocumentMutated { change_set }`、`CommandExecuted { command_id, effect, resolution, outcome, .. }`、`LinkActivated`、`ContextMenuRequested` 等；宿主可用 `cx.subscribe` 订阅。
6. `gpui-rich-0.1.0-pre.3/src/model/navigation.rs` 与 `view/queries.rs`：内建 `NavigationCommand::{Find, FindNext, FindPrevious, Replace, ReplaceAll}` + `find_matches` + `ViewQuery`；`ActiveSearchState` 查询可读取 `SearchState { query, options, matches, active }`。因此查找/替换/计数可在编辑器模型内真实执行并定位选区。
7. 现有桥 `crates/ct-editor/src/bridge.rs`：`core_to_rich(&NodeContent) -> RichDocument`、`rich_to_core(&RichDocument) -> NodeContent` 已具备；写回核心模型无需改数据层格式。
8. 现有输入/格式/事务纯逻辑：`ct-editor/src/{text_input,selection,char_format,txn,find}.rs` 已存在；M9 优先复用 gpui-rich 内建编辑事务与历史（真实按键/IME/鼠标），保留既有 M5 纯逻辑测试不回退。跨节点全局撤销历史、系统级剪贴板、真实 IME 候选窗若未达上游，按 `known-diffs` 登记不阻断。

**实施要点**：`ct-editor` 新增可编辑 pane（保留 `ReadonlyPane` 供只读节点），宿主订阅 `DocumentMutated` 将 `rich_to_core` 写回 `Document` 对应节点并触发脏标记；切换节点调用 `replace_document` + 应用对应策略（只读节点用 `viewer()`），初始化时注册 gpui-rich 默认键绑定。具体接口由 T9.3 冻结在实现中（见任务卡）。

## 3. 任务拆分与并行拓扑

| 任务 | 主题 | 依赖 | Owner | AU | 写域摘要 |
| --- | --- | --- | --- | --- | --- |
| T9.1 | M9 规格/任务卡冻结 + B9 关键路径核对 | M8 Gate passed | A0 | 2 | `docs/rust/spec/m9-tree-edit.md`、`tasks/T9.*`、`reports/T9.1.md`、`handoff/T9.1.md`、`status.json`、`scripts/gate.sh`（M9 分支） |
| T9.2 | 树侧栏真实交互与节点操作 | T9.1 | W1 | 4 | `crates/ct-ui/src/tree/**`、`crates/ct-ui/tests/tree_interactions.rs`、报告/交接 |
| T9.3 | 可编辑视图与文本编辑闭环 | T9.1 | W2 | 5 | `crates/ct-editor/src/render/**`（含新 editable pane）、`crates/ct-ui/src/editor/**`（新）、`crates/ct-editor/tests/**`/`ct-ui/tests/editor_edit.rs`、报告/交接 |
| T9.4 | 查找替换 UI 与树过滤/定位视图 | T9.1 | W3 | 4 | `crates/ct-ui/src/find_bar.rs`（新）、`crates/ct-ui/src/find_dialog.rs`（增量）、`crates/ct-ui/tests/find_bar.rs`、报告/交接 |
| T9.5 | 主窗集成、端到端编辑闭环与 M9 证据 | T9.2, T9.3, T9.4 | W1（复用） | 5 | `crates/ct-ui/src/{app,wiring,lib,main,statusbar}.rs`、`tests/*` 集成增量、`out/ui-baseline/rustct/T9.*`（不入库）、报告/交接 |

并行规则：T9.2/T9.3/T9.4 同时开工，共享环境、写域隔离、不得改 `app.rs`/`wiring.rs`/`lib.rs`/`status.json`/`scripts/**`/`known-diffs.md`。三个并行任务完成后由 A0 逐个合并/复核（单轮聚焦 C/AV 独立复核，PASS 或 PASS WITH NOTES 且 0 阻断），再派发 T9.5。T9.5 完成后同一轮聚焦 C/AV 复核，再由 A0 跑完整门禁、截图对照与 Gate 材料，报 AH。

## 4. 接口契约（并行任务防冲突）

### 4.1 T9.2 树侧栏

- 保持 `TreeView::new(Arc<Document>, TreeIconConfig, ShellColors)` 与 `set_on_select` 既有签名不破坏既有测试。新增：
  - `TreeView::set_document(&mut self, doc: Arc<Document>, cx: &mut Context<Self>)`：替换快照、裁剪失效展开/选择/过滤状态并 `cx.notify()`。
  - `TreeView::set_on_action(&mut self, cb: Box<dyn Fn(&mut Window, &mut App, TreeAction) + 'static>)`：树内交互只发语义动作，由 shell（T9.5）执行写操作并回推新快照；`on_select` 保留兼容。
  - `TreeAction` 至少含：`Select { id, mode: SelectMode }`（Single/Toggle/Range）、`Activate(NodeId)`、`ToggleExpand(NodeId)`、`BeginRename(NodeId)`、`CommitRename { id, name }`、`CancelRename`、`AddChild(NodeId)`、`AddSibling(NodeId)`、`Delete(Vec<NodeId>)`、`MoveUp(NodeId)`、`MoveDown(NodeId)`、`Indent(NodeId)`、`Outdent(NodeId)`、`Drop { source: Vec<NodeId>, target: NodeId, position: DropPosition }`、`ToggleBookmark(NodeId)`、`FilterChanged(String)`、`ClearFilter`、`Reveal(NodeId)`、`MoveCursor { .. }`。
  - 键盘焦点：树实体持有 focus handle，可 `focus(window, cx)`；↑/↓/←/→/Home/End/Enter/Shift+↑/↓/Ctrl+点击/Shift+点击 语义按 `tree-sidebar.md` §4.2/§7.2；Ctrl/Shift 修饰取自 GPUI 事件 `modifiers`；不得全局抢占编辑器按键（键作用域限定在树焦点）。
  - 行渲染：展开箭头独立热区（仅箭头切换展开，非箭头行点击选行；配置 `tree_click_expand` 若已存在则尊重既有配置语义并记录）；箭头/图标/主名布局保持固定行高；选中高亮；共享节点按既有 model 去重。SVG 着色继承 KD-M8-03 若无法彻底修复则记录，不阻断。
  - 内联重命名：F2/命令或 `BeginRename` 进入行内编辑态，渲染文本框+光标，捕获字符/退格/Enter/Esc（仅树焦点），提交 `CommitRename`；空名/只读节点由动作层拒绝并记录错误消息，不 panic。
  - 拖拽：使用 GPUI `on_drag`/`on_drop`/`on_drag_move`（gpui-pre 0.3.12 已有），落点用既有 `tree::dnd::{resolve_drop, moving_roots}`，同父/环/无效落点拒绝整批；若真实 DnD 手势在 Xvfb 无法取证，语义层与 handler 必须单测，证据记 `NOT VERIFIED`；同时提供键盘移动（Up/Down/Indent/Outdent）真实可达。
  - 右键菜单：Xvfb 鼠标限制下可提供 `ContextMenuRequested` 语义入口/handler；完整菜单归 M11/T8.6 已有菜单体系，不在本任务造占位菜单，未实现项登记 known-diffs 候选。
- `crates/ct-ui/src/tree/ops.rs`（新，display-free）：`TreeOp` 与 `apply_tree_op(&mut Document, &TreeOp, &TreeOpContext) -> Result<TreeOpResult, TreeOpError>`，覆盖 AddChild/AddSibling（生成唯一名称与空内容，返回新 id）、Rename（拒绝空名/只读）、Delete（选中根去重、拒绝只读）、MoveUp/MoveDown（同父兄弟交换）、Indent（成为前一兄弟的末子，无前一兄弟拒绝）、Outdent（成为父的下一个兄弟，父为根拒绝）、Drop（调用 `resolve_drop`/`moving_roots` 后落 `Document::move_node`）、ToggleBookmark（`Document.bookmarks` 增删 `Bookmark{node_id,..}`，按既有结构体字段；去重）。所有成功写操作返回受影响节点与建议新选中/游标；错误返回结构化 `TreeOpError`，无 panic/unwrap。
  - 写操作必须保持 `ct-core` 不变量（父子/环/索引）、共享节点不破坏；只读节点编辑类动作拒绝。
- 过滤/定位（`tree/model.rs` 增量）：`TreeFilter`（子串，大小写不敏感；节点名/标签匹配）产出可见行时保留匹配节点及其祖先链；折叠仍在过滤态保留匹配路径；提供匹配计数与 `first_match`；`TreeView::set_filter` 由 `FilterChanged` 驱动。搜索定位语义（Ctrl+T 节点名查找）可由 T9.5 以过滤串 + reveal 实现，不造第二套搜索引擎。
- 测试：`cargo test -p ct-ui --test tree_interactions --offline --locked`（新增）覆盖全部 TreeOp、选择模式、过滤、键位映射（纯逻辑或 gpui test），既有 `tree_model`/`tree_perf` 必须仍通过。

### 4.2 T9.3 可编辑视图

- `crates/ct-editor/src/render/` 新增可编辑 pane（建议 `EditablePane`，文件 `pane.rs` 扩展或新 `editable.rs`，保留 `ReadonlyPane` 现有 API 与测试）：
  - 构造：`EditablePane::new(doc: Arc<Document>, node: NodeId, config: &EditorConfig, cx: &mut Context<Self>)`（参数可按现有风格调整，但需公开文档字符串与稳定方法）；内部以 `ViewConfig::default().with_policy(InteractionPolicy::editable()).with_theme(ThemeSource::FollowApp)`、`open_external_links=false` 构造 `RichDocumentView`；只读节点（`NodeData.is_readonly`）改用 `ReadonlyPane` 或 `viewer()` 策略（由 shell 选择）。
  - 公开方法：`show_node(&mut self, document: &CoreDocument, node: NodeId, editable: bool, cx) -> bool`（`replace_document`、清空历史/查找状态、按可编辑态应用策略）、`set_readonly(&mut self, ro: bool, cx)`（应用策略 `viewer()/editable()`）、`focus(&mut self, window, cx)`、`view(&self) -> &Entity<RichDocumentView>`（如 T9.5 确需底层句柄，cts-ui 经由 ct-editor 导入类型，禁止改 Cargo）、`dispatch_rich(&mut self, command: RichCommand, cx) -> CommandOutcome`（T9.5 用于菜单/命令面板入口，ct-ui 可经 ct-editor re-export 使用）、`search_state(&self) -> SearchState`（包装 `ActiveSearchState` 查询）、`dispatch_navigation(&mut self, cmd: NavigationCommand, cx)`；为了不让 ct-ui 直接依赖 gpui-rich 类型，**必须**提供 ct-ui 友好的封装方法：`format_bold/format_italic/format_underline/format_strikethrough/format_inline_code/clear_formatting/adjust_font_size/undo/redo/select_all/copy/cut/paste`（返回 `CommandOutcome` 或布尔成败，内部映射到对应 `RichCommand`/`dispatch_command`），以及 `find(&mut self, query: &str, case_sensitive: bool, regex: bool, backward: bool, cx) -> SearchState`、`find_next(&mut self, backward: bool, cx) -> SearchState`、`replace_current(&mut self, replacement: &str, cx) -> SearchState`、`replace_all(&mut self, replacement: &str, cx) -> SearchState`、`search_status(&self, cx) -> (Option<usize>, usize)`。
  - 事件/回调：`on_content_changed(cx, cb: impl Fn(&mut App, NodeId, NodeContent) + 'static)`：订阅 `RichDocumentEvent::DocumentMutated`，用 `bridge::rich_to_core` 得到 `NodeContent`，回调 shell 写回 `Document`/脏标记；`on_selection_changed(cx, cb: impl Fn(&mut App, Option<(usize, usize)>) + 'static)`：把选区/光标投影成 `(line, col)`（1-based，按 gpui-rich `DocPos` 与可见文本换算，无法换算时给 `(0,0)` 并说明）供状态栏；继续保留 `on_link_activated`。
  - 键绑定：提供 `install_editor_keybindings(cx: &mut App)` 调用 gpui-rich `register_default_keybindings(cx)`（若模块导出路径需要 `pub use` 调整，仅限 `ct-editor`/`ct-ui` 写域）；根视图需在编辑器聚焦时设置 `RICH_DOCUMENT_KEY_CONTEXT`（gpui-rich 组件自带 key context；T9.5 验证按键可达）。
  - 字符格式：密码/菜单命令经 `dispatch_rich(RichCommand::ToggleMark(MarkKind::Bold/Italic/Underline/Strikethrough/InlineCode) 或 SetInlineStyle/ClearFormatting/AdjustFontSize)`；撤销/重做走 gpui-rich `Undo/Redo`（真实历史）；是否叠加 `TxnController` 由 worker 评估，但不得破坏既有 M5 测试，跨节点撤销历史/格式差异按 known-diffs 候选登记。
  - 剪贴板基础：借 gpui-rich `CopySelection/Cut`/`Paste` 默认动作 + GPUI 进程内剪贴板；不引入 `arboard`。外部应用剪贴板/HTML 粘贴与上游的差异写入报告 known-diffs 候选。
  - 文本输入：依赖 gpui-rich 内建文本输入与按键/IME 处理；真实 IME 候选窗因环境限制 NOT VERIFIED，沿用 KD；不造假 IME 控件。
- 新增测试：`crates/ct-ui/tests/editor_edit.rs` 或 `ct-editor` 单测可 headless 构造 `RichDocument` + 命令分发验证编辑后 `rich_to_core` 往返、选择变化、只读策略拒绝修改、格式命令改变内容、撤销/重做恢复；若 GPUI entity 测试不可 headless，则至少 `ct-editor` 层纯逻辑 + 一个真实 smoke 路径（T9.5 补）。既有 `ct-editor` 测试全部保持通过。
- 不修改 `app.rs`/`wiring.rs`/`lib.rs`/`Cargo.toml`/`Cargo.lock`；若 `lib.rs` 需导出新模块，在 handoff 写清请求，由 T9.5/A0 统一接入（T9.3 可在 ct-editor 自身 `render/mod.rs` 导出，ct-ui 侧新模块放 `crates/ct-ui/src/editor/mod.rs`，T9.5 再在 lib.rs `pub mod editor;`）。

### 4.3 T9.4 查找替换 UI 与树过滤/定位视图

- `crates/ct-ui/src/find_bar.rs`（新，GPUI view + 状态机）：
  - `FindBarMode::{Find, Replace}`；`FindBarState { active, query, replacement, case_sensitive, regex, status }`；`FindBarStatus { current: Option<usize>, total: usize }`。
  - `FindBarHost` trait（由 T9.5 实现并注入）：`find(&mut self, query, options, direction)`、`find_next/find_previous`、`replace_current(replacement)`、`replace_all(replacement)`、`status(&self) -> FindBarStatus`、`close()`。T9.4 不直接依赖 `EditablePane` 或 gpui-rich 类型（`ct-ui` 的 Cargo 不直接依赖 gpui-rich），使用 ct-ui 自有 DTO `FindBarOptions{case_sensitive,regex}`、`FindDirection::{Forward,Backward}`、`FindBarStatus{current,total}`；T9.5 在 `FindBarHost` 实现中把这些 DTO 映射到 `EditablePane` 的查找/替换方法。
  - `FindBarView`：`new(host: Rc<RefCell<dyn FindBarHost>>, cx)` 或 Entity 回调式（保持 `#![forbid(unsafe_code)]`、无 `RefCell` 跨线程问题；按 gpui Entity 习惯实现），公开 `open/mode/focus/on_key_down/close/refresh_status`；渲染真实行内查找条（查询框、替换框（Replace 模式）、计数 `n / m`、大小写/正则切换、下一项/上一项/替换/全部替换/关闭按钮状态），文案走现有 i18n 注册或英文/中文资源（不得硬编码占位假文案；可用上游 po 提取的既有 i18n key，缺 key 在报告登记）。
  - 按键：聚焦查找条时字符/Backspace 输入、Enter=下一项、Shift+Enter=上一项、F3=下一项、F4=上一项、F6=替换下一项、Esc=关闭；按钮点击通过 GPUI on_click；不全局抢占编辑器（查找条打开时由 shell 决定焦点，T9.5 接线）。
  - 命令映射：复用 `find_dialog::command_ids` 与 `action_for_command`；提供 `apply_action(&mut self, action: FindAction, host)`，覆盖 OpenInNode/OpenInAllNodes/OpenInNodeNames/Next/Previous/ReplaceInNode/ReplaceInAllNodes/ReplaceAgain；`ShowAllMatches` 若未实现保持 reserved/missing（登记 known-diffs，不冒充）。
  - 计数刷新：每次查询/替换/关闭后从 host 读取真实 `FindBarStatus`；不能硬编码 0/0。
- 树过滤/定位 UI：T9.4 只实现 `TreeLocateBar`（或并入 `FindBar` 的 Tree 模式）纯状态/按键映射，供 T9.5 挂到 `TreeView::set_filter`；节点名/标签匹配由 T9.2 `TreeFilter` 执行；定位（Ctrl+T）在 T9.5 走过滤 + `reveal_and_select(first_match)`。不重复实现搜索算法。
- 测试：`cargo test -p ct-ui --test find_bar --offline --locked` 覆盖状态机/按键/命令映射/错误与空查询/替换回调调用/计数显示逻辑；既有 `find_dialog` 测试保持。GPUI 渲染可做 smoke（T9.5 做真实窗口证据）。
- 写域不包含 `app.rs`/`wiring.rs`/`lib.rs`/`status.json`/`scripts/**`；不改 `ct-editor/find.rs` 既有语义（如确需增量，在 handoff 登记，由 A0 判断是否合并）。

### 4.4 T9.5 主窗集成（串行，待 T9.2–T9.4 合并）

- 可变文档：`ShellApp` 持有可变 `Document`（建议 `Option<Arc<Document>>` + `Arc::make_mut` 或 `Document` + 刷新快照；保持 `pub fn document(&self) -> Option<&Document>` 与现有测试 API 不破坏）；每次写操作后刷新 `TreeView::set_document`、`EditablePane` 快照/内容，并更新脏标记 `DocumentLifecycle::mark_modified` 与标题（复用 M8 状态栏/标题）。
- 树接线：实现 `TreeAction` 执行器：调用 `tree::ops::apply_tree_op`；成功后按结果更新选中/展开/滚动、`mark_modified`、刷新 pane（若当前节点被删则切到邻近节点，全部删除则空态）；失败通过状态栏消息展示结构化错误，不 panic。命令注册表中树类命令 dispatch 到对应 TreeAction（包括 node_add/node_add_sibling/node_rename/node_delete/node_move_up/down/node_indent/outdent/node_bookmark/unbookmark；具体 ID 以 `commands.rs`/actions 既有注册为准，缺注册在报告列出）。节点属性入口：`node_properties` 命令若有注册则聚焦树并进入内联重命名/状态提示；完整属性对话框仍归 M11，不造占位对话框，登记 known-diffs 候选。
- 编辑接线：节点切换时创建/更新 `EditablePane`（只读节点用 ReadonlyPane 或 viewer 策略）；订阅 `on_content_changed` 写回 `Document.tree.node_mut(id).content`（保持 `NodeData` 不变）并标记脏；`on_selection_changed` 更新状态栏行列（若 M8 状态栏已有光标槽位则填入，否则在报告说明并增量接线，不伪造显示）；保存 `save_document` 前确保最新内容已写回；打开/新建后编辑器可编辑。菜单/工具栏/命令面板的格式/撤销/重做/剪贴板命令经 `dispatch_ready` 调用 `EditablePane::dispatch_rich`，并聚焦编辑器。
- 查找替换接线：将 `FindBarView` 挂到编辑器上方的真实行内条/overlay；实现 `FindBarHost` 包装当前 `EditablePane`/gpui-rich `RichDocumentView`：`find` → `NavigationCommand::Find` + `FindNext`（按方向）；`replace_current` → `NavigationCommand::Replace`；`replace_all` → `NavigationCommand::ReplaceAll`；状态从 `view.query(ActiveSearchState)` 投影 `{active+1,total}`；命令 `find_in_node`/`find_in_allnodes`/`replace_in_node`/`replace_in_allnodes`/`find_iter_fw`/`find_iter_bw`/`replace_iter_fw` 与 F3/F4/F6 快捷键（按 `shortcuts.md`）打开/驱动查找条；Ctrl+T 名称查找走树过滤 + 首匹配 reveal；Esc 关闭并还焦点编辑器。替换后 gpui-rich 发出 `DocumentMutated`，经 `on_content_changed` 写回核心文档并标脏。
- 启动键绑定：在 `main.rs`/`app.rs` 启动期调用 `register_default_keybindings(cx)`（仅一次）；树 root/focus handle 与编辑器 key context 不得冲突：编辑器聚焦时树键位不触发，树聚焦时编辑器键位不触发（真实按键走查验证）。
- 端到端验证（T9.5 必须在真实窗口跑）：
  1. Xvfb `1280x800x24` + openbox（与 M8 相同：`xdotool windowsize $WID 1280 780` + `windowmove 0 0`，root `import -window root`）启动 fixture；键盘路径：树焦点用方向键展开/折叠/移动光标、Enter 切换节点、F2 重命名并输入、命令新增子节点/上移/下移/缩进/删除后确认树变化；编辑器输入文本、选择文本、Ctrl+B 粗体、Ctrl+Z/Y 撤销重做、Ctrl+S 保存；关闭重开后核对内容持久化（用可复跑脚本记录退出码与状态/截图）；Ctrl+F 打开查找条输入词显示真实 `n / m`，F3 定位、替换/全部替换后计数与内容变化；Ctrl+T 过滤节点并定位。
  2. 固定尺寸截图：`out/ui-baseline/rustct/T9.1-tree-edit-1280x800-zh.png`（树选中+编辑器已编辑+状态栏光标）、`T9.2-find-replace-1280x800-zh.png`（查找条+计数）、`T9.3-tree-filter-1280x800-en.png`（树过滤/定位），登记 `manifest.sha256`（路径/尺寸/SHA-256/复现命令），截图不入库；缺失对照项记 `NOT VERIFIED`，不得占位。
  3. 鼠标点击/拖拽/右键/tooltip 若 Xvfb 不可取证，handlers 单测 + 如实 NOT VERIFIED；按键路径必须真实验证。真实 IME、跨应用剪贴板、文件选择器/终端/LaTeX/拼写/语法高亮不纳入本任务，继续 blocked/NOT VERIFIED。
- 完整门禁：`bash scripts/check.sh`、`cargo test -p ct-ui --offline --locked`、`cargo test -p ct-editor --offline --locked`（如适用）、`bash scripts/gate.sh M9` 由 A0 在合并后 clean worktree 跑；worker 至少跑目标 crate 全量测试 + fmt + clippy + smoke。门禁不得降级。
- 提交：每个任务一个英文 commit（subject/body 英文），worker 不 push/merge/tag；A0 负责合并到 `reimpl`、复核、Gate、飞书同步。

## 5. 验收指标与 Gate 条件（M9）

- T9.1–T9.5 全部 `done`，无 open blocker，report/handoff/verify 齐备；`scripts/gate.sh M9` PASS。
- `cargo test -p ct-ui --offline --locked` 与 `cargo test -p ct-editor --offline --locked` 0 failed；`bash scripts/check.sh` 0 failed/0 ignored 不回退（M8 基线 1074 passed/0 failed/0 ignored）；fmt/clippy `-D warnings` clean；smoke exit 0。
- 新增/扩展测试覆盖：TreeOp、选择/过滤/键位映射、编辑命令往返/只读/撤销、查找状态机/按键/映射、集成路径；真实窗口端到端脚本可复跑并留日志/截图/哈希。
- `known-diffs.md` 同步（AV/A0 汇总）：至少核对 KD-ED-10 闭环状态、KD-ENV-04（鼠标/tooltip）、B2 系统剪贴板、B7 IME、ShowAllMatches、跨节点撤销、只读节点策略、节点属性完整对话框（M11）、右键菜单（若未实现）等候选差异，经 AH 确认后进 Gate。
- C1/C2 独立复核：每个 T9.2–T9.5 单轮聚焦 C/AV 复核 PASS（或 PASS WITH NOTES 且 0 阻断），verify 报告留档。
- 六条完成标准逐条证据见 `gate-M9.md`（由 A0 起草，AH 确认放行）。

## 6. 明确不在 M9 范围（后续里程碑）

- M10：重/轻表格、代码框、图片/锚点/嵌入文件、列表/待办、LaTeX 锚点、链接等富内容控件编辑界面；M9 只要求普通文本与字符格式（粗体/斜体/下划线/删除线/行内代码/字号）编辑闭环，富块能力沿用 gpui-rich 内建但不对其做专项验收。
- M11：完整对话框（节点属性、查找替换完整对话框、首选项、保存确认等）、终端面板、文件选择器（需审批依赖）、系统剪贴板（B2）、拼写/语法高亮（B3/B4）、LaTeX（B6）。
- M12/M13：全量视觉行为复刻、发布安装验收。