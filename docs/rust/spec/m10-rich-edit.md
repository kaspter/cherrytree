# M10 富内容编辑界面规格（v1.0，2026-12-30 冻结）

- 里程碑：M10（计划 v3.0 §17.5）；前序：M9 已放行（`RustCT` `650f2eae` / tag `m9` / `gates.M9 = passed / approved_by: AH`）。
- 目标：把 M9 的单节点可编辑/只读 GPUI 视图升级为**富内容真实渲染与编辑闭环**：重/轻表格、代码框、图片/锚点/嵌入文件、列表/待办、LaTeX/链接、字符/段落格式与文本转换，逐项映射 `ui-parity-matrix.md` 与 `known-diffs.md` §4.14 / KD-RO / KD-BR / KD-ED 遗留项；输入/保存/重开往返兼容既有 L1 数据层；真实 GPUI 界面可见、端到端编辑保存重开、固定 1280×800 截图对照；禁止 placeholder/logic-only 冒充；完整质量门禁与独立 C/AV 复核保留。

## 1. 范围与不做

**做（M10）**：

1. 富内容编辑路径（`EditablePane` + `ct-editor` 桥）：可编辑节点中表格（重表/轻表）、代码框、图片（内嵌 PNG）、锚点（三态）、嵌入文件、LaTeX、链接、列表/待办、字符/段落格式真实渲染与编辑命令；内容变更经 `rich_to_core` 回写 `Document.tree.node.content`，保存/重开往返兼容。
2. 只读路径（`ReadonlyPane` / `render`）补齐 M10 约定差异：重/轻表格列宽与边框近似、格内富文本、代码框/占位、锚点/嵌入文件/LaTeX 可见占位与链接样式；`KD-RO-01..12` 中可在既有 gpui-rich 能力内解决的项。
3. `ct-ui` 命令面：表格、代码框、对象/链接、字符格式、段落格式、文本转换、列表/待办的命令 ID 真实接线（`commands.rs` 已登记 ID 以真实文件为准），菜单/快捷键可用性联动与状态提示；主窗端到端交互、保存重开、截图与 `m10_e2e.sh`。
4. 既有 L1 数据层不变：`ct-core` 不新增三方依赖、不改格式规范；桥/渲染在 `ct-editor` 内增强，未知/不可逆字段按 §4 登记 known-diffs，不静默丢数据。

**不做（明确范围外）**：

- 完整属性对话框（表格/代码框/图片/锚点/嵌入文件/LaTeX/链接属性）、右键菜单、查找对话框等归 M11；首选项/配置联动（行号/括号高亮/折行开关）归 M11/M12；主题/i18n 全量视觉归 M12。
- 需新三方依赖或外部工具链的项**不引入**：语法高亮（B4 `syntect`/`two-face`）、LaTeX 编译栅格化（B6 外部 latex/dvipng 或 typst）、系统剪贴板 `arboard`（B2）、真实 IME（B7）、拼写（B3）、文件选择器（B5）、终端（B1）、Wayland（B8）、外部 `open`（待审批）——本轮登记 `blocked` 或降级占位，禁止自行加依赖或改 `Cargo.toml`/`Cargo.lock`。

## 2. B10 关键路径核对（依赖源码实证，无新依赖）

上游依赖锁定不变：`gpui-rich = "=0.1.0-pre.3"`（`Cargo.toml` 固定），`ct-editor` 已直接依赖并可 re-export；`ct-ui` 不直接依赖 gpui-rich，经 `ct_editor` 封装调用。

| 能力 | 证据位置（本地源码） | 结论 |
| --- | --- | --- |
| 表格命令 | `gpui-rich-0.1.0-pre.3/src/gpui/view/table.rs`：`SetTableColumns`、`InsertTableRow`/`DeleteTableRow`、`InsertTableColumn`/`DeleteTableColumn`、`MergeTableCells`/`SplitTableCell`、`NavigateTableCell`、`GridCommand`；`RichCommand` 含 `InsertTable`/`SetTableColumns`/表格编辑命令 | 已有原生表格编辑 API；M10 在 `EditablePane`/`rich_ops` 暴露并接线，不重造表格控件 |
| 代码块 | `src/model/block.rs`：`BlockKind::code_block(language, content)`；`RichCommand::{CopyCodeBlock, SetCodeBlockLanguage}` | 已有代码块模型/命令；语法高亮与行号槽保持 blocked/登记差异（KD-ED-04 / 8.2/8.3） |
| 列表/待办 | `RichCommand::{ToggleList(ListKind), ToggleChecklistItem(BlockId), Indent, Outdent}`；`BlockKind::list_item` | 已有列表块/待办切换命令；M10 接 UI 与往返 |
| 图片/链接/锚点 | `src/model/inline.rs`：`InlineObject::{Image{asset_id,alt,width_pt,height_pt,valign}, SmartChip, FootnoteRef, Custom}`；`RichCommand::{ResizeInlineImage, SetLink(Option<LinkTarget>), OpenLink, ActivateSmartChip}`；`ExtensionRegistry`/`equation` 扩展 | 内嵌图/缩放/链接/芯片有原生模型；M10 做真实渲染与交互接线；锚点/嵌入文件/LaTeX 可用可见标注块/芯片降级，不编译 LaTeX |
| 字符/段落格式 | `RichCommand::{ToggleMark, SetInlineStyle, ClearFormatting, AdjustFontSize, SetHeading, SetTextAlign, ToggleBlockquote, InsertSoftBreak, ExitBlock, SplitBlock}`；`ct-editor/src/char_format.rs`（619 行）、`paragraph_edit.rs`（142 行）、`table_edit.rs`/`table_service.rs`、`codebox_edit.rs`、`object_edit.rs`、`list_edit.rs` 既有 M5 纯逻辑 | 命令与纯逻辑均已有；M10 差异在于 GPUI 真实接线、往返保真与界面证据，不重写 M5 引擎 |
| 桥 | `ct-editor/src/bridge_forward.rs`（284 行：CodeBox/TableHeavy|Light/ImageLatex/ImageEmbFile/ImagePng/ImageAnchor/Link 映射）、`bridge_reverse.rs`（334 行）、`bridge.rs` `core_to_rich`/`rich_to_core` | 已有映射；M10 补保真（表头/列宽/边框/格内富文本/转义、CodeBox 字段、锚点三态、链接样式、列表序号/待办）并测试往返 |
| 渲染 | `ct-editor/src/render/{builder,model,style_map,table_grid,editable,pane}.rs` | 已有只读/可编辑两管线；M10 补富内容渲染与命令面 |

**B10 结论**：M10 全部主路径可由现有 `gpui-rich` + `ct-editor` 能力完成，**无需新增三方依赖**；阻塞项按 §1 原样登记。若 worker 实现中发现必须新增依赖或能力缺失，先登记 handoff 报 A0/AH，不得自行加依赖。

## 3. 依赖与阻塞边界

- 既有 blocked（不纳入 M10 实现，只登记）：B1 终端、B2 `arboard`、B3 `zspell`、B4 `syntect`/`two-face`、B5 `rfd`、B6 LaTeX 编译、B7 真实 IME、B8 Wayland、`open` crate 直接接入待审批。
- 环境限制沿用：KD-ENV-04 Xvfb XTest 鼠标不产生 XI2 `ButtonPress` → 真实鼠标点击/拖拽/右键/tooltip 记 `NOT VERIFIED`；KD-ENV-06 共享 target 跨 worktree 污染 → `flock /tmp/ct-cargo.lock` 串行 + 必要时仅清 `ct-editor` 旧产物。
- 截图口径沿用 M8/M9：Xvfb 1280×800x24 + openbox，client `1280×780` + `windowmove 0 0`，整屏 1280×800 含完整标题栏与状态栏；`out/ui-baseline/rustct/` 存帧并更新 `manifest.sha256`（保留既有 M8/M9 15 条，追加 M10 帧）。

## 4. Parity matrix 映射与遗留项（M10 目标行）

| parity 行 | 现状 → M10 目标 | 主要来源/遗留 |
| --- | --- | --- |
| 6.5 字符格式全套 | logic-only → implemented（粗/斜/下划线/删除线/等宽/上下标/字号/前后景色/背景/链接经命令接线 + 现场生效） | KD-ED-02、KD-BR-01/02/09/10；颜色/上下标是否可经 gpui-rich `SetInlineStyle`/`RichCommand` 完整映射以实测为准，缺口登记 |
| 6.6 段落格式 | logic-only → implemented（对齐/标题/缩进/软换行/段首退格合并等经命令与 `paragraph_edit` 接线） | KD-ED-03、KD-ED-05 |
| 6.8 剪贴板富文本 | blocked 保持（不引入 `arboard`）；进程内富文本/表格单元格复制粘贴走 gpui-rich 内建 | KD-T9.3-02、KD-CB-01..05 |
| 6.9 多节点分节编辑 | 保持 logic-only（范围外/M9 遗留，登记） | KD-ED-10 |
| 6.10 拼写检查 | blocked 保持 | KD-ED-08 |
| 6.11 大小写转换 | missing → implemented（Lower/Upper/Toggle 经 `rich_ops`/命令接线） | 上游 `ct_actions.cc` 语义 |
| 6.12 去尾空格/空格替换 Tab | logic-only → implemented（`rich_ops`/命令接线 + 往返） | — |
| 7.1 只读表格渲染 | implemented → 补保真（重/轻表列宽/边框/表头背景/格内富文本） | KD-RO-07/12、KD-BR-05/08 |
| 7.2 表格编辑服务 | logic-only → implemented（行列增删/上下移动/列宽调节/单元格导航/属性入口语义，菜单命令 ID 接线；12 条动作按现有注册表） | KD-ED-05、T9.2 缺 8 条树动作中与本波相关的说明 |
| 7.3 单元格内编辑 / Tab 跨格导航 | missing → implemented（真实 GPUI 表格格内编辑 + Tab/Shift+Tab 导航 + 保存往返） | gpui-rich table views；鼠标点击受 KD-ENV-04 限制 |
| 8.1 只读代码框渲染 | implemented → 补保真（语言标签/等宽/宽高近似） | KD-RO-01/11、KD-BR-04 |
| 8.2 语法高亮 | blocked 保持（不引入 `syntect`） | B4 |
| 8.3 行号槽/括号高亮 | missing → 仍登记缺失/后续（无 gpui-rich 可逆载体） | KD-ED-04；M11/M12 首选项联动 |
| 8.4 代码框编辑 | logic-only → implemented（编辑文本/语言、进出、宽高近似的命令入口与往返；载入/保存文件 blocked B5，内容复制走内建） | KD-ED-04、KD-BR-04 |
| 8.5 代码执行 | missing → 保持（终端 B1 blocked） | B1 |
| 9.1 只读 PNG 内嵌图 | implemented → 补保真（alt/尺寸/对齐/链接） | KD-BR-06/09 |
| 9.2 只读锚点 | implemented → 锚点三态可见渲染（折叠/展开/普通）与编辑命令 | KD-ED-06、KD-RO-08 |
| 9.3 嵌入文件只读标签 | implemented → 可见标签/占位、重命名/另存语义入口（真实打开 B5/打开外链待审批登记） | KD-ED-06、KD-RO-03 |
| 9.4 破损图片占位/外链图片 | missing → 破损占位实现；外链加载按无网络/无新依赖登记 NOT VERIFIED/缺失 | KD-HTML-02、RO 说明 |
| 9.5 对象编辑服务 | logic-only → implemented（图片属性/旋转裁剪降级、锚点编辑/复制链接、嵌入文件重命名/另存、LaTeX 编辑、链接编辑、标签链接等命令入口与语义层；属性对话框 M11） | 29 条对象动作按注册表接线，实际可执行范围记录 |
| 9.6 外部链接派发 | logic-only → 部分实现（Web/Node/File/Fold 链接在编辑器内 `OpenLink`/`LinkActivated` 事件路由到既有 `navigation.rs`/`ShellApp` 处理器；外部进程 spawn 沿用不真实打开/open 待审批登记） | KD-NAV-01、KD-NAV-03、KD-ED-06 |
| 9.7/9.8 链接/对象属性对话框 | missing 保持（M11） | — |
| 10.1 只读列表呈现 | logic-only → implemented（无序/有序/待办三态可见项目符号/复选框/编号与缩进层级，真实 GPUI 渲染） | gpui-rich list 块能力核验；缺口登记 |
| 10.2 列表编辑 | logic-only → implemented（切换列表类型/缩进/反缩进/编号重排/软换行/退出经命令接线 + 往返） | KD-ED-03 |
| 10.3 待办复选框点击切换 | missing → implemented（键盘命令 `ToggleChecklistItem` + 真实可见状态；鼠标点在 KD-ENV-04 下 NOT VERIFIED） | KD-ED-03 |
| 11.1 只读 LaTeX 块呈现 | logic-only → 可见降级占位（标签/原文/等宽可见，不编译） | KD-RO-02 |
| 11.2 LaTeX 编译 PNG | blocked 保持（B6） | KD-HTML-02、KD-ED-06 |

## 5. 任务拆分、Owner、分支、AU、写域

| 任务 | Owner | 分支/worktree | AU | 目标与写域 |
| --- | --- | --- | --- | --- |
| T10.1 | A0 | `reimpl` | 2 | 规格/任务卡/依赖核对/parity 映射冻结 + `status.json`/`gate.sh M10`（本任务） |
| T10.2 | W1 | `agent/T10.2` / `out/worktrees/T10.2` | 5 | **桥与往返保真**（ct-editor）：`bridge_forward.rs`、`bridge_reverse.rs`、`bridge.rs`（必要处）、`render/table_grid.rs`；新建 `ct-editor/tests/bridge_rich.rs`。表格重/轻/列宽/表头/格内富文本、CodeBox、列表/待办、图片/锚点/嵌入文件/LaTeX/链接的 core↔rich 保真与往返测试。 |
| T10.3 | W2 | `agent/T10.3` / `out/worktrees/T10.3` | 5 | **可编辑富内容命令面与真实控件交互**（ct-editor）：`render/editable.rs`、新建 `rich_edit.rs`、`ct-editor/tests/rich_edit.rs`。在 `EditablePane` 上暴露表格/代码框/列表/待办/图片缩放/链接/对象命令的 ct-ui 友好 API（全部走 `dispatch_command` 用户门控），含表格定位上下文、代码块语言、checklist 切换、链接设置、选区/块定位与命令结果；依据 gpui-rich 原生能力，不重造控件、不绕 policy。 |
| T10.4 | W3 | `agent/T10.4` / `out/worktrees/T10.4` | 5 | **只读富内容渲染补齐**（ct-editor）：`render/builder.rs`、`render/model.rs`、`render/style_map.rs`；新建/增量 `ct-editor/tests/render_rich.rs`。重/轻表格边框/表头/列宽/格内富文本、代码框等宽/语言标签、列表/待办可见字形、LaTeX/锚点/嵌入文件/破损图片占位与链接样式；与 `ReadonlyPane` 真实 GPUI 渲染一致。 |
| T10.5 | W1 | `agent/T10.5` / `out/worktrees/T10.5` | 5 | **字符/段落格式与文本转换命令层**（ct-ui）：新建 `crates/ct-ui/src/rich_ops.rs`、`crates/ct-ui/tests/rich_ops.rs`。display-free `RichAction`/`RichOpError`/`apply_rich_action` 等，把字符格式（粗/斜/下划线/删除线/等宽/上下标/字号/前后景色/背景/链接/清除）、段落格式（对齐/标题/缩进/软换行/换行合并）、文本转换（大小写 Lower/Upper/Toggle、去尾空格、空格替换 Tab）以及表格/代码框/列表/对象命令 ID 映射为可调用操作；复用 `ct-editor` 既有 `char_format`/`paragraph_edit`/`table_edit` 等纯逻辑与 `RichCommand`，不新增依赖；不改 `app.rs`/`commands.rs`/`wiring.rs`（留给 T10.6 接线）。 |
| T10.6 | W1 | `agent/T10.6` / `out/worktrees/T10.6` | 6 | **主窗集成与端到端证据**（ct-ui）：在 T10.2–T10.5 合并后的 `reimpl` 上接线 `app.rs`/`lib.rs`/`main.rs`/`commands.rs`/`wiring.rs`/`keys.rs`/`statusbar.rs`（按需）、增量 `crates/ct-ui/tests/*`、新建 `crates/ct-ui/scripts/m10_e2e.sh`。菜单/命令/快捷键真实执行富内容动作、状态栏提示、保存重开持久化、链接/锚点/嵌入文件事件路由；真实 Xvfb 端到端（表格单元格导航/增删行列、代码框/语言、列表/待办切换、图片/对象/LaTeX 可见、格式/段落/文本转换、保存重开、查找替换回归）；固定 1280×800 截图 `T10.1-rich-edit-1280x800-zh.png`、`T10.2-table-edit-1280x800-zh.png`、`T10.3-objects-format-1280x800-en.png`（可调整，最终在 report 列出）并更新 `manifest.sha256`（保留 M8/M9 15 条，新增 M10 帧不入库）。 |

**写域隔离**：T10.2/T10.3/T10.4 写不同 `ct-editor` 文件，T10.5 只新建 `ct-ui/src/rich_ops.rs` + 测试，T10.6 独占其余 `ct-ui` 接线文件与脚本/报告。禁止改 `ct-core`/`ct-search`/`ct-storage`/`Cargo.toml`/`Cargo.lock`/`status.json`/`scripts/**`/`known-diffs.md`/`fixtures`。如确需他域 API，在 handoff 登记由 A0/T10.6 处理。

## 6. 接口契约（冻结，名称以 worker 最终实现为准并在 handoff 列清）

- **T10.2**：保持 `core_to_rich(&NodeContent) -> RichDocument`、`rich_to_core(&RichDocument) -> NodeContent` 签名；新增（内部/测试可见）`RoundtripReport` 或测试断言；`bridge_rich` 记录各对象往返等价项与已知不可逆项；不得引入 panic/unwrap。
- **T10.3**：在 `ct_editor::EditablePane` 上新增/扩展（全部经 `dispatch_command`）：
  - 表格：`table_insert(rows, cols, with_header)`、`table_insert_row(after)`、`table_delete_row`、`table_insert_column(after)`、`table_delete_column`、`table_set_columns(Vec<ColumnSpec>)`、`table_navigate_cell(forward)`、`table_merge_cells`、`table_split_cell`（签名以 `gpui-rich` 命令可表达为准，加 `cx`）。
  - 代码框：`toggle_code_block`、`set_code_block_language(Option<String>)`、`copy_code_block(BlockId)`。
  - 列表/待办：`toggle_list(ListKind)`、`toggle_checklist_item(BlockId)`、`indent`/`outdent`。
  - 对象/链接：`resize_inline_image(block_id, object_id, width_pt, height_pt)`、`set_link(Option<LinkTarget>)`（如 gpui-rich 类型需 re-export）、`open_link(String)`/`activate_smart_chip(...)`。
  - 块/段落：`set_heading(Option<u8>)`、`set_text_align(TextAlign)`、`toggle_blockquote`、`insert_soft_break`、`split_block`、`exit_block`、`insert_horizontal_rule`、`insert_table(...)`。
  - re-export：`ColumnSpec`、`TextAlign`、`ListKind`、`LinkTarget`（如公开）、`BlockId`、`InlineObjectId` 等 ct-ui 需要构造参数的类型（只增导出）。
- **T10.4**：`build_document(&CoreDocument, NodeId) -> Option<RichDocument>` 签名保持；不破坏 `ReadonlyPane` API/行为；`RenderObject`/`RenderBlock` 新增字段需默认值并保持旧测试通过。
- **T10.5**：`ct_ui::rich_ops`（新建）：`RichAction`（字符格式/段落/文本转换/富内容命令 ID 分类枚举，覆盖 `commands.rs` 中真实富内容命令 ID 并返回 `Option<RichAction>`/`classify_command_id`）、`RichOpError`（Unsupported/NoDocument/NoSelection/Core 等）、`apply_rich_action(&mut ShellState? / &mut EditableSession? ...)` —— 不依赖 GPUI Entity，设计为纯决策/映射层（如 `RichIntent{Command(RichCommand), TextTransform(TextOp), ...}`），由 T10.6 用 `EditablePane` 执行；同时封装文本转换纯函数（大小写/trim/空格↔Tab）与直接可测用例。
- **T10.6**：保持 `ShellApp::document() -> Option<&Document>` 兼容；启动期 `install_editor_keybindings` 保持一次；`m10_e2e.sh` 可复跑并幂等更新 manifest（保留非 M10 条目）；报告/验证含真实退出码、测试计数、耗时、受限项。

## 7. 验收与 Gate 条件

- 每个任务：目标测试 + crate 全量 + fmt + clippy `--all-targets -D warnings`（exit 0）、无 `unsafe`、无新依赖、写域干净、单条英文 commit（不 push/merge/tag），report/handoff/verify 如实记录。
- 独立 C/AV：A0 单轮聚焦复核（PASS 或 PASS WITH NOTES 且 0 阻断）后合并 `reimpl`；T10.6 首轮若未达真实界面/端到端证据标准，A0 可退回返工。
- M10 Gate（放行前）：`cargo test -p ct-ui` 与 `-p ct-editor` 无回退；`bash scripts/check.sh` 全通过；`smoke.sh` 3s 存活；`m10_e2e.sh` exit 0 + 截图 1280×800 + manifest 校验（保留旧 15 条 + 新增 M10）；`bash scripts/gate.sh M10` clean PASS；`known-diffs.md` §4.15 汇总 M10 非阻断差异并经 AH 确认；`status.json` `gates.M10 = passed / approved_by: AH`；`gate-M10.md` 证据齐全。
- 六条完成标准与 M8/M9 相同（真实界面可见/端到端可操作/资产与文案一致/固定尺寸截图对照/门禁不降级/无 placeholder）；不可验证项如实 `NOT VERIFIED`/`RESTRICTED`/`blocked` 分组，禁止冒充。

## 8. 已知风险（候选 known-diffs，供 Gate 汇总）

- 语法高亮（B4）、LaTeX 编译（B6）、系统剪贴板（B2）、真实 IME（B7）、文件选择器（B5）、终端（B1）、拼写（B3）、Wayland（B8）保持 blocked。
- 重/轻表列宽/边框/表头背景与上游存在像素级近似；格内富文本保真取决于 gpui-rich 表格单元格模型；颜色/上下标/透明度 48→24 位等沿用 KD-BR-01/02/05/08/09/10。
- 代码框行号/括号高亮/语法高亮、宽高单位语义缺口（KD-ED-04、KD-RO-11）留后续。
- 鼠标点击/Tab 焦点/拖拽/右键/tooltip 受 KD-ENV-04 限制 → handler/单测 + NOT VERIFIED。
- 属性对话框/右键菜单/查找对话框/首选项完整联动归 M11；主题/i18n 全量归 M12。