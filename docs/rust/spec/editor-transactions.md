# 编辑器事务 / 撤销重做规格（T5.2，v1.0 A 阶段定稿 / B 阶段对齐回填）

> 阶段：M5 编辑波次。本规格冻结**语义、分层边界、分组/粒度规则、API 假设与测试矩阵**；B 阶段实现后已回填 `[T5.1-ALIGN]` 落点（见 §6.1、§8、§11）。T5.1 文档桥已合入基线 `674b0367`：`core_to_rich(&NodeContent) -> Document`、`rich_to_core(&Document) -> NodeContent`。
> 上游取证：`out/oracle-src/src/ct/ct_state_machine.cc/.h`、`ct_treestore.cc`（1400–1447 信号接线）、`ct_actions_edit.cc`（40–110）、`ct_actions_format.cc`、`ct_actions_tree.cc`、`ct_main_win_buffer.cc`（490–560）、`ct_main_win_file.cc:119`、`ct_main_win.h:192/470`、`ct_types.h:59`、`ct_config.h:277`。
> 本地基线：gpui-rich 0.1.0-pre.3（registry 源码 `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-rich-0.1.0-pre.3/src/`），`crates/ct-core/src/**`（M2 写 API）。
> 关联规格：`core-model.md`（char offset = Unicode scalar、锚定对象有序、共享 master 语义）、`ctb-write.md` §8（存储层事务，**与本规格的编辑器事务是不同层，不得混用**）、`readonly-render.md`（M4 只读边界：不构造 Transaction/编辑命令）。

## 1. 范围与边界

**本规格覆盖**：

- 富文本节点内编辑动作的事务边界与 undo/redo 分组语义；
- 连续打字、连续格式操作、程序化批量操作三类动作的撤销粒度；
- undo/redo 栈归属、快照/逆操作差量策略、栈容量裁剪；
- 与 core 修改入口、字符偏移、锚定对象、共享 master 的关系；
- 文档脏标记与保存点（savepoint）语义；
- `crates/ct-editor/src/txn*.rs` 模块与公开 API 假设；测试用例矩阵与验收命令。

**不在本任务范围**：

- 具体字符/段落/列表/表格/图片编辑命令（T5.4–T5.8、T5.7）；
- 剪贴板（T5.9）；拼写检查（T5.10）；
- 存储层事务、落盘一致性（`ctb-write.md` / `ctd-write.md`）；
- core 层字符级写 API（core 当前只有节点树/内容整体替换入口，见 §4）。

## 2. 上游撤销模型取证（C++ 基线）

### 2.1 历史按节点独立存放

- 上游 `CtStateMachine` 以 `std::map<gint64 node_id, CtNodeStates>` 保存历史；`CtNodeStates { states: Vec<shared_ptr<CtNodeState>>, index, indicator }`（`ct_state_machine.h:176–220`）。**每个节点一份独立 undo/redo 栈**，切换节点不互相污染。
- 每个 `CtNodeState` 是**整段 buffer XML 快照字符串**（`buffer_xml_string`）+ 锚定控件状态列表（`widgetStates`，各控件 `equal()` 比对）+ `cursor_pos` + 垂直滚动值 `v_adj_val`（`ct_state_machine.cc:398–441`）。**上游是全量快照，不是差量**。

### 2.2 输入分组 / 合并规则（`text_variation`，`ct_state_machine.cc:306–335`）

信号来源：`ct_treestore.cc:1416/1429`（insert/erase）、`ct_codebox.cc:47/54`。

1. **redo 分支切尾**：当前 index 非末态时，先 `update_state()` 裁掉 redo 尾巴再返回（不在历史中段继续压新状态）。
2. **换行切断**：变体文本含 `\n` → 立即 push 一个状态，不与前次打字合并。
3. **indicator 状态机**（0/1/2）：首字符 alnum → 2；非 alnum → 1；indicator == 2 时再来非 alnum → push 状态。
   - 连续 alnum 打字合并为同一个 undo 步；
   - 标点/符号切换切断；连续标点之间也合并（indicator 1 保持）。

### 2.3 快照入栈与去重（`update_state`，`ct_state_machine.cc:398–441`）

- 先裁掉 index 之后的 redo 尾巴；
- 构建新快照（buffer XML + 控件状态）；与上一状态比对 XML 字符串 + 控件 `equal()`，**相同则跳过**（不重复入栈）；
- 按 `limitUndoableSteps`（配置键 `limit_undoable_steps`，默认 **10**，范围 1..10000，`ct_config.h:277`；`config-keys.md` §379）裁剪头部最旧状态；
- index 置末、indicator 归零，保存 cursor/滚动值。

### 2.4 撤销 / 重做 / 还原

- `requested_state_previous`（undo）：若在末态先 `update_state()` 落当前态，再 `index--`；`requested_state_subsequent`（redo）：`index++`（`ct_state_machine.cc` 同文件）。
- `load_buffer_from_state` 重建 buffer（XML 解析 + 控件状态 `to_widget` 还原），恢复 cursor/滚动，`set_modified(false)`；**整个还原过程包在 not-undoable 槽内，还原本身不推 undo**。

### 2.5 非撤销槽（程序化批量操作）

- `_not_undoable_timeslot` 标志（`not_undoable_timeslot_set/get`）：程序化批量操作（粘贴 HTML、列表缩进/降级、快照还原等）期间置 true，**抑制快照与脏标记**（`ct_state_machine.h:196–197,215`）。
- `user_active()` 布尔（`ct_main_win.h:192/470`，初始 true）：false 期间 buffer insert/erase/mark 信号不产生 undo 状态。两者同语义，B 阶段在 ct-editor 层收敛为一个“非记录动作”开关。

### 2.6 显式格式动作粒度

- 菜单/工具栏/快捷键触发的显式格式动作：先改 buffer tags，再 `update_window_save_needed(CtSaveNeededUpdType::nbuf, true/*new_machine_state*/)` → 触发一次 `update_state` 快照；**每次显式动作一个 undo 步，不与相邻打字合并**。
- 直接调用点：`ct_actions_edit.cc:55/83`（撤销/重做动作）、`ct_actions_tree.cc` 4 处、`ct_actions_edit.cc` 4 处；`ct_actions_format.cc` 不直接调，靠 save-needed 第二参数切快照。

### 2.7 脏标记 / 保存点 / 节点生命周期

- `CtSaveNeededUpdType { None, nbuf, npro, ndel, book }`（`ct_types.h:59`）：`nbuf` 内容变更、`npro` 节点属性变更（不推内容 undo）、`ndel` 删除节点、`book` 书签变更。
- **节点删除**：`delete_states(node_id)` 清该节点全部历史（`ct_main_win_buffer.cc`）；`npro` 不推内容 undo。
- **节点切换**：`node_selected_changed` 懒初始化每节点首状态；**纯文本节点**不走状态机，其 undo/redo 依赖 GtkSourceBuffer 内部栈（富文本节点才走 `CtStateMachine`；`update_state` 对 `get_node_is_rich_text()==false` 直接跳过）。

## 3. 本地基线模型（gpui-rich History 能力）

取证位置：`gpui-rich-0.1.0-pre.3/src/model/transaction.rs`、`src/gpui/view.rs`、`src/model/command.rs`。

- **History 归属**：`RichDocumentView.history: History`（`view.rs:345`，默认 `History::default()`，`view.rs:429`）——undo/redo 状态挂在**视图层**，模型 `Document` 是内容快照；ct-editor 包装层按节点持有/回收视图历史。
- **事务结构**：`Transaction { steps, selection_before/after }`；`Step` 枚举含 `update_block_data` / `update_inline_data`；`AppliedTransaction`、`ChangeSet { structure_changed, ... }`。
- **合并组**：`HistoryMergeGroup { Atomic, Typing { block_id }, Deleting { block_id } }`（`transaction.rs:3079–3088`）；`push_inverse` / `push_inverse_grouped` / `push_inverse_grouped_at` / `break_coalescing` / `merge_last_two_into_atomic`。
- **合并窗口**：`DEFAULT_COALESCE_WINDOW = 500ms`（`transaction.rs:3115`）；`with_coalesce_window(Duration)` 可调；`can_undo/can_redo/undo_len/redo_len`、`undo(doc)/redo(doc) -> Option<(ChangeSet, Option<DocumentSelection>)>`。
- **保存点 / 脏标记**：`HistorySavepoint` 不透明令牌；`savepoint()`、`mark_saved()`（同时 break coalescing）、`is_at_savepoint(token)`、`is_dirty_since(token)`（`transaction.rs:3149–3171`），跨 undo/redo 仍准确。
- **策略开关**：`EditingFeatures.history: bool`（`command.rs:678`，默认 true）；`InteractionPolicy::viewer()/editable()/static_preview()`。

### 3.1 上游语义 → 本地 History 映射（冻结）

| 上游规则 | 本地落地 |
| --- | --- |
| 每节点独立栈 | 每节点对应一个 `RichDocumentView` 实例；`replace_document` 切换节点时重置该视图历史（`view.rs:873` 注释：切换文档重置 selection、undo 历史、布局缓存） |
| 连续 alnum 打字合并 | 同块内连续插入走 `HistoryMergeGroup::Typing { block_id }`；合并窗口取 gpui-rich 默认 500ms（窗口数值与上游 indicator 字符规则的对应关系见 OBS-1） |
| 换行 / 显式格式 / 结构动作切断 | 换行、显式格式、程序化批量动作提交前 `break_coalescing()`；格式动作与结构动作入 `Atomic` 组 |
| 标点切换切断 | 上游 indicator 规则；gpui-rich 侧无等价字符分类器。B 阶段按 §5.2 落地：显式动作必 Atomic；连续打字合并边界以 gpui-rich 合并组 + 窗口为准，差异登记 `known-diffs.md`（OBS-1） |
| 全量快照 | 本地采用 gpui-rich **逆操作差量**（inverse Transaction），不复刻上游 XML 快照；内存/栈容量受益，还原语义等价（OBS-2） |
| 非撤销槽 | ct-editor 包装层提供 `programmatic` 动作包裹：期间不记录 History、不触发脏标记；`CommandSource::Programmatic` 仅绕过用户门禁，**不是权限边界**（`command.rs` 注释） |
| 栈容量 10 | 映射配置 `limit_undoable_steps`；History 容量裁剪策略 B 阶段按 §6.2 落地，默认值对齐上游 10 |
| 节点删除清栈 | 节点移除时释放对应视图/历史；桥层 `[T5.1-ALIGN]` 提供节点销毁钩子 |
| 纯文本节点 | T5.x 阶段纯文本/代码节点编辑策略随 T5.6 代码框任务细化；本规格先约定：非富文本节点不进入本 History 分组 |

> **B 阶段取证结论（OBS-4）**：实读 gpui-rich 0.1.0-pre.3 `model/transaction.rs`：`History` **不自带容量上限**，`undo_stack/redo_stack` 字段私有、无裁剪/长度以外的访问器。因此 `TxnController` **不包装 gpui-rich `History`**，而是在 ct-editor 层自研一份按节点隔离的逆操作差量栈（复用 `Transaction/Step/ChangeSet/AppliedTransaction/HistoryMergeGroup/DocumentSelection` 类型，回放经 `Document::apply`）。容量裁剪、空变更去重、程序槽抑制均落在 controller 层。

## 4. 分层与 core 关系

### 4.1 分层事实（取证现状）

- `crates/ct-core/src/document.rs` 现有写入口：`insert_child/append_child/create_node/create_node_at/remove_subtree/move_node/create_node/node/node_mut/sorted_bookmarks`；`content.rs`：`NodeContent { blocks, anchors }`、`Block { justification, spans }`、`TextSpan { text, style }`、`plain_text/char_len/has_codebox/has_table/has_image/anchors_at`。
- **core 当前没有字符级插入/删除/span 样式变更 API**；字符编辑在 gpui-rich 模型侧完成，经 T5.1 桥层回写 core 内容快照。`[T5.1-ALIGN]`
- 字符偏移单位 = **Unicode scalar 个数**（Rust `char`），非 UTF-8 字节、非 UTF-16 code unit；锚定对象按 `char_offset` 非降序（`core-model.md:211–212`）。scalar↔byte 转换归属层见 `core-model.md` §8 约定，T5.1 桥落地。
- 共享 master：副本节点的历史/选区/内容语义以 master 解析为准；编辑作用于当前副本节点，桥层回写时遵守 `core-model.md` 共享节点不变量。

### 4.2 编辑器事务与存储事务的边界

- 编辑器事务（本规格）：内存内 undo/redo 粒度，作用于 gpui-rich 模型 + core 内容快照。
- 存储层事务（`ctb-write.md` §8）：一次落盘的多表/多文件一致性，与 undo 步一一对应与否由保存流程决定，**不在 txn 模块混做**。
- 保存点：文档加载完成后 `mark_saved()`；保存成功后刷新 savepoint；`is_dirty_since` 驱动状态栏/关闭提示/保存按钮可用性。

## 5. 事务边界与分组语义（冻结）

### 5.1 动作分类

| 类别 | 示例 | History 记录 | 合并组 | 脏标记 |
| --- | --- | --- | --- | --- |
| 连续打字 | 光标处插入字符、退格删除 | 是 | `Typing/Deleting { block_id }`，同块 + 合并窗口内合并 | `nbuf` |
| 显式格式动作 | 粗体/斜体/颜色/下划线/链接等单次菜单/工具栏/快捷键动作 | 是 | `Atomic`，动作前 `break_coalescing()` | `nbuf` |
| 段落/结构动作 | 列表切换、缩进、拆分行、合并段落、表格/代码框/图片结构变更 | 是 | `Atomic` | `nbuf` / `npro` 按 `ct_types.h` 枚举对应 |
| 程序化批量动作 | HTML 粘贴落树、批量缩进/降级、快照还原、桥层从 core 重建内容 | **否** | 非记录槽 | 槽内不置脏；槽结束按结果置 `nbuf` |
| 撤销/重做还原 | undo/redo 回放 | **否**（还原本身不二次入栈） | — | 还原后按目标态更新脏标记 |

### 5.2 合并与切断规则

1. **合并条件**：同一块（`block_id` 相同）、同方向（插入/删除）、在合并窗口内、未被切断动作隔开。
2. **切断条件**（任一满足即入新 undo 步）：换行输入；显式格式/结构动作；`break_coalescing()`；合并窗口超时；跨块操作；程序化批量动作前后。
3. **redo 中段切尾**：在历史非末态时压入新动作，先丢弃 redo 尾巴（对齐上游 `text_variation` 第 1 条；gpui-rich `History` 入栈语义由 B 阶段核对 `push_inverse*` 实现）。
4. **空变更去重**：新事务与上一事务内容等价（XML/差量为空）时不入栈（对齐上游快照去重）。

### 5.3 节点切换 / 生命周期

- 切换节点：当前节点视图历史随视图保留；再次切回恢复原栈（上游按 node_id 留存）。`[T5.1-ALIGN]` 桥层节点→视图实例缓存策略由 B 阶段按内存预算定稿。
- 删除节点：该节点历史一并释放；不影响其他节点栈。
- 节点属性变更（`npro`）：不进入内容 undo 栈。

## 6. undo/redo 栈与快照/差量策略

### 6.1 栈结构

- 栈归属：B 落地为 ct-editor `txn` 模块自研逆操作差量栈（取证见 §3 尾注）；`TxnController` 持有 `BTreeMap<NodeId, NodeHistory>`，每节点独立 undo/redo 条目。
- 每节点独立栈；undo/redo 命令经 `TxnController` 转发，禁止旁路直接操作历史。
- 能力查询：`can_undo()` / `can_redo()` 供命令启用/禁用与菜单项刷新；`undo_len()/redo_len()` 与 `undo_len_for(node)/redo_len_for(node)` 供隔离校验。

### 6.2 容量与裁剪

- 容量上限映射配置 `limit_undoable_steps`（默认 10，范围 1..10000，配置口径见 `config-keys.md`）。
- 超容量裁剪头部最旧状态；裁剪只影响 undo 栈，不动当前文档态。
- B 阶段核对 gpui-rich History 原生是否自带上限；若无，在 `TxnController` 层裁剪，不得在 core 层加状态。

### 6.3 还原语义

- undo/redo 回放后恢复事务前/后的选区（`Transaction.selection_before/after`）与必要的滚动定位；选区恢复失败时退回到块首/锚点位置，不 panic。
- 还原过程置于非记录槽；回放不产生新的 undo 步。

## 7. 脏标记与保存点

- 加载：文档从存储/桥层组装完成后调用 `mark_saved()`，初始为干净态。
- 记录：任何被 History 记录的动作完成后置脏；程序化槽结束后按是否有内容变更置脏。
- 查询：`is_dirty_since(savepoint)` 作为唯一脏判定来源；不允许在 txn 模块另立布尔脏标记。
- 保存：保存成功后 `mark_saved()` 刷新令牌；保存失败保留脏标记。
- 跨节点：脏标记按文档（`Document`）维度，不按单节点栈维度；多节点共享文档的脏语义随 T5.12 分节编辑器细化。

## 8. 公开 API（`crates/ct-editor/src/txn.rs`，B 阶段落地）

> A 阶段假设签名已按 T5.1 桥定稿对齐；模块为单文件 `src/txn.rs`，`lib.rs` 追加 `pub mod txn;` 并 re-export `Savepoint`、`TxnController`。

- 类型：`TxnController`、`Savepoint`（文档级不透明保存点令牌）。
- 构造：`TxnController::with_defaults()`（容量 10）、`TxnController::new(capacity)`（clamp `1..=10_000`）；`capacity() -> usize`。
- 能力查询：`can_undo() -> bool`、`can_redo() -> bool`、`undo_len()/redo_len() -> usize`、`undo_len_for(node)/redo_len_for(node) -> usize`、`active_node() -> Option<NodeId>`。
- 动作记录：`record_applied(&mut self, &AppliedTransaction, HistoryMergeGroup) -> bool`（空变更去重）、`record_inverse(Transaction, HistoryMergeGroup) -> bool`、`record_inverse_at(Transaction, HistoryMergeGroup, HistoryInstant) -> bool`（确定性测试用）。
- 动作包裹：`begin_programmatic(&mut self)` / `end_programmatic(&mut self, dirty: bool)`；`in_programmatic() -> bool`。
- 合并控制：`break_coalescing()`。
- 回放：`undo(&mut self, &mut Document) -> Option<(ChangeSet, Option<DocumentSelection>)>`、`redo(...)`；回放本身入非记录槽。
- 保存点：`savepoint() -> Savepoint`、`mark_saved()`、`is_dirty() -> bool`、`is_dirty_since(&Savepoint) -> bool`。
- 节点生命周期：`on_node_switched(NodeId)`、`on_node_removed(NodeId)`、`set_node_recordable(NodeId, bool)`。
- 分层：不向 core 暴露 History 类型；core 不感知 undo/redo。core↔rich 内容映射走 T5.1 桥；节点→视图实例缓存与选区/事务落点回写随 T5.3 输入层接入（本任务 controller 不持有 `Document` 内容，仅回放时借用传入的 `&mut Document`）。

## 9. 测试用例矩阵

> 单元测试落在 `crates/ct-editor/src/txn.rs` 或 `crates/ct-editor/tests/`；合成文档经桥层构造。A 阶段只冻结矩阵，B 阶段实现。

| # | 场景 | 前置 | 步骤 | 预期 |
| --- | --- | --- | --- | --- |
| T5.2-1 | 连续打字合并 | 干净态段落 | 同块连续输入若干 alnum 字符 | 一次 undo 回退整段连续输入 |
| T5.2-2 | 标点切断 | 连续打字中 | 插入标点/符号后继续打字 | 标点前后分属两个 undo 步 |
| T5.2-3 | 换行切断 | 段落内 | 输入换行后继续打字 | 换行为界，前后各一 undo 步 |
| T5.2-4 | 显式格式原子化 | 选中文本 | 单次加粗 → 继续打字 | 格式动作单独一步，undo 先撤格式再撤打字 |
| T5.2-5 | 连续格式操作粒度 | 同一选区 | 连续触发两次格式动作（如加粗再变色） | 两次动作各占一步，不合并为一个 undo 步 |
| T5.2-6 | 程序化槽不入栈 | 干净态 | 包裹一次批量粘贴/批量缩进 | undo 栈长度不变，文档按结果置脏 |
| T5.2-7 | undo/redo 回放 | 多步历史 | 连续 undo 再 redo | 内容与选区逐事务还原；redo 路径内容正确 |
| T5.2-8 | redo 中段切尾 | 历史位于中间态 | 在中段态压入新动作 | redo 尾巴被丢弃，无法再 redo 被覆盖的旧态 |
| T5.2-9 | 节点切换清栈隔离 | 两节点各有历史 | 切到另一节点再切回 | 各节点栈独立，互不污染 |
| T5.2-10 | 节点删除清栈 | 节点 A 有历史 | 删除节点 A | A 历史释放；其他节点栈不受影响 |
| T5.2-11 | 空变更去重 | 干净态 | 提交等价空事务 | 不入栈，栈长度不变 |
| T5.2-12 | 保存点脏标记 | 加载后 | 记录动作 → 保存 → 再动作 | `is_dirty`：动作后 true，保存后 false，再动作后 true |
| T5.2-13 | 容量裁剪 | 栈超 `limit_undoable_steps` | 持续压入 | 最旧状态被裁剪，当前态不变；`undo_len` 不超上限 |
| T5.2-14 | 非富文本节点 | 纯文本节点 | 触发编辑路径 | 不进入本 History 分组（策略随 T5.6 细化） |

## 10. 验收命令

环境准备：`source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh`；文档任务不起并行 cargo / 完整构建；如需跑测试，`CARGO_NET_OFFLINE=true`、共享 target 目录沿用 m4-env。

- `cargo test -p ct-editor txn --offline --locked`（exit 0；矩阵 T5.2-1..14 覆盖）
- `cargo test -p ct-editor --offline --locked`（exit 0）
- `bash scripts/check.sh`（exit 0；fmt/clippy/测试/依赖守卫/unsafe 全绿）
- 无新增三方依赖；`ct-editor` 不直连 `gpui`；无 `unsafe`。

## 11. 风险 / 未决项（OBS，B 阶段复核回填）

- **OBS-1**（未闭环，KD 候选）：上游 indicator 字符分类（alnum/标点）在 gpui-rich 侧无等价分类器；B 落地为「同块 + 同组 + 500ms 窗口」合并，标点/字符级切断由调用方（T5.3 输入/IME 路径）在边界 `break_coalescing()`。字符分类器是否在 T5.3 补建，留待下游决策；本任务不改 `known-diffs.md`，候选项见报告 §8。
- **OBS-2**（B 已验证）：本地采用逆操作差量而非上游全量 XML 快照；还原等价性由 T5.2-7（undo/redo 回放）、T5.2-8（中段切尾）集成用例覆盖。差量构建遗漏风险列入 C 审查清单。
- **OBS-3**（B 已对齐）：T5.1 桥 `core_to_rich/rich_to_core` 已合入基线 `674b0367`；§8 签名已按定稿回填。节点→视图实例缓存、选区落点回写随 T5.3 接入。
- **OBS-4**（B 已闭环）：gpui-rich `History` 无容量上限且栈字段私有；容量裁剪落在 `TxnController` 层（头部最旧条目裁剪，不动当前态）。合并窗口取 gpui-rich 默认 500ms，controller 常量 `COALESCE_WINDOW`；窗口数值配置化待下游需求。
- **OBS-5**（未闭环，随 T5.6）：纯文本/代码框节点 undo 归属；本任务以 `set_node_recordable` 开关预留，非富文本节点不入栈。
- 无需要 AH 立即决策项；新增依赖、阈值放宽、范围变化按计划 §8.4 升级。
