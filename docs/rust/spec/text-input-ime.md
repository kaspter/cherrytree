# 文本输入 / 选区 / IME 规格（T5.3，v1.0 A 阶段定稿）

> 阶段：M5 编辑波次 A 阶段。本规格冻结**选区模型、输入路径、策略门禁、IME 降级范围与测试/冒烟判据**；T5.1 文档桥 API 尚未合入，桥面依赖标注 `[T5.1-ALIGN]`，待 T5.1 合入后由 B 对齐。
> 取证基线：gpui-rich 0.1.0-pre.3（`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-rich-0.1.0-pre.3/src/`）、gpui-kit 0.10.0、gpui-pre 0.3.12、zed-xim 0.4.0-zed；IME 环境实测见配套 spike `docs/rust/spikes/linux-ime-input.md`。
> 关联规格：`editor-transactions.md`（T5.2 事务/分组）、`readonly-render.md`（M4 只读边界）、`core-model.md`（scalar 偏移与锚定对象）。

## 1. 范围与边界

**覆盖**：

- 文本输入路径（键盘字符输入、粘贴、删除、选区替换）；
- 选区模型：caret/range、区块位置、亲和性（affinity）、混排选区；
- 偏移换算：UTF-16 code unit ↔ Unicode scalar ↔ UTF-8 byte 的归属层；
- IME 预编辑（preedit）与提交（commit）状态接线、与 History 的解耦；
- 策略门禁：可编辑/只读策略下的输入拒绝路径；
- Linux IME 可用性判定与降级策略、测试/冒烟判据。

**不在范围**：

- 具体编辑命令（格式/段落/列表/表格/图片，T5.4–T5.8）；剪贴板富文本/图片/文件格式（T5.9）；拼写检查（T5.10）。

## 2. 选区模型

### 2.1 位置与选区类型（gpui-rich `model/selection.rs`）

- `DocPos { block_id, offset, path }`：`top_level/leaf_block_id/top_level_block_id` 派生访问器；`offset` 为块内 scalar 偏移。
- `Affinity`：跨行/边界位置的上下行亲和性。
- `DocumentSelection::caret / is_collapsed`；`SelectionValue<T>::uniform / is_mixed`：跨块混排选区标记。
- 选区方向：锚点（anchor）与游标（cursor）分离；折叠选区 = caret。

### 2.2 偏移口径与换算归属层

- core 口径：字符偏移 = **Unicode scalar 个数**（`core-model.md:211`）；锚定对象按 `char_offset` 非降序。
- gpui-rich 视图侧 `EntityInputHandler` 接口按 **UTF-16 code unit** 交换区间（`text_for_range` / `selected_text_range` 内部做 UTF-16↔UTF-8 换算，见 `gpui/view/input.rs`）。
- **归属约定**：scalar↔UTF-16↔byte 换算封装在桥层/视图适配层，core 只接收 scalar 偏移；txn 与命令层不重复实现换算。`[T5.1-ALIGN]`
- 锚定对象位置：选区落在锚定对象边界时，亲和性与插入位置按 `core-model.md` 锚定不变量处理；不允许把锚定对象拆进文本区间。

### 2.3 选区可见性与焦点

- 编辑视图聚焦时显示 caret/选区；失焦保留选区、隐藏高亮；滚动跟随 caret。
- 节点切换/文档替换后选区重置（gpui-rich `replace_document` 语义，见 T5.2 规格 §3）。

## 3. 输入路径

### 3.1 输入处理 trait（gpui-pre 0.3.12 `src/input.rs`，gpui-rich 视图实现）

`RichDocumentView` 实现 `EntityInputHandler`，方法集（取证位置 `gpui-rich/src/gpui/view/input.rs`）：

| 方法 | 职责 |
| --- | --- |
| `text_for_range(range)` | 取区间纯文本（内部 UTF-16 换算） |
| `selected_text_range()` | 当前选区区间 |
| `marked_text_range()` / `unmark_text()` | IME 预编辑标记区间 |
| `paste()` | 剪贴板内容落入选区 |
| `replace_text_in_range(range, text)` | 区间替换（普通输入/删除） |
| `replace_and_mark_text_in_range(..)` | 替换并标记预编辑区间 |
| `bounds_for_range` / `selection_bounds_for_range` | 选区/区间屏幕包围盒（定位候选窗） |
| `character_index_for_point` | 点位 → 字符位置（鼠标选择） |
| `set_selected_text_range` | 程序/输入法设置选区 |
| `text_length_utf16()` | 文本 UTF-16 长度 |
| `accepts_text_input()` / `text_input_configuration()` / `text_input_editable_range()` | 输入能力与可编辑区间查询 |

### 3.2 普通输入链路

1. 键盘字符事件 → `replace_text_in_range`；
2. 退格/删除 → 选区或 caret 邻位删除（删除分组见 T5.2 §5.1）；
3. 选区非空时输入 = 替换选区内容；
4. 粘贴 → `paste()`，富文本/纯文本格式判定归 T5.9，本任务只保证链路接通。

### 3.3 IME 预编辑与提交

- 预编辑状态存于视图 `ime_preedit: ImePreedit { block_id, replace_range: Range<usize>, text, selected_range }`，与 `Document` / `History` 分离（`gpui/view.rs`、`input.rs`）。
- preedit 期间：`marked_text_range` 标记当前候选区间；preedit 文本不构成独立 undo 步；**commit 落定后才作为一次输入动作进入 History**（合并规则见 T5.2 §5）。
- 候选窗定位：`bounds_for_range` / `selection_bounds_for_range` 提供 caret 包围盒；本机候选窗由 IME 后端自身绘制（XIM 协议回调）。
- 预编辑态被节点切换/文档替换打断时，丢弃未提交 preedit，不回写 core。

## 4. 策略门禁

### 4.1 策略预设（`model/command.rs`）

- `InteractionPolicy::viewer()`：只读，`editing.enabled=false`；阅读侧选择/复制可用。
- `InteractionPolicy::editable()`：全编辑（`editing.enabled=true`，各子特性按 `EditingFeatures`）。
- `InteractionPolicy::static_preview()`：阅读与编辑交互均关闭。
- 子特性 `EditingFeatures { enabled, formatting, tables, history, input_rules, plain_paste, rich_paste, inline_objects, image_resize, checklist_toggle, components, anchors, find_replace }`；父级关闭屏蔽子级，重新打开恢复子值。

### 4.2 拒绝路径（冻结）

- 只读策略 / 只读节点：字符输入、替换、粘贴、删除均拒绝；`accepts_text_input()` 返回 false；视图不进入可编辑焦点态。
- 只读策略下选区仍可建立（选择/复制），但不产生写入命令。
- `CommandSource::Programmatic` 绕过用户门禁，**不是权限边界**；程序化写入与用户写入的隔离由 T5.2 非记录槽承担。
- 现有只读 pane 参照：`crates/ct-editor/src/render/pane.rs` `ReadonlyPane` 用 `ViewConfig::default().with_policy(InteractionPolicy::viewer())`；可编辑 pane 换 `editable()` 策略，装配模式复用 `new_with_config` / `replace_document` / 事件订阅接线。

## 5. IME 规格与降级策略

### 5.1 后端机制（取证结论）

- gpui-pre Linux/X11 仅接入 **XIM** 后端：`gpui-pre-linux-0.3.12/src/linux/x11/xim_handler.rs`（`XimHandler` 连接/IC 创建/preedit/commit 回调）；XIM 客户端库 `zed-xim-0.4.0-zed`（`src/x11rb.rs:400`）。
- XIM 服务名解析：优先 `XMODIFIERS`（剥 `@im=` 前缀），否则取根窗口 `XIM_SERVERS` 属性原子列表（`x11rb.rs:423–425`）。
- gpui-pre 未接入 ibus/dbus 文本-input 协议、fcitx5 dbus-frontend 或 fcitx4/ibus frontend 直接对接。

### 5.2 沙箱实测结论（详见 spike）

- 沙箱 `DISPLAY=:99.0`（Xvfb）；`XMODIFIERS/GTK_IM_MODULE/QT_IM_MODULE/INPUT_METHOD` 未设置；`fcitx5` 守护进程在跑（PID 377），中文词库包已装，但 fcitx5 **未安装 XIM frontend addon**，根窗口无 `XIM_SERVERS` 原子；无 ibus 安装。
- 结论：**沙箱内 CJK 输入法不可用**；可用范围限于键盘直入的拉丁/ASCII 字符；preedit 候选交互在本环境未验证。
- 降级约定：
  1. IME 连接失败不 panic、不阻塞窗口启动；输入回退到直接字符路径；
  2. preedit 不可用时，视图侧 `marked_text_range` 为空，普通输入/选区/复制不受影响；
  3. 真机/有 XIM 服务的环境（fcitx5-xim addon 或 ibus XIM 桥）需在 T5.3 B 阶段或 M5 冒烟补验，结论回填 spike；
  4. 不新增三方 IME 依赖；不在 ct-editor 层自绘候选窗或自接 fcitx5 dbus 协议。

### 5.3 环境变量与启动要求

- 应用启动需继承 `XMODIFIERS=@im=<server>` 等环境变量；gpui-pre 按 §5.1 解析。沙箱内若补验 XIM，需显式导出对应变量与 `DBUS_SESSION_BUS_ADDRESS`（spike §命令）。
- locale：`en_US.UTF-8`（已就绪）；XIM 连接所需 locale 支持在真机补验清单内。

## 6. 模块 / API 假设

> 签名待 T5.1 桥合入后 B 对齐（`[T5.1-ALIGN]`）。

- 模块：可编辑 pane 落在 `crates/ct-editor/src/`（参照 `render/pane.rs` 装配）；输入/选区适配不另起直连 `gpui` 的模块。
- 假设类型：
  - `EditablePane`：`Entity<RichDocumentView>` 包装；`new(document, node_id, cx)` 用 `InteractionPolicy::editable()`；`show_node` 经 `replace_document`；选区/焦点事件出口。
  - 选区查询：`selection() -> Option<DocumentSelection>`、`caret() -> Option<DocPos>`；命令侧只读查询。
  - 输入门禁：`accepts_input() -> bool` 桥接视图 `accepts_text_input()`。
- 桥面依赖：core↔rich 内容映射、节点→视图缓存、选区/锚定对象落点回写。
- 不向 core 暴露 GPUI 选区/IME 类型。

## 7. 测试与冒烟判据

### 7.1 单元测试（合成文档，无显示环境）

| # | 场景 | 预期 |
| --- | --- | --- |
| T5.3-1 | 选区构造：caret / 折叠 / 区间 / 跨块混排 | `is_collapsed`、`uniform/is_mixed`、anchor/cursor 分离正确 |
| T5.3-2 | 点位/区间 → 屏幕包围盒换算 | 边界返回合理包围盒；空区间不 panic |
| T5.3-3 | UTF-16 ↔ scalar 偏移往返 | 含非 BMP 字符（emoji/扩展汉字）往返一致；换算不落在 surrogate 半值 |
| T5.3-4 | 只读策略拒绝路径 | `accepts_text_input()` false；替换/粘贴/删除命令被拒；选区可建 |
| T5.3-5 | 选区非空输入替换 | 新文本覆盖旧选区；提交后入 History（规则见 T5.2） |
| T5.3-6 | preedit 状态隔离 | preedit 期间不产生 undo 步；打断后丢弃未提交文本；commit 后一次入栈 |

### 7.2 Linux 输入法冒烟（任务卡原话口径）

- **可用则 PASS**：在具备 XIM 服务的环境启动可编辑 pane，切换中文输入法，输入一段拼音候选并 commit，断言中文落入选区、undo 可回退、preedit 标记区间正确。
- **不可用记录 spike 结论**：当前沙箱 IME 不可用（见 `spikes/linux-ime-input.md`），冒烟记为降级通过；不把“沙箱不可用”误报为代码缺陷，也不编造已验证的 CJK 输入结果。
- 冒烟命令与观测项在 B 阶段补录到本规格 §7.2；环境前置条件（XIM 服务、环境变量、locale）逐条列出。

## 8. 风险 / 未决项（OBS）

- **OBS-1**：T5.1 桥面未合入：可编辑 pane 装配、选区回写、偏移换算归属层签名均为假设；B 开工前核对 T5.1 定稿，冲突回填 §6。
- **OBS-2**：gpui-pre XIM 在 fcitx5-xim / ibus XIM 桥真机环境的行为未验证；候选窗位置、preedit 高亮、组合键（Ctrl+Space 切换）冒烟结果回填 spike。
- **OBS-3**：非 BMP 字符（emoji、家庭组/ZWJ 序列）的 gpui-rich 偏移与锚定行为需 B 阶段用 T5.3-3 用例核对；异常序列按不可编辑边界降级，不 panic。
- **OBS-4**：多输入法/多引擎并存时的 `XMODIFIERS` 与根 `XIM_SERVERS` 选择顺序，以 zed-xim 实现为准；B 阶段复核 `x11rb.rs` 解析顺序。
- 无需要 AH 立即决策项；新增依赖、降级范围放宽、策略变化按计划 §8.4 升级。

## 9. B 阶段回填（T5.3 实现落点）

> 本节为 B 实现回填，不改动 §1–§8 冻结契约；`[T5.1-ALIGN]` 项待桥定稿后复核。

### 9.1 落地范围

- `crates/ct-editor/src/selection.rs`：`DocPos { block, offset }`、`Affinity`、
  `TextSelection { anchor, focus, affinity }`、`resolve_pos`；折叠/跨块混排/有序端点/
  包含判定。
- `crates/ct-editor/src/offsets.rs`：scalar ↔ UTF-16 code unit ↔ UTF-8 byte 换算；非 BMP
  字符回贴到所属 scalar；越界钳制。
- `crates/ct-editor/src/text_input.rs`：`TextInputService` + `EditPolicy` 门禁；
  替换/删除/纯文本粘贴/preedit 生命周期；`EditOutcome` 回传 `Typing`/`Deleting`/`Atomic`
  分组提示。
- `crates/ct-editor/src/ime.rs`：`TextInputHost` trait、`HeadlessIme` 占位、`ImeStatus`、
  `ScreenRect`；不开 X 连接、不引 IME 依赖、不自绘候选窗。

### 9.2 与 A 阶段假设的对齐

- A1 选区模型：落地，`DocPos` 以 core 块下标 + 块内 scalar 寻址；gpui-rich
  `DocumentSelection` 的 table-grid 变体不在本层纯逻辑范围。
- A2 偏移归属：scalar↔UTF-16↔byte 封装在 `offsets.rs`（适配层），core 只收 scalar。
- A3 输入路径：`replace_text_in_range` / `replace_and_mark_text_in_range` / `paste` /
  选区查询以纯函数形态落地；真实视图 trait 方法签名待 T5.1 桥对齐 `[T5.1-ALIGN]`。
- A4 门禁：`Editable`/`Viewer`/`StaticPreview` 三态落地；`Programmatic` 未作为权限豁免。

### 9.3 占位 / 降级出口

- 可编辑 GPUI pane、选区回写、鼠标点位选择、caret 滚动跟随：未在 headless 实现，属
  T5.1/pane 适配器。
- 真实 XIM preedit/commit 回调与候选窗包围盒：`HeadlessIme` 返回 `Unavailable` 与
  `None`；真机行为待 OBS-2 补验。
- v1 文本手术在纯逻辑目标上把受影响块重建为纯文本 span，擦除区内联样式丢失；
  富文档样式保留归 T5.1/pane 适配器（候选 KD）。

### 9.4 OBS 状态

- OBS-1：仍开放，待 T5.1 桥定稿核对可编辑 pane 装配与选区回写签名。
- OBS-2：仍开放，沙箱无 XIM 服务，未做真机候选窗冒烟。
- OBS-3：非 BMP 换算已由 T5.3-3 用例覆盖；富文档锚定行为待视图层复核。
- OBS-4：仍开放，待 live XIM 环境核对 `XMODIFIERS` / `XIM_SERVERS` 解析顺序。
