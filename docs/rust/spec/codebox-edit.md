# T5.6 代码框编辑规格（M5 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 T5.6「代码框编辑」在 `crates/ct-editor` 的行为口径、数据模型、公开 API 草案与测试矩阵；上游行为以 `out/oracle-src/src/ct/` 源码为准，引用处注明文件与行号。
> 阶段边界：本文件是 **A 阶段规格**；T5.1 文档桥尚未合入，所有跨越 bridge 的接口均为假设（§9），B 阶段落地后回填。本任务不改产品代码、不改 core/storage/format/testkit，不新增三方依赖。
> 上游取证基线：`dec99b4a`（`reimpl` 最新）对应的 oracle 快照；本规格不逐行翻译上游 C++，只冻结行为等价口径。
> 关联规格：`readonly-render.md` §4.2/KD-RO-01/11（M4 只读降级）、`editor-transactions.md`（T5.2 事务/分组）、`text-input-ime.md`（T5.3 文本/选区/IME 原语）、`table-edit.md`（T5.7 同构对象编辑口径）。

## 1. 范围与依赖边界

### 1.1 本任务覆盖

- 代码框对象的插入入口、进入/退出编辑、焦点与只读拦截；
- 框内文本编辑、换行、选区/复制（复用 T5.3 文本层）；
- 语法语言标签、行号、括号高亮、宽高/单位/自动 resize、折行等字段的编辑口径与 v1 降级边界；
- 代码框属性修改、宽高步进调整、删除（保留/不保留文本）；
- 与 T5.1 桥、T5.2 事务、T5.3 文本层的接口假设。

### 1.2 本任务不覆盖（归属其他任务，禁止夹带）

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| 编辑事务、撤销/重做粒度 | T5.2 | 框内打字与属性/尺寸动作分组由 txn 层承担；本任务只产出变更请求 |
| 文本输入/选区/IME/光标移动 | T5.3 | 框内光标高亮、选区、输入法复用 T5.3 原语 |
| 剪贴板格式（富文本/图片/文件） | T5.9 | 框内纯文本复制/剪切走 T5.9；本任务不实现序列化格式 |
| 代码执行（运行/调试代码） | v1 不开放 | 上游 `_exec_code`（`ct_actions_others.cc:572`）spawn 子进程；v1 不接线执行按钮，登记 OBS-06 |
| 代码框从文件加载 / 存为文件 | T5.9 / 后续 | 上游 `codebox_load_from_file` / `codebox_save_to_file`（`ct_actions_others.cc:665/680`）；v1 不实现文件 IO 落盘 |
| 表格/图片/锚点/嵌入/LaTeX 对象编辑 | T5.7 / T5.8 | 见各自规格 |
| 语法高亮引擎引入（syntect/tree-sitter 等） | OBS-01 决策门 | v1 不新增三方依赖；语言名仅作标签 |

### 1.3 上游取证清单

- [S] `ct_codebox.h:54–125`：`CtCodebox` 构造参数、宽高步进/下限常量（`CB_WIDTH_HEIGHT_STEP_PIX=15`、`CB_WIDTH_HEIGHT_STEP_PERC=9`、`CB_WIDTH_LIMIT_MIN=40`、`CB_HEIGHT_LIMIT_MIN=30`）、属性 setter。
- [S] `ct_codebox.cc:34–125`：`CtTextCell` 插入/擦除/标记信号接线与脏标记；`:134–151` 语法语言判定；`:156–230` 构造、滚动策略、工具条；`:293–315` 折行/滚动策略；`:335–346` 宽高应用；`:352–360` 高亮开关；`:384–400` 行号/宽高/括号高亮 setter；`:420–470` 键位（Ctrl+Space 退出、Ctrl+/-/0 缩放、Tab 列表缩进）。
- [S] `ct_actions_edit.cc:198–230`：`codebox_insert`（选区文本入框、默认值取配置）；`ct_actions_others.cc:549–566` 属性对话框；`:694–755` 宽高步进；`:494–534` 剪切/复制/删除/保留文本删除。
- [S] `ct_dialogs_anch_widg.cc:406–470`：代码框属性对话框（plain/自动 + 语言选择、宽高 1..10000、像素/百分比宽度单位）。
- [S] `ct_config.h:196–204`：`codeboxWidth=500`、`codeboxHeight=100`、`codeboxWidthPixels=true`、`codeboxLineNum=false`、`codeboxMatchBra=true`、`codeboxSynHighl=plain-text`、`codeboxAutoResizeH=true`、`codeboxAutoResizeW=false`、`codeboxWithToolbar=true`；`ct_config.h:142` `lineWrapping=true`；`ct_config.h:302` `autoSynHighl=sh`。
- [T] core 模型：`crates/ct-core/src/anchor.rs:91–111` `CodeBox { char_offset, justification, text, syntax, width, height, width_in_pixels, highlight_brackets, show_line_numbers }`。
- [T] 现有只读渲染：`crates/ct-editor/src/render/model.rs:37–50`（`RenderObject::CodeBox` 投影）、`render/builder.rs`；gpui-rich 能力见 §5。

## 2. 上游代码框模型与字段

### 2.1 持久化字段（与 core 一一对应）

| core 字段 | 上游来源 | 口径 |
| --- | --- | --- |
| `text` | `codebox.txt` / XML 文本节点 | 框内全部代码文本；`\n` 换行 |
| `syntax` | `codebox.syntax` / XML `syntax_highlighting` | 语言规格 id；`plain-text` / `table-cell-text` / `custom-colors` 为非高亮标识（`ct_const.h:60–62`） |
| `width` / `height` | `codebox.width/height` / XML `frame_width/frame_height` | 尺寸数值；宽度单位由 `width_in_pixels` 决定 |
| `width_in_pixels` | `codebox.is_width_pix` / XML `width_in_pixels` | true=像素，false=相对父文本宽百分比 |
| `highlight_brackets` | `codebox.do_highl_bra` / XML `highlight_brackets` | 括号匹配高亮开关 |
| `show_line_numbers` | `codebox.do_show_linenum` / XML `show_line_numbers` | 行号槽开关 |
| `justification` | `codebox.justification` | 水平对齐；偏移 `char_offset` 由锚定对象位置维护 |

### 2.2 上游行为要点

- **插入**（`ct_actions_edit.cc:198–230`）：节点须为富文本且非只读；若当前有选区，选区文本作为代码框内容；对话框确认后删除选区并在 caret 处插入；默认宽高/单位/语言/行号/括号开关取 `codebox*` 配置。
- **属性修改**（`ct_actions_others.cc:549–566`）：对话框先回读当前框值进配置，确认后写回 `syntax/width/height/width_in_pixels/show_line_numbers/highlight_brackets`，`update_window_save_needed(nbuf, new_machine_state)` 推一次机器状态快照。
- **宽高步进**（`ct_actions_others.cc:694–755`，`ct_codebox.h:57–61`）：
  - 宽度像素步进 `+15/-15`，下限 40；宽度百分比步进 `+9/-9`，下限 9，上限 100；
  - 高度仅像素步进 `+15/-15`，下限 30；
  - `codeboxAutoResizeW/H` 开启时以当前分配尺寸为基准再步进；
  - 每次步进 `update_window_save_needed(nbuf)`。
- **折行与滚动**（`ct_codebox.cc:293–315`）：`codeboxAutoResizeW` 或 `!lineWrapping` → 不折行；否则按词/字符折行；自动 resize 关闭时滚动条 AUTOMATIC，开启时 NEVER。
- **键位**（`ct_codebox.cc:420–470`）：Ctrl+Space 退出代码框、把焦点还给主缓冲（定位到锚点后一字符）；Ctrl+`+/-/0` 框内缩放；Tab/Shift+Tab 仅在列表段落上做缩进，纯代码框不劫持 Tab。
- **删除**：`codebox_delete`（删框及文本）、`codebox_delete_keeping_text`（删框保留文本进主缓冲）；`codebox_copy/copy_content` 走剪贴板层。

## 3. 进入 / 退出编辑与只读位置

### 3.1 进入编辑

- 点击/选中代码框 → 焦点落入框内文本缓冲；框内光标、选区、滚动由 T5.3 文本层提供。
- 上游代码框是独立 `CtTextView` 子控件；本地 gpui-rich 映射为 `CodeBlock` 块（`CodeBlockData { language }`，`gpui-rich model/block.rs:276–283`），框内编辑复用视图输入路径，不另建缓冲。
- 节点只读（`is_readonly`）：插入/属性修改/宽高调整/删除全部先过只读拦截；可看、可复制、可滚动，不可写入（口径同 `readonly-render.md` §5.2）。`[T5.1-ALIGN]` 节点只读位由桥层传入视图。

### 3.2 退出编辑

- v1 退出路径：焦点移出代码框（点击主缓冲/其他对象）即回到节点主缓冲；Ctrl+Space 快捷键行为 v1 按 OBS-04 处理（见 §12）。
- 退出时不把框内文本拼回主缓冲；代码框始终作为锚定对象存在（删除才移出）。

### 3.3 选区与焦点口径

- 框内选区复制/剪切走 T5.3 + T5.9；跨对象（代码框 ↔ 主缓冲）选区 v1 不支持，退化为各自独立选区。
- 代码框对象被选中（属性/上下文菜单目标）与框内文本选区是两个状态；`curr_codebox_anchor` 式的当前对象指针在本地由视图选择状态持有。

## 4. 文本编辑与换行

- 框内文本按 `text` 整体存于 core `CodeBox.text`；输入/删除/换行经 T5.3 落 rich 模型，再由桥层回写 `CodeBox.text`。
- 换行：`\n` 进入框内文本；不在代码框内触发段落拆分/列表缩进；Tab 字符插入为字面缩进还是列表缩进，v1 口径：**不劫持 Tab**，按普通文本插入（与上游纯代码框行为一致，列表缩进归属 T5.5）。
- 文本变更分组：连续打字按 T5.2 `Typing/Deleting` 合并；属性/尺寸/单位/行号/括号开关动作为 `Atomic` 一步。
- 空代码框允许存在（空文本）；插入后框内无内容不报错。

## 5. 语法高亮策略（v1 决策）

### 5.1 gpui-rich 现状取证

- `CodeBlockData { language: Option<String> }`：语言仅作为头部标签展示；gpui-rich 0.1.0-pre.3 **不做 token 分词/配色**，依赖树无 syntect/tree-sitter 类高亮引擎（`gpui-rich-0.1.0-pre.3/Cargo.toml` 无高亮依赖）。
- 上游 GtkSourceView 按 `syntax` 查语言管理器；`plain-text` / `table-cell-text` / `custom-colors` 关闭高亮（`ct_codebox.cc:138–151`）。

### 5.2 v1 冻结决策

1. **v1 不引入 syntect / two-face / tree-sitter 等新高亮依赖**；代码框以等宽纯文本呈现，语言名保留为标签（沿用 KD-RO-01 口径，不擅自升级）。
2. `syntax` 字段在桥层往返保留；`CodeBlockData.language` 由 `syntax` 映射（空/`plain-text` → `None` 或标签 `plain-text`，按桥实现定稿）。
3. 高亮引擎接入属决策门项（OBS-01）：若 M5 后要求配色区分，由 A0 拍板引擎选型与性能基线，另立任务；不在本任务夹带。
4. 非高亮标识 id（`plain-text` 等）在本地不触发任何配色分支，仅原样存储。

## 6. 行号显示

- 上游 `show_line_numbers` 经 `gtk_source_view_set_show_line_numbers` 控制行号槽。
- gpui-rich 代码块存在行号槽度量（`code_line_number_gutter_pt`，`layout/block.rs:642,680–696`），但 0.1.0-pre.3 **未暴露按代码框开关行号的公开配置**，默认槽宽 0（不显示）。
- **v1 口径**：`show_line_numbers` 字段在 core/render model 保留并往返；UI 行号槽 v1 关闭。是否可经 chrome metric 打开属 OBS-02；未打通前不渲染行号，不伪造行号列。

## 7. 宽高 / 单位 / 自动 resize / 折行

### 7.1 尺寸口径

| 项 | v1 口径 |
| --- | --- |
| 宽度单位 | `width_in_pixels` 原样保留；像素值 / 百分比值语义同上游：百分比 = 父文本宽 × `width/100` |
| 步进 | 像素宽 +15/-15（下限 40）；百分比宽 +9/-9（下限 9、上限 100）；高 +15/-15（下限 30）；常量与上游对齐 |
| 最小尺寸 | 宽 40、高 30（像素口径）；低于下限拒绝步进 |
| 自动 resize | `codeboxAutoResizeW/H` 配置映射到本地；v1 无上游 GtkScrolledWindow 等价自动撑高行为时，按固定尺寸 + 滚动呈现（OBS-03） |
| 折行 | v1 跟随 gpui-rich 代码块默认折行；`lineWrapping` / 自动 resize 配置映射未打通前不做上游等价折行开关（OBS-03） |
| 宽度百分比 | 百分比宽度在渲染层按父宽换算；父宽不可得时退化为固定像素宽 |

### 7.2 尺寸编辑动作

- 属性对话框口径（v1 面板可后续接 T6.1 首选项）：宽/高数值、像素/百分比切换、行号开关、括号开关、语言选择；确认后一次原子事务写回。
- 步进动作：宽+/宽−/高+/高− 四个动作；只读节点拒绝。

## 8. 括号自动高亮

- 上游 `highlight_brackets` 由 GtkSourceBuffer 匹配括号高亮；gpui-rich 0.1.0-pre.3 无括号匹配高亮能力（无配对扫描/高亮路径）。
- **v1 口径**：`highlight_brackets` 字段保留并往返；UI 不实现括号配对高亮。能力打通属 OBS-02；不做自研括号扫描器（避免引入新解析复杂度与维护成本）。

## 9. 对 T5.1 文档桥 / T5.2 / T5.3 的接口假设

> T5.1 桥（core ↔ gpui-rich 双向映射）尚在并行实现，以下为假设；bridge 合入后逐条核对，不一致回填本节并登记 KD。

1. **假设 B1**：桥提供 `CodeBox` 锚点的只读访问与「替换代码框文本 / 替换代码框属性」的变更入口；代码框编辑不直接改 core 节点结构。
2. **假设 B2**：`char_offset` 由桥层在文档重排时统一维护；本任务不自行计算锚点偏移。
3. **假设 B3**：节点只读位由桥层传入视图；本任务不自行查询节点状态。
4. **假设 B4**：框内文本层（光标/选区/IME/复制）接口签名以 T5.3/T5.9 落盘为准；本任务暴露代码框对象定位与属性变更，不持有文本缓冲。
5. **假设 B5**：T5.2 txn 提供 `Atomic` 属性/尺寸动作与 `Typing/Deleting` 合并组；非记录槽用于批量重建。
6. **B 对齐项**：桥合入后核对 `CodeBox` → gpui-rich `CodeBlock` 重建路径；核对 `syntax`/`show_line_numbers`/`highlight_brackets`/`width_in_pixels` 往返与 storage 层 T2.x 口径一致。

## 10. 公开 API 草案（`crates/ct-editor/src/codebox_edit*.rs`）

> 命名与模块划分可在不改变语义的前提下调整；签名待 T5.1 桥合入后对齐（`[T5.1-ALIGN]`）。

- 模块：`crates/ct-editor/src/codebox_edit.rs`（或 `codebox_edit/mod.rs` + `codebox_edit/actions.rs`）；`lib.rs` 追加 `pub mod codebox_edit;`。
- 类型草案：
  - `CodeBoxTarget`：定位当前选中代码框（对象 id / 块位置，桥面 `[T5.1-ALIGN]`）。
  - `CodeBoxEditService`：
    - `insert_at(caret, content: Option<&str>, config: CodeBoxDefaults)`；
    - `edit_properties(target, props: CodeBoxProps)`；
    - `resize(target, delta: SizeDelta)`（内部按像素/百分比与下限裁边）；
    - `delete(target, keep_text: bool)`；
    - `copy_content(target) -> String`（纯文本，交接 T5.9）。
  - `CodeBoxProps { text, syntax, width, height, width_in_pixels, highlight_brackets, show_line_numbers, justification }`。
  - `SizeDelta { width: Option<i32>, height: Option<i32>, unit: Pixel | Percent }`。
- 不向 core 暴露 GPUI 类型；代码框变更经桥层回写 `NodeContent.anchors`。

## 11. 测试用例矩阵（对照上游行为）

| # | 场景 | 预期 |
| --- | --- | --- |
| T5.6-1 | 插入代码框（无选区） | 空代码框落 caret 处；默认宽高/单位/语言取配置默认值；core 往返字段齐全 |
| T5.6-2 | 插入代码框（有选区） | 选区文本成为框内文本；选区被删除；插入位置在原 caret |
| T5.6-3 | 框内打字与换行 | 文本/换行正确回写；连续打字合并为一个 undo 步 |
| T5.6-4 | 属性修改（语言/宽高/单位/行号/括号开关） | 一次原子事务写回；字段往返与上游口径一致；脏标记置位 |
| T5.6-5 | 宽度步进：像素 +15/-15，下限 40 | 低于下限拒绝；百分比 +9/-9，区间 [9,100] |
| T5.6-6 | 高度步进：+15/-15，下限 30 | 低于下限拒绝 |
| T5.6-7 | 百分比宽度换算 | 渲染宽 = 父宽 × width/100；父宽缺失退化为像素宽 |
| T5.6-8 | 删除代码框 | 对象移出 anchors；文本不保留 |
| T5.6-9 | 保留文本删除 | 框移除，文本回到主缓冲对应位置 |
| T5.6-10 | 只读节点 | 插入/属性/步进/删除被拒；复制可用 |
| T5.6-11 | 空框/空文本 | 插入与渲染不 panic；往返保持空文本 |
| T5.6-12 | 非高亮语言 id 往返 | `plain-text` 等标识原样存储，不触发配色分支 |
| T5.6-13 | 桥往返：core → rich → core | `text/syntax/width/height/width_in_pixels/highlight_brackets/show_line_numbers/justification` 与 fixtures 一致（对照 `tests_read_write.cpp:647–665`） |
| T5.6-14 | 行号/括号高亮字段 | v1 UI 关闭；字段保留往返，不渲染伪造行号/高亮 |

## 12. 验收命令（B 阶段，预期 exit 0）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
cargo test -p ct-editor --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# Xvfb 冒烟（有显示环境；产物不入库）
cargo run -p ct-editor -- codebox-edit-walkthrough --fixtures crates/ct-testkit/fixtures
```

- 判据：T5.6-1..14 纯函数/桥往返用例全通过；fixtures 打开/切换无 panic；只读节点不可编辑；不改 core/format/storage/testkit/fixtures/scripts/status/known-diffs；无新增三方依赖、无 `unsafe`、不直连 `gpui`。

## 13. OBS / 待 A0 决策项

| 编号 | 事项 | 现状 | 待决策 |
| --- | --- | --- | --- |
| OBS-01 | 语法高亮引擎接入 | v1 纯等宽 + 语言标签；gpui-rich 无高亮能力 | A0 决定 M5 是否引入 syntect 类引擎；选型/性能基线另立任务 |
| OBS-02 | 行号槽 / 括号匹配高亮 | gpui-rich 未暴露开关；字段保留 | B 阶段复核 chrome metric 可打通性；不可达则登记降级后续波次 |
| OBS-03 | 自动 resize / 折行等价行为 | 依赖 GtkScrolledWindow 语义；本地无等价物 | B 阶段 Xvfb 走查后定固定尺寸+滚动或补齐策略 |
| OBS-04 | Ctrl+Space 退出焦点、Ctrl+/-/0 框内缩放 | 上游键位；本地焦点/缩放原语待 T5.3/T4.1 定稿 | B 阶段按 gpui-rich 焦点与缩放能力落地，缺失降级 |
| OBS-05 | 代码框属性对话框 UI | 上游 Gtk 对话框；本地面板归 T6.1 首选项/动作层 | v1 动作可调用，面板接线后续波次 |
| OBS-06 | 代码执行（run/debug）、加载/存为文件 | 上游 spawn 子进程 / 文件 IO | v1 不开放；是否纳入后续波次由 A0 拍板 |

## 14. B 阶段回填（2026-12-27，基线 `674b0367`，含 T5.1 bridge）

- **实现落点**：`crates/ct-editor/src/codebox_edit.rs`；服务 `CodeBoxEditService`
  纯逻辑作用于 `NodeContent`；`CodeBoxTarget` 为 anchors 索引；测试 `tests/codebox_edit.rs`。
- **B1（桥变更入口）**：T5.1 桥为纯函数 core↔rich，未提供节点级写入口；v1 服务直接
  产出 `NodeContent` 变更请求，rich 模型刷新与对象索引→块/文档 id 解析留待视图层接线。
- **B2（char_offset）**：服务不自行重排偏移；删除保留文本后的块内偏移归桥/布局层。
- **B3（只读位）**：`CodeBoxEditService::new(readonly)` 显式接收只读位；节点状态查询归桥/
  视图层，本服务不查节点。
- **B4（文本层）**：光标/选区/IME/复制序列化未接线，归 T5.3/T5.9。
- **B5（事务分组）**：打字合并 / `Atomic` 属性尺寸动作 / 脏标记 / 历史留存归 T5.2；
  本服务不持有 History 句柄（`[T5.2-ALIGN]`）。
- **桥往返**：可逆子集 `text/syntax/justification` 跨桥往返一致；宽高/单位/括号/行号
  字段在 core 层保留，桥交叉点无载体（KD-BR-04 open，见 `reports/T5.6.md` §7）。
- 未改 bridge/render 既有语义；无新三方依赖；无 unsafe；生产路径无 panic/unwrap/expect。
