# T5.12 多节点编辑规格（M5 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 T5.12「多选节点分节显示，每节绑定真实文档，焦点编辑器与树游标分离」在 `crates/ct-ui` 分节容器与 `crates/ct-editor` 节视图绑定的行为口径、模型、公开 API 草案与测试矩阵；上游行为以 `out/oracle-src` 源码与 `MULTI_NODE_EDITOR.md` 为准，引用处注明文件与行号。
> 阶段边界：本文件是 **A 阶段规格**；T5.1 文档桥尚未合入，所有跨越 bridge 的接口均为假设（§10），B 阶段落地后回填。本任务不改产品代码、不改 core/storage/format/testkit，不新增三方依赖。
> 上游取证基线：`dc2938c8`（`reimpl` 最新）对应的 oracle 快照；本规格不逐行翻译上游 C++，只冻结行为等价口径。
> 关联规格：`tree-sidebar.md` §7（四概念多选模型）、`statusbar-navigation.md` §2（头部/状态栏取活动编辑器节点）、`editor-transactions.md` §2.7/§5.3/§8（每节点独立栈与生命周期钩子）、`readonly-render.md` §5（只读策略）、`table-edit.md`（T5.7 格内编辑）、`codebox-edit.md`/`object-edit.md`（节内嵌入对象动作归属）、`core-model.md` §2（`NodeId`/`Document`/`NodeTree` 不变量）。

## 1. 范围与依赖边界

### 1.1 本任务覆盖

- 多选节点在正文区分节渲染：每节绑定该节点的**真实文档缓冲**（非合并文档视图）；节标题、分隔线、只读标记、节内滚动策略。
- 焦点编辑器与树游标/选中模型分离：四概念（活动编辑器节点 / 树游标 / 完整选中集 / 选中根）与上游 `MULTI_NODE_EDITOR.md` Targeting Model 对齐。
- 选择变化驱动的节增删、节顺序、页内活动节恢复；节生命周期、重建守卫与代际防陈旧回调。
- 每节独立 undo/redo 栈（复用 T5.2 节点生命周期钩子）；活动节切换与快捷键/命令路由口径。
- 分页（25 节/页）与受限布局（大文档节内滚动器）；呈现偏好（标题、行号、Scroll Beyond Last Line）向各节的传播。
- 只读节点的节行为；与 T5.7 表格、T5.1 桥、T5.3 输入/选区的接口假设；`ct-ui`/`ct-editor` 模块与 API 草案；对照 `tests_multi_node.cpp` 的场景矩阵。

### 1.2 本任务不覆盖（归属其他任务，禁止夹带）

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| 树侧多选交互（点击/Ctrl/Shift/锚点-游标/共享去重） | T4.2 | 本任务消费 T4.2 `selected_nodes()/cursor_node()/selected_roots()`，不重写选择模型 |
| 单节点编辑器内部文本编辑/格式/IME/选区 | T5.3/T5.4/T5.5 | 节内编辑复用同一编辑原语；本任务只做节绑定与焦点归属 |
| 表格格内编辑、代码框/图片/锚点/嵌入/LaTeX 编辑 | T5.7/T5.6/T5.8 | 节内嵌入对象动作仍归各自任务；本任务保证对象信号回到正确节 |
| 批量树动作实现（删除/复制/共享/移动/排序/书签/继承语法/日期节点/导出） | 对应动作任务 | 本任务冻结**目标口径**（选中根 vs 游标）；动作处理器消费本任务暴露的四概念 |
| 事务/撤销栈内部实现 | T5.2 | 本任务按节点保留/回收视图历史，不实现 History 合并/裁剪 |
| 书签跳转、链接跳转、头部/状态栏具体渲染 | T4.4 / T5.11 相关 | 本任务只回填活动编辑器节点，头部/状态栏订阅该节点 |
| 拼写检查、剪贴板序列化 | T5.10 / T5.9 | 节内复制/粘贴走既有任务 |

### 1.3 上游取证清单

- [S] `out/oracle-src/MULTI_NODE_EDITOR.md`（Purpose / Targeting Model / Selection Flow / Section Ownership / Buffer and Widget Binding / Building the View / Lifetime and Reentrancy / Paging and Layout Limits / Presentation Preferences）。
- [S] `src/ct/ct_main_win_multi_node.cc`：`MULTI_NODE_PAGE_SIZE=25`、`MULTI_NODE_SAFE_TOTAL_HEIGHT=30000`、`MULTI_NODE_SECTION_MAX_HEIGHT=600`（:18–20）；页栏 Prev/Next（:24–51）；节查找（:53–61）；小节高估算（:63–69）；清理顺序（:71–135）；重建/分页/受限模式/节复用选择（:137–318）；偏好传播（:327–347）；控件激活编辑器（:349–359）。
- [S] `src/ct/ct_main_win_multi_node_events.cc`：选择恢复（:118–141）；`begin/end_multi_node_tree_update`（:143–155）；选中根裁剪（:157–）。
- [S] `src/ct/ct_main_win_events.cc:28–83` `_on_treeview_selection_changed()`：>1 进入多节、0/1 清理并回单编辑器；缓冲缺失拒绝路径；缓冲/光标位置恢复。
- [S] `src/ct/ct_main_win.h:160–169,306`：`curr_tree_iter()/tree_cursor_iter()/selected_tree_iters()/selected_tree_iters_or_cursor()/selected_tree_root_iters()/selected_tree_root_iters_or_cursor()/selected_tree_node_ids()/restore_tree_selection()`；`_set_active_editor()`。
- [S] `src/ct/ct_actions_tree_multi_node.cc`：批量移动入口 `nodes_move_after`（:31–98）；同父校验 `_selected_sibling_node_ids()`（:100–117）；垂直移动 `_nodes_move_vertical`（:119–152）。
- [T] `tests/tests_multi_node.cpp`：选择序与共享去重（:116–142）；焦点缓冲路由 vs 结构游标（:144–162）；偏好传播（:164–208）；重复焦点/重建/拆解（:210–234）；大文档节内滚动器（:236–273）；25 节分页（:275–321）；单编辑器往返（:323–365）；移动场景（:419–553）；带代码框移动（:555–616）；批量选中动作（:618–963）；装配顺序（:967–1016）。
- [T] core 模型：`crates/ct-core/src/document.rs` / `anchor.rs`；现有 `crates/ct-ui/src/tree/**`（T4.2 选择模型）、`crates/ct-editor/src/render/**`（T4.3 只读投影）。

## 2. 四概念选择模型（冻结）

对齐 `MULTI_NODE_EDITOR.md` Targeting Model 与 `tree-sidebar.md` §7.1；本地四概念由 shell/编辑器层持有，树侧只读投影：

| 概念 | 上游 | 本地 API（草案） | 用途 |
| --- | --- | --- | --- |
| 活动编辑器节点 | `curr_tree_iter()` | `active_editor_node() -> Option<NodeId>` | 文本编辑、格式化、剪贴板、状态栏信息、头部节点名/图标 |
| 树游标 | `tree_cursor_iter()` | `cursor_node() -> Option<NodeId>` | 单目标树动作：新建节点、改属性、导入父节点等 |
| 完整选中集 | `selected_tree_iters()`（树序、按 data holder 去重） | `selected_nodes() -> Vec<NodeId>` | 多节渲染、批量操作入参 |
| 选中根 | `selected_tree_root_iters()` | `selected_roots() -> Vec<NodeId>` | 批量树动作：删除/复制/共享/书签/链接/移动/导出等 |

### 2.1 路由规则（冻结）

1. **文本编辑/格式/文本剪贴板/状态栏/嵌入控件动作** → 活动编辑器节点（`active_editor_node()`）对应节。
2. **单目标树动作**（新建子节点、节点属性对话框、导入目标父节点等）→ 树游标节点（`cursor_node()`）；**即使焦点落在另一选中节**，单目标动作仍不得改打活动节。
3. **批量树动作** → 选中根（`selected_roots()`）；选中节点的祖先若也在选中集内，后代不作为独立根，整子树随动，不重复处理。
4. **只读翻转**：对选中集批量切换只读态时，所有选中 data holder 一律置为**树游标节点当前值的反值**（`MULTI_NODE_EDITOR.md` Targeting Model；`tree-sidebar.md` §7.3）。
5. **树移动**：上/下/左/右作用于选中根；要求选中根同父（跨父拒绝整批，提示「Multiple selected nodes must have the same parent.」语义）；兄弟排序按各自同父组分别排序。
6. **导出**：选中根按树序组合；包含子树时每个根的子树加入，不重复导出已选中的后代；「Selected Nodes Only」不含未选中后代。

### 2.2 共享节点去重

- 解析到同一 data holder（同一 master）的多个选中行折叠为一条，保留树序首个路径；多节展示与批量动作均按去重后集合。
- 共享副本内容编辑作用于当前副本节点，回写遵守 `core-model.md` 共享节点不变量；节不区分 master/副本外观，按节点名/语法呈现。

## 3. 选择流与节增删 / 顺序

### 3.1 选择变化处理（对齐 `_on_treeview_selection_changed`）

1. 选择信号来自多选模式的完整选中集变化（上游 GTK `TreeSelection::signal_changed()`），不是游标移动信号。
2. 去重后选中数 **> 1**：进入多节编辑器，按选中集构建/重建节。
3. 选中数 **0 或 1**：清理多节 UI，恢复单编辑器；唯一选中行（无显式选中时回退树游标）绑定常驻编辑器实例。
4. 重建守卫/树更新期间（`begin_multi_node_tree_update` 等价物）忽略选择变化回调，避免递归重建。

### 3.2 节顺序

- 节顺序 = 树前序；对外 `Vec<NodeId>` 按树序返回，与点击顺序无关。
- 选择集变化触发全量重建（不是增量插删节）：先保留活动节点与游标 id，清理旧节，再按当前页重建。

### 3.3 缓冲缺失拒绝

- 某节点文档缓冲取不到（损坏/未加载）时：上游弹「Failed to retrieve the content of the node」并回退到上一可用编辑器节点；本地 v1 口径：该节标记错误占位，不 panic；焦点回退到常驻实例；错误经 `tracing`/错误出口上报，不阻塞其余节渲染。

## 4. 节所有权与生命周期

### 4.1 节记录（对应 `CtMultiNodeSection`）

每节持有/引用：

- 绑定节点 `NodeId`（data holder 解析后的标识）；
- 可选自有临时编辑器实例；实际编辑器句柄（可指常驻实例）；
- 可选标题控件、分隔线控件；
- 可选节内滚动器；
- 焦点信号、缓冲变更信号连接句柄。

### 4.2 常驻实例复用

- 多节中**一节**复用常驻编辑器实例，其余节持有临时编辑器实例；复用选择顺序（对齐 `ct_main_win_multi_node.cc:208–218`）：
  1. 此前活动节点若在当前页内 → 复用给该节；
  2. 否则树游标节点若在页内 → 复用给该节；
  3. 否则页内第一节。
- 复用常驻实例避免维护第二个特殊编辑器；单节点↔多节点过渡直接切换。

### 4.3 缓冲与控件绑定

- 每节绑定：应用语法配置、装入节点真实文档缓冲、更新可编辑/拼写口径、布置嵌入控件、连接缓冲信号（节点 + 目标节句柄，不假设常驻实例）。
- 重建前成组断开旧缓冲连接；信号回调携带目标节句柄，使光标更新、列编辑、锚定控件作用于正确节。
- 嵌入控件归属 data holder；控件动作需要活动编辑器时，先定位包含该控件的节并激活其 节点/编辑器 对（`activate_editor_for_widget` 等价物）。

### 4.4 重建守卫与代际（防陈旧回调）

- 重建期置 `rebuilding` 守卫并递增 `generation` 代际号；节回调捕获稳定的节点 id 与编辑器句柄，**回调入口先核对代际号**，再按当前记录查找节；旧代际回调不得解引用已销毁节记录。
- 拆解顺序（对齐 `ct_main_win_multi_node.cc:71–135`）：
  1. 置守卫 + 递增代际；活动句柄指回常驻实例；
  2. 断开树存缓冲连接；
  3. 断开每节焦点/高度连接；
  4. 从容器摘除节控件；
  5. 清空节记录，常驻实例归还外层滚动器；
  6. 恢复普通滚动与呈现设置；
  7. 清除守卫。
- 控件摘除可同步触发焦点/选择回调；临时节在断开/销毁前不得再经活动句柄暴露。

## 5. 活动节切换与快捷键 / 命令路由

### 5.1 活动节绑定

- `_set_active_editor` 等价物：同时更新活动节点与活动编辑器句柄；保存上一编辑器的修改态与光标位置；刷新窗口头部与状态栏；按需记录选择历史（历史记录口径归 T4.4/后续，v1 接口预留）。
- 焦点落入某节 → 该节成为活动节；树侧点击/跳转经 `reveal_and_select` 口径定位；焦点是否转入编辑器受 `tree_click_focus_text` 等价配置约束（`tree-sidebar.md` §4）。

### 5.2 命令路由

- 文本类命令（打字、选区、格式、文本复制/剪切/粘贴、撤销/重做、节内搜索替换）→ 活动节编辑器。
- 树结构类命令（新建、属性、删除、移动、排序、共享、书签、导入/导出目标）→ 按 §2.1 规则打游标或选中根。
- 命令可用性（`can_undo/can_redo`、只读态、书签态）按活动节/游标节点刷新；多节之间不跨节串扰。
- 活动节切换时恢复该节点上次的滚动位置与光标位置（上游 `_nodesVScrollPos`/`_nodesCursorPos` 按 data holder 留存；v1 缓存策略见 OBS-03）。

## 6. 每节独立 undo/redo 栈

- 对齐 `editor-transactions.md` §3.1/§5.3：**每节点独立栈**；视图历史随节点视图实例留存，切走再切回恢复原栈；删除节点释放该节点历史，不影响其他节。
- 多节模式下，每节对应独立的视图/历史实例；活动节命令经 T5.2 `TxnController` 转发，禁止旁路直调 History。
- 生命周期钩子：`on_node_switched(node_id)`、`on_node_removed(node_id)`（T5.2 §8）；节重建/拆解时按钩子留存/回收历史；节点被批量删除时其节记录与历史一并释放。
- 脏标记按文档（`Document`）维度，不按单节栈维度；多节共享同一文档的脏语义沿用 T5.2 §7。
- 纯文本节点不走状态机，其 undo/redo 依赖底层缓冲内部栈（T5.2 §2.7）；本任务不另立分组。

## 7. 只读节点的节行为

- 只读节点**可被选中、可出现在多节列表、可滚动、可复制**；节内编辑/格式/删除类动作被只读门控拒绝（口径同 `readonly-render.md` §5）。
- 只读节视觉：只读标记（头部锁标/辅助图标）沿用 T4.2/T4.4 既有口径；节内编辑器进入 viewer/只读策略。
- 批量只读翻转例外规则见 §2.1.4：翻转动作本身按游标节点反值批量应用，不受单节只读门控拦截（上游语义）。
- 只读节点上的批量树动作（改名、增删子树、改书签属性）由命令层拦截；树侧与分节容器只呈现只读态。

## 8. 分页与布局上限

### 8.1 分页（25 节/页）

- 每页最多渲染 **25** 节；完整树选中集始终保持选中，分页只改变正文区当前加载的缓冲与控件（对齐 `MULTI_NODE_EDITOR.md` Paging）。
- 初始页尽量包含树游标节点；Prev/Next 按相邻页边界重建；页栏位于外层文本滚动器之外，节滚动时保持可见。
- 页标签文案：`Showing selected nodes <start>-<end> of <total>`（上游 `:191`）；Prev 在首页禁用、Next 在末页禁用。
- 跨页节点的批量动作/导出仍包含全部选中根，不受当前页限制。

### 8.2 受限布局（大文档）

- 进入受限模式的条件（对齐 `:177–178`）：选中集超过一页（>25），或估算页高超过 **30000 px**。
- 受限模式：每节置于独立滚动器，高度上限 **600 px**；外层与节内滚动器均关闭 overlay scrolling，避免滚动条互相遮挡；退出多节点模式后恢复普通外层滚动设置。
- 普通小页：节按估算文本高展开，缓冲变更时更新小节高（上游 `line_count * 24 + 24`，下限 80，`:63–69`；本地度量常数 B 阶段按 gpui-rich 行高复核，OBS-02）。

## 9. 呈现偏好传播

| 偏好 | 传播口径 | 上游取证 |
| --- | --- | --- |
| 节标题（`multi_node_show_titles`，默认 true） | 开关生效时各节渲染标题；标题取节点名或层级路径（`nn_header_full_path`，默认 true，` / ` 分隔）；开关切换刷新当前活动多节窗口 | `ct_main_win_multi_node.cc:243–257` |
| 行号 | 应用到全部节（常驻 + 临时） | `:327–335` |
| Scroll Beyond Last Line | 仅最后一个渲染节生效；中间节不加底部留白 | `:337–347`、`MULTI_NODE_EDITOR.md` Presentation |
| 事件连接 / 面板样式 | 临时视图与常驻视图同一套事件连接与面板样式类 | `MULTI_NODE_EDITOR.md` Presentation |
| 折行 / 主题 / 字体 / 语法配色 / 拼写 | 各节随节点语法与全局主题；缓冲/语法替换编辑器状态时，多节模式下调用 `refresh_multi_node_editor()` 等价重建 | `:320–325` |
| 滚动位置 / 光标 | 按 data holder 留存，切回恢复（§5.2） | `ct_main_win_events.cc:70–83` |

## 10. 对 T5.1 桥 / T5.7 / 其他任务的接口假设

> T5.1 桥尚在并行实现，以下为假设；bridge 合入后逐条核对，不一致回填本节并登记 KD。

1. **假设 M1**：桥提供按 `NodeId` 取节点真实文档缓冲/视图实例的入口；分节容器不直接构造 core 内容，节内编辑经桥回写 `NodeContent`。
2. **假设 M2**：节点→视图实例缓存由桥/编辑器层维护（含历史、光标、滚动位留存策略）；本任务只持有节记录与活动指针，不缓存 core 结构。
3. **假设 M3**：节点只读位由桥/树模型传入；分节容器与节编辑器按只读位进入 viewer 策略，不自行查询节点状态。
4. **假设 M4**：T5.7 表格、T5.6 代码框、T5.8 对象的节内编辑动作，以当前活动节句柄为落点；控件信号回调节点 id 经 §4.3 查找节。
5. **假设 M5**：T5.3 选区/IME/光标原语按节实例隔离；跨节选区 v1 不支持，退化为各节独立选区。
6. **B 对齐项**：桥合入后核对 多节 ↔ `Document` 绑定、共享 master 解析、缓冲缺失错误口径；核对 `selected_nodes/selected_roots` 与桥层 data holder 去重一致。

## 11. 模块与公开 API 草案

> 命名与模块划分可在不改变语义的前提下调整；签名待 T5.1 桥合入后对齐（`[T5.1-ALIGN]`）。

### 11.1 `crates/ct-ui`（分节容器 / 选择模型接线）

- 模块建议：`crates/ct-ui/src/multi_node/**`（`mod.rs`、`model.rs`、`sections.rs`、`paging.rs`）；`lib.rs` 追加 `pub mod multi_node;`。
- 类型草案：
  - `MultiNodeModel`：持有四概念快照（`active_editor_node / cursor_node / selected_nodes / selected_roots`）、当前页 `page_start`、活动节 id、`rebuilding` 守卫与 `generation` 号。
  - `SectionRecord { node_id, view_handle, title, separator, scroller: Option<...>, connections }`。
  - `MultiNodeModel::sync_selection(selection: &SelectionSnapshot)`：>1 进入多节；0/1 回单编辑器；按 §3 重建。
  - `focus_section(node_id)`：置活动节、刷新头部/状态栏/命令可用性。
  - `prev_page()/next_page()`：页边界重建；页可用性查询。
  - `target_for(action: ActionKind) -> Target { ActiveEditor | CursorNode | SelectedRoots }`：§2.1 路由裁决。
- 树侧选择事件订阅 T4.2 `on_selection_change`；不反向改树模型。

### 11.2 `crates/ct-editor`（节视图绑定）

- 模块建议：`crates/ct-editor/src/section/**`（`mod.rs`、`binding.rs`）；`lib.rs` 追加 `pub mod section;`。
- 类型草案：
  - `SectionBinding::bind(node_id, view_handle, readonly: bool)`：缓冲/语法/可编辑/控件布置；`unbind()` 断开连接。
  - `SectionViewCache`：按 node/data holder 留存视图实例与历史句柄（策略对齐 T5.2 §5.3 内存预算）。
  - 节内命令入口复用既有 `TxnController`/编辑原语；本任务不暴露 History 类型给 core。
- 不向 core 暴露 GPUI/编辑器类型；core 不感知分节。

## 12. 测试用例矩阵（对照 `tests_multi_node.cpp`）

> 单元/集成测试落在 `crates/ct-ui/src/multi_node/**` 与 `crates/ct-editor/src/section/**`；合成树/文档经桥层构造。A 阶段只冻结矩阵，B 阶段实现。

| # | 场景 | 对照上游 | 预期 |
| --- | --- | --- | --- |
| T5.12-1 | 选择序与共享去重 | `:116–142` | 两节按树序；共享别名折叠后选中数不变，data holder 对齐 |
| T5.12-2 | 焦点缓冲路由 vs 结构游标 | `:144–162` | 焦点节缓冲 = 当前活动缓冲；`curr_tree_iter` = 焦点节；`tree_cursor_iter` 仍为游标节点 |
| T5.12-3 | 偏好传播：行号/底部留白 | `:164–181` | 行号全节一致；Scroll Beyond Last Line 仅末节生效 |
| T5.12-4 | 偏好传播：配置重算 | `:183–207` | 制表宽/缩进/行距/折行/行号开关应用到全部节 |
| T5.12-5 | 重复焦点/重建/拆解 5 轮 | `:210–234` | 无陈旧回调、无 panic；选择集与活动节正确 |
| T5.12-6 | 大文档节内滚动器 | `:236–273` | 受限模式每节独立滚动器；overlay 滚动关闭；清理后恢复外层设置 |
| T5.12-7 | 25 节分页 | `:275–321` | 首屏 25 节；选中集总数不变；页标签可见且在外侧；Prev/Next 可用性正确 |
| T5.12-8 | 单编辑器往返（两种留临时视图口径） | `:323–365` | 回单编辑器后常驻实例归还；缓冲/活动节点一致；改动进待写字典 |
| T5.12-9 | 批量移动：不相交根上下 | `:473–488` | 相对顺序保持；边界处组不动；选择集恢复 |
| T5.12-10 | 选中根裁剪 + 左右移动 | `:489–510` | 祖先-后代只算根；左右移动后层级/缓冲/选择正确 |
| T5.12-11 | 拖拽落点与折叠目标 | `:514–539` | 落点顺序正确；折叠目标保持关闭；游标不被 relocated |
| T5.12-12 | 共享对去重与移动 | `:546–553` | 选中 1 条 iter / 2 个根；共享副本移动后内容一致 |
| T5.12-13 | 批量复制/子树复制/共享 | `:692–717` | 每根一份独立副本；共享副本同 data holder |
| T5.12-14 | 只读翻转按游标反值 | `:719–728` | 选中集全部置为游标当前值反值；重复翻转还原 |
| T5.12-15 | 兄弟排序分组 | `:730–733` | 各同父组分别排序；其他组与内容不变 |
| T5.12-16 | 书签批量增删 | `:735–741` | 选中根全部加入/移除书签 |
| T5.12-17 | 语法继承 / 日期节点 | `:743–753` | 每根后代继承根语法；每根各得日期子节点 |
| T5.12-18 | 导出根/子树口径 | `:762–828` | Roots-only 不含后代；Subtree 含后代；树序；祖先-后代不重复 |
| T5.12-19 | 祖先+后代层级构建 | `:832–953` | 根裁剪后 hierarchy 根/children 正确；跨 TXT/HTML/CTD/CTB/MF 嵌套一致 |
| T5.12-20 | 带代码框节点移动后重绑 | `:555–616` | 嵌入控件信号回到新节；活动节点跟随移动结果 |
| T5.12-21 | 只读节门控 | 规格 §7 | 只读节可选中/滚动/复制；编辑/格式/删除被拒；批量翻转例外按 §2.1.4 |
| T5.12-22 | 缓冲缺失容错 | `:39–62` | 错误节占位不 panic；焦点回退常驻；错误上报 |
| T5.12-23 | 跨节隔离 | `:55–60` checklist | 一节输入/格式/撤销不影响其他节；切换后各自内容/栈正确 |

## 13. 验收命令（B 阶段，预期 exit 0）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
cargo test -p ct-ui multi_node --offline --locked
cargo test -p ct-editor section --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# Xvfb 冒烟（有显示环境；产物不入库）
cargo run -p ct-ui -- multi-node-walkthrough --fixtures crates/ct-testkit/fixtures
```

- 判据：T5.12-1..23 纯逻辑/桥往返用例全通过；fixtures 打开/多选/分页/回单节点无 panic；只读节不可编辑；单目标动作不打活动节；不改 core/format/storage/testkit/fixtures/scripts/status/known-diffs；无新增三方依赖、无 `unsafe`、不直连 `gpui`。

## 14. OBS / 待 A0 决策项

| 编号 | 事项 | 现状 | 待决策 |
| --- | --- | --- | --- |
| OBS-01 | 临时编辑器实例数量与内存预算 | 上游每节临时 `CtTextView`；本地多节/分页下实例复用策略未定 | B 阶段按 gpui-rich 视图成本定缓存上限；超限回收策略 A0 拍板 |
| OBS-02 | 小节高度估算常数（24px/行、下限 80） | 上游 GTK 行高；gpui-rich 行高/字号度量不同 | B 阶段 Xvfb 复核后回填本地度量常数 |
| OBS-03 | 光标/滚动位置按 data holder 留存 | 上游 `_nodesVScrollPos/_nodesCursorPos`；本地缓存 key 与容量待 T5.2 缓存策略定稿 | 随 T5.2 视图实例缓存一并对齐 |
| OBS-04 | 选择历史（上一/下一节点按钮） | 上游记录 `_prevTreeIter`；头部最近访问按钮归 T4.4/后续 | v1 接口预留，接线时点待 A0 |
| OBS-05 | 多文档/多窗口同时多选 | 上游支持两窗口切换；本地 shell 多文档模型归后续 | v1 单文档口径；多窗口复用待决策 |
| OBS-06 | 页栏/标题面板样式与本地主题 token | 上游 GTK CSS 类；gpui-rich 主题映射待 T4.1 主题层 | B 阶段按既有 token 表落地，缺口登记 KD |
| OBS-07 | 批量树动作处理器实现 | 移动/复制/共享/删除/排序/书签/继承/日期/导出各有归属任务 | 本任务只冻结目标口径；动作接线随对应任务，不在本任务夹带 |

### 14.1 B 阶段回填（2026-12-28）

- **OBS-01**：v1 未落地临时实例缓存上限；`SectionRecord.view_handle` 为不透明 `usize` 句柄，实例复用顺序（活动→游标→页首）已在 `choose_resident` 冻结；上限与回收策略待视图波次按 gpui-rich 视图成本定稿。
- **OBS-02**：高度估算沿用 24px/行、下限 80px（`paging::estimate_section_height`）；Xvfb 本地行高/字号度量复核未做，常数待 AV 复核回填。
- **OBS-03**：光标/滚动位缓存 key 与容量未落地；随 T5.2 视图实例缓存策略对齐。
- **OBS-04**：选择历史按钮 v1 未接线；接口预留。
- **OBS-05**：v1 单文档口径；多文档/多窗口多选未实现。
- **OBS-06**：页栏/标题面板样式与主题 token 映射未装配；模型层仅持有标题文本与分页标签。
- **OBS-07**：批量动作处理器归各动作任务；本批仅落地目标裁决（`target_for`/`roots`/`group_by_parent`/`export_roots`/`export_subtree`/同父校验）。
- **D-T5.12-01**：§10 假设 M1–M5 未与 T5.1 实际签名逐条核对；桥落地后回填偏差并登记 KD。GPUI 部件装配、Xvfb 多选/分页/回单节点/只读节走查留 A0/最终 AV 补跑；本批纯模型/缓存用例 headless 覆盖，未伪造 GUI 验收。
