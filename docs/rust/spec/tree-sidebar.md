# 树侧栏规格（tree-sidebar）v1.0（T4.2 A 阶段冻结）

> 状态：**B 阶段已落地**（2026-12-27，基线 `reimpl @ 63fd8a4e`，含 T4.1 shell）。`crates/ct-ui/src/tree/**` 已实现并通过单测/fmt/clippy；C 阶段按 §10 清单独立审查。
> 范围：M4「GPUI 外壳与只读浏览」波次的树侧栏：树模型投影、虚拟列表视口、展开折叠与键盘导航、图标映射、拖拽重排语义、多选模型。本规格只冻结行为契约与接口假设；**不含**业务代码、不实现多节点分节编辑器（T5.12）、不实现节点内容编辑（M5）。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4）。上游 C++ 只作规格来源与 oracle，不逐行翻译（D5）。

## 0. 证据等级与复现命令

| 标记 | 含义 | 本规格来源 |
| --- | --- | --- |
| [H] | 计划/仓库内契约 | `docs/rust/REIMPLEMENTATION_PLAN.md` §7.5/§10.5；`docs/rust/spec/core-model.md`；`docs/rust/spec/config-keys.md` §3.2/§3.6/§3.9 |
| [S] | 上游源码 | `out/oracle-src/src/ct/ct_treestore.cc/.h`、`ct_main_win.cc`、`ct_main_win_events.cc`、`ct_main_win_multi_node_events.cc`、`ct_main_win.h`、`ct_const.h`、`ct_types.h`、`ct_actions_tree.cc`、`MULTI_NODE_EDITOR.md` |
| [T] | fixture 实测 | `crates/ct-testkit/fixtures/**`（只读真值） |
| [R] | 规格推理/任务约定 | 尚无运行期证据的条目，登记于 §9 风险表 |

复跑取证命令（仓库根目录）：

```bash
# 树模型列与图标/辅助图标
grep -n "CtTreeModelColumns" out/oracle-src/src/ct/ct_treestore.h
sed -n '1166,1215p' out/oracle-src/src/ct/ct_treestore.cc      # 图标尺寸与 get_node_icon
sed -n '1325,1365p' out/oracle-src/src/ct/ct_treestore.cc      # 辅助图标 8 组合成
# 拖拽重排
sed -n '705,760p' out/oracle-src/src/ct/ct_main_win_events.cc
sed -n '417,470p' out/oracle-src/src/ct/ct_main_win_multi_node_events.cc
# 多选概念
grep -n "curr_tree_iter\|tree_cursor_iter\|selected_tree" out/oracle-src/src/ct/ct_main_win.h
cat out/oracle-src/MULTI_NODE_EDITOR.md
# 图标清单与主题变体
find out/oracle-src/icons -type f | wc -l                      # 848
ls out/oracle-src/icons/Breeze_Light_icons out/oracle-src/icons/Breeze_Dark_icons | wc -l
sed -n '285,420p' out/oracle-src/src/ct/ct_const.h             # _NODE_CUSTOM_ICONS
sed -n '587,599p' out/oracle-src/src/ct/ct_const.h             # NODE_CHERRY_ICONS
```

## 1. 与 T4.1 Shell 的接口对接点（B 阶段已对齐 T4.1 定稿）

> T4.1 已合入 reimpl（merge `644d32a6` + lock `63fd8a4e`），真实 API 见
> `crates/ct-ui/src/{app,shell_state,theme,config,keys,commands}.rs` 与规格
> `docs/rust/spec/ui-shell.md`。B 阶段对接结果如下；与 A 阶段假设的差异记入
> §9 OBS。

shell（T4.1）现状：

1. **文档句柄**：`TreeView::new(doc: Arc<Document>, config: TreeIconConfig,
   colors: ShellColors)`。shell 加载并持有 `Arc<Document>`，树侧栏只读投影，
   不持有 `Document` 可变所有权。
2. **面板槽位**：`ShellState.slots.tree: Slot { Empty, Reserved, Attached }`，
   可见性 `ShellState.visibility.tree`；`app.rs` body 行内 180 px 树槽位。
   `TreeView` 实体自包含，可由 shell `cx.new(...)` 构造；**本阶段尚未把实体
   挂进 `ShellApp`**，槽位接线留 shell/T4.3 合并阶段（见 §9 OBS-接线-1）。
3. **配置快照**：`TreeIconConfig { mode, default_icon_text, aux_icon_hide }`
   由 shell 从 `UiConfig` 快照传入；`tree_font / tree_tooltips /
   tree_click_expand / tree_click_focus_text / cherry_wrap_ena /
   cherry_wrap_width` 本阶段尚未消费（OBS-3、OBS-6）。
4. **主题与字体**：`ShellColors { background, foreground }` 传入；选中高亮
   暂用中性占位色，`tt_sel_fg/tt_sel_bg` 与字体族待 T4.3 主题 token
   （OBS-8）。
5. **命令/快捷键注册表**：树命令由 shell `CommandRegistry` 统一收口；T4.2
   不自行绑定全局快捷键。
6. **回调出口**：`TreeView::set_on_select(SelectCallback)` 预留 T4.4 选中
   回调；`on_selection_change` / `on_activate_node` 事件出口本阶段未接线
   （OBS-接线-2，待 shell/T4.3 对接）。

T4.2 对外定型 API（`crates/ct-ui/src/tree/**`）：

- GPUI 实体：`TreeView::new / set_on_select / cursor_node / selected_nodes /
  selected_roots / reveal_and_select / toggle_expand`。
- 纯逻辑（display-free，可无头单测）：`visible_rows / ancestor_chain /
  descendant_counts`；`SelectionModel`；`resolve_drop / moving_roots /
  DropIntent / DropPosition / DndError / ResolvedDrop`；`primary_icon /
  aux_icon / icon_bytes / NodeIconMode / TreeIconConfig`。

## 2. 树模型与数据来源

### 2.1 数据来源（只读投影）

- 树视图的唯一数据真值是 `ct-core` 的 `Document` → `NodeTree`（契约见 `core-model.md` §2）：`NodeId`、父子关系、子列表顺序、`NodeEntry { data, content, shared_master_id }`。
- **全量加载，不做按需懒加载节点**：M4 阶段文档已整体读入内存（L1 读路径）；树视图对整棵 `NodeTree` 做投影。视口懒加载仅指 **GPUI 行实体的虚拟化**（§3），不是节点数据懒加载。
- 节点排序：严格按 `NodeTree` 子列表顺序（即上游 `children.sequence` 1-based 位置）；树视图不自创排序、不按名字/时间二次排序。
- 根：`NodeId::ROOT(0)` 为隐式根，不可见；顶层节点挂在其下。
- 共享节点：`shared_master_id = Some(master)` 时，**显示名/语法/图标/样式按 master 节点解析**（`core-model.md` §2.2、§7.5）；原始行字段保留在 `data`/`content` 仅供回写，树视图不展示影子字段。master 尚未解析到的边界情形按 §9 OBS-2。

### 2.2 行内容派生

每个可见行由以下派生（上游 `CtTreeModelColumns`，`ct_treestore.h:59-80` [S]）：

| 派生项 | 来源（`NodeData`/`NodeEntry`） | 备注 |
| --- | --- | --- |
| 节点名 | `data.name` | 共享节点取 master 名 |
| 文本样式 | `data.is_bold / is_italic / is_underline / is_strikethrough / foreground_rgb24` | 对齐上游行内 Pango 样式；前景空回落主题 `tt_def_fg` |
| 主图标 | §5.1 规则，入参 `depth`、`data.syntax`、`data.custom_icon_id` | 共享节点按 master |
| 辅助图标 | §5.2 规则，入参 `data.is_readonly`、书签态、`exclude_me/children_from_search` | `aux_icon_hide=true` 时整体隐藏（§3.2 配置） |
| 书签态 | `Document.bookmarks` 中是否存在该 `node_id` | 与 T4.4 同源 |
| 只读态 | `data.is_readonly` | §7.4、T4.4 §5 |
| 排除搜索态 | `data.exclude_me_from_search || exclude_children_from_search` | 仅辅助图标/提示，不在树侧做搜索 |

### 2.3 与 core 的边界

- T4.2 **不修改** `ct-core`：增删节点、改父子、改序、改书签均属写路径（M2/M5）。树视图只读遍历 `NodeTree`；拖拽重排的**语义契约**冻结于 §6，实际 `NodeTree::move_node` 写调用在 M4 是否接线见 §9 OBS-1。
- 不引入 `rusqlite/quick-xml` 等存储依赖进 `ct-ui`（计划 §3 依赖硬规则）；`ct-ui` 仅可依赖 `ct-core` 与 `gpui-kit`（`ct-editor` 边界不越过）。

## 3. 虚拟列表 / 视口渲染策略

### 3.1 可见行集合派生

- 维护「展开集合」`expanded: HashSet<NodeId>`（初始态见 §3.4）。可见行 = 从根子节点出发的前序遍历：节点可见 ⟺ 其所有祖先均在展开集合中；折叠节点自身可见、其子树不可见。
- 派生顺序：深度优先前序，兄弟顺序同 `NodeTree`；产出 `Vec<Row>`，每行携带 `node_id`、`depth`、父子链、是否有子节点、展开/折叠箭头态。
- 共享节点、空叶子节点均占一行；不按内容长度过滤行。

### 3.2 视口与行实体

- 虚拟化只实例化可见区间内的行实体：按当前视口高度与统一行高计算可见 `[start, end)` 区间，区间外回收；滚动时增量补/收行，不为万节点预建全行实体。
- 行高：M4 取**统一行高**（由 `tree_font` 字号派生，对齐上游 `get_tree_icon_size` 的字号口径，`ct_treestore.cc:1166-1177` [S]）；多行换行（`cherry_wrap_ena`/`cherry_wrap_width`）若 GPUI 行内换行成本过高，按 §9 OBS-3 降级为单行截断 + tooltip。
- 行缓存：节点名/样式/图标 id 等派生值按 `NodeId` 缓存；树数据变更（M5 接线后）使缓存失效重算。
- 缩进：行前缀宽度按 `depth` 缩进；展开/折叠箭头占位固定宽度。

### 3.3 滚动

- 垂直滚动跟随可见区间；拖拽悬停边缘自动滚动（上游 `_on_treeview_drag_motion` 边缘滚动，`ct_main_win_events.cc:705-735` [S]）在 B 阶段按 GPUI 滚动等价能力实现；水平滚动默认关闭，长名截断。
- 滚动位置保持：切换节点/书签跳转/链接跳转后 `reveal_and_select` 必须把目标行滚动进视口中心或顶部（对齐上游 `set_cursor_safe` 行为）。

### 3.4 初始展开/折叠态

- 上游 `rest_exp_coll`（`FROM_STR / ALL_EXP / ALL_COLL`，`config-keys.md` §3.2）决定打开文档时的初始展开态；从 `expcol_<N>` 串恢复上次展开状态属会话恢复（T4.1 职责，T4.2 只消费 shell 传入的初始展开集合）。
- M4 缺省：无配置时全部顶层展开、子层折叠（与上游 `FROM_STR` 缺省口径待 B 复核，见 §9 OBS-4）。

## 4. 展开折叠状态与键盘导航

### 4.1 展开/折叠

- 点击箭头 / 按配置 `tree_click_expand`：点击节点行切换展开折叠（上游 `ct_main_win_events.cc:147-202` [S]）；`tree_click_focus_text` 控制点击行是否把焦点转给文本视图（T4.3），树侧只发事件，不直接操作编辑器。
- 展开动作：`expand_row`（含子孙递归展开为可选；上游 `expand_row(path, open_all)`）；折叠动作 `collapse_row`。
- 折叠已展开节点不丢失其子孙的展开态（再次展开恢复），对齐上游 GTK TreeView 语义；M4 若 GPUI 实现成本高，按 §9 OBS-5 记录降级。

### 4.2 键盘导航（M4 最小集）

| 按键 | 行为（对齐上游 TreeView 焦点态） |
| --- | --- |
| ↑ / ↓ | 光标上移/下移一个可见行；Shift 按住进入范围多选（§7.2） |
| ← | 折叠当前节点；无子节点时移到父节点（上游等价行为） |
| → | 展开当前节点；已展开时移到第一个子节点 |
| Home / End | 跳到首行 / 末行 |
| 回车 / 双击 | 激活节点（`on_activate_node`），焦点转编辑器（受 `tree_click_focus_text` 等价配置约束） |

- 快捷键冲突与全局绑定由 T4.1 命令注册表收口；本表只规定树内焦点态语义。
- M4 不实现树内重命名、节点新建等编辑快捷键（M5）。

## 5. 图标映射

### 5.1 主图标规则（`get_node_icon(depth, syntax, custom_icon_id)`，`ct_treestore.cc:1195-1215` [S]）

按以下顺序首条命中：

1. `custom_icon_id != 0` → 取图标表 `_NODE_CUSTOM_ICONS[custom_icon_id]`；索引越界或表项为 `nullptr` → 回退 `NODE_ICON_NO_ICON_ID(26)`（`ct_node_no_icon`）。
2. 配置 `nodes_icons == "n"`（`NODE_ICON_TYPE_NONE`）→ `NODE_ICON_NO_ICON_ID(26)`。
3. `syntax ∈ { "custom-colors", "plain-text" }`（`RICH_TEXT_ID / PLAIN_TEXT_ID`）：
   - `nodes_icons == "c"`（`NODE_ICON_TYPE_CHERRY`）→ `NODE_CHERRY_ICONS[depth % 11]`（11 个樱桃配色循环，`ct_const.h:587-599`）；
   - 否则（`"b"`，`NODE_ICON_TYPE_CUSTOM`）→ 配置 `default_icon_text` 对应的图标 id（缺省 25，`ct_node_bullet`）。
4. 其余（代码型节点）→ `get_code_icon_name(syntax)`：按语言规格 id 映射到代码图标（`ct_code` 等）；未识别语法回退默认文本图标。

- 图标表 `_NODE_CUSTOM_ICONS` 共 **133** 项（索引 1..133；0 占位永不使用），清单以上游 `ct_const.h:285-420` 为准，B 阶段固化为 Rust 常量表。
- 共享节点：主图标入参加 master 节点的 `depth/syntax/custom_icon_id`（§2.1）。

### 5.2 辅助图标规则（`ct_treestore.cc:1331-1360` [S]）

三态布尔组合（只读 `ro` × 书签 `bookmark` × 排除搜索 `excl`）→ 辅助图标名：

| ro | bookmark | excl | 辅助图标 |
| --- | --- | --- | --- |
| ✓ | ✓ | ✓ | `ct_ghostlockpin` |
| ✓ | ✓ | ✗ | `ct_lockpin` |
| ✓ | ✗ | ✓ | `ct_ghostlock` |
| ✓ | ✗ | ✗ | `ct_locked` |
| ✗ | ✓ | ✓ | `ct_ghostpin` |
| ✗ | ✓ | ✗ | `ct_pin` |
| ✗ | ✗ | ✓ | `ct_ghost` |
| ✗ | ✗ | ✗ | 无（空） |

- 配置 `aux_icon_hide=true` 时辅助图标整列隐藏（上游 `rColPixbufAux` 可见性，`ct_treestore.cc:990-996` [S]）。
- 辅助图标与主图标并列渲染；辅助图标缺失时留空占位，不挤压主图标。

### 5.3 资产目录、主题变体与回退

上游 `icons/` 共 **848** 个文件（`[S]` 实测 `find icons -type f | wc -l`）：

- 根目录平铺 `ct_*.svg` / `cherry_*.svg` 主图标；
- `48px/`：樱桃配色 48px 变体；
- `Breeze_Light_icons/`、`Breeze_Dark_icons/`：各 155 个，明暗主题变体；
- `cherrytree.svg/.ico`：应用图标（树侧栏不使用）。

规则（B 阶段落地）：

1. **解析**：图标名 → 资产文件按「当前主题变体目录 → 根平铺目录 → 48px 目录」顺序解析；主题变体随 shell 主题（明/暗）选择，映射表由 B 阶段对照上游 `Breeze_*_icons` 目录清单固化。
2. **回退**：解析失败 → `ct_node_no_icon`（26）；再失败 → 不绘制图标（留空），不得 panic、不得渲染破损占位。
3. **尺寸**：渲染尺寸由 `tree_font` 字号派生（上游口径：字号 ≤0 → 16px；否则 `max(8, fontSize*16/10)`，`ct_treestore.cc:1166-1177` [S]）；GPUI 侧按等价 pt 尺寸换算。
4. **资产打包**：图标 SVG 由 B 阶段拷贝进 `crates/ct-ui/assets/` 并编译期内嵌（`include_str!/include_bytes!` 或 GPUI 资产注册，方式 B 定）；运行时**不读取** `out/`、上游源码树或系统图标主题目录。**本任务（A 阶段）不修改 `out/` 任何文件**；资产清单与 SHA-256 基线在 B 阶段随实现回填。
5. 不移植 `icons/` 中与树无关的菜单/编辑器/工具栏图标；树侧仅拷贝 §5.1/§5.2 用到的图标名集合。

## 6. 拖拽重排语义

### 6.1 拖拽来源与选中集（`ct_main_win_events.cc:707-715`、`ct_main_win_multi_node_events.cc:830-840` [S]）

- 拖拽载荷为源行树路径；拖拽选中集 = 当前多选集合；若起始行不在选中集中，拖拽集退化为单行。
- 拖拽动作类型为 **MOVE**（上游 `GDK_ACTION_MOVE`）；不做复制拖拽（复制走剪贴板，M5）。

### 6.2 落点位置（`_move_tree_nodes_on_drop`，`ct_main_win_multi_node_events.cc:417-470` [S]）

`get_dest_row_at_pos(x, y)` 给出落点行 `drop` 与位置 `position`：

| position | 新父节点 `new_parent` | 锚点兄弟 |
| --- | --- | --- |
| `BEFORE` | `drop.parent()` | `drop` 行；向前跳过已在移动集中的前驱，无可插位置时置 `set_first` |
| `AFTER` | `drop.parent()` | `drop` 行 |
| `INTO`（落入行内） | `drop` 节点 | 追加为 `drop` 的末个子节点 |

### 6.3 拒绝规则（上游错误对话框语义，B 阶段映射为 core 错误/拒绝）

1. 落点行本身 ∈ 移动集 → 拒绝（无操作）。
2. `new_parent` 是任一移动节点的后代（含自身）→ 拒绝，上游报错「The new parent can't be one of his children!」；映射到 `NodeTree::move_node` 的 `WouldCreateCycle`（`core-model.md` §2.4）。
3. 多选移动集必须**同父**：跨父节点多选拖出 → 上游报错「Multiple selected nodes must have the same parent.」；B 阶段拒绝整批，不部分移动。
4. 移动集取「选中根」：选中节点的祖先若也在选中集中，仅移动根，子树随动（对齐 `selected_tree_root_iters` 语义，`MULTI_NODE_EDITOR.md` Targeting Model）。

### 6.4 落点后行为

- 移动成功后按 `NodeTree::move_node(id, new_parent, index)` 口径落位（索引为摘除旧父后目标子列表中的插入位置，`core-model.md` §2.3）。
- **Shift 按住拖拽**（`keep_focus`）：移动后保留原选中集与游标焦点；未按住：上游在 idle 回调恢复选中集与游标（`restore_tree_selection`，`ct_main_win_events.cc:836-839` [S]）。
- 写路径边界：见 §9 OBS-1（M4 只读浏览波次内，拖拽是否实际落树写调用待 A0 按 M4 Gate 口径决定；本规格冻结语义，不冻结接线时点）。

## 7. 多选模型

### 7.1 四个分离概念（对齐 `MULTI_NODE_EDITOR.md` Targeting Model [S]）

| 概念 | 上游 | Rust 侧对应 | 用途 |
| --- | --- | --- | --- |
| 焦点编辑器节点 | `curr_tree_iter()` | `active_editor_node()`（由 shell/编辑器层回填，树侧缺省 = 游标） | 文本编辑/格式/剪贴板/状态栏信息 |
| 树游标 | `tree_cursor_iter()` | `cursor_node()` | 单目标操作：新建节点、改属性、导入父节点等 |
| 完整选中集 | `selected_tree_iters()`（树序、按 data holder 去重） | `selected_nodes()` | 多选展示、批量操作入参 |
| 选中根 | `selected_tree_root_iters()` | `selected_roots()` | 批量树操作：删除/复制/共享/书签/链接/导出等 |

- 树视图选择模式为 **multiple**（上游 GTK `SELECTION_MULTIPLE`，`MULTI_NODE_EDITOR.md` Selection Flow）；不存在单选锁死。
- 共享节点去重：解析到同一 data holder（同一 master）的多个选中行折叠为一条，保留树序首个路径。

### 7.2 选择交互

| 操作 | 语义 |
| --- | --- |
| 左键点击 | 选中单行，游标移到该行（清空其余选择） |
| Ctrl/Cmd + 点击 | 切换该行选中态，游标移到该行，其余选择保持 |
| Shift + 点击 | 以锚点行（anchor）到点击行为区间做范围选择；区间内全部选中 |
| Shift + ↑/↓ | 以锚点为一端、光标移动方向扩展/收缩范围 |
| 空白处点击（若 shell 提供） | 清空选中集；M4 可暂缓 |

- 锚点（anchor）与游标（cursor/focus）分离记录：Shift 范围选择以锚点为固定端；点击后锚点更新为新点击行。
- 选中集顺序 = 树前序；对外 `Vec<NodeId>` 按树序返回。

### 7.3 多节点操作约束（M4 仅记录，批量操作在 M5/T5.12 接线）

- 单目标树动作只作用于游标节点，即使焦点落在另一选中分节（`MULTI_NODE_EDITOR.md`：「Single-target tree actions use the tree cursor even when focus is inside another selected section」）。
- 批量动作作用于选中根；含子节点时整子树随动，不重复选中后代。
- 只读翻转：对选中集批量切换只读态时，统一取游标节点当前值的反值（`MULTI_NODE_EDITOR.md`：「Read-only toggling applies to every selected data holder and sets them all to the inverse of the tree cursor node's current value」）。
- 树移动动作要求选中根同父（§6.3）；兄弟排序按各自同父组分别排序。

### 7.4 只读节点在选模型中的规则

- 只读节点**可被选中**；选择、导航、跳转不受限。
- 只读节点上的编辑类动作（重命名、改语法、增删子树、改书签属性等）由编辑器/命令层拦截；树侧只负责展示只读态（§2.2、§5.2 辅助图标 + T4.4 §5 头部锁标）。
- M4 只读浏览波次：树侧不提供任何写动作入口。

## 8. 验收命令与指标（B 阶段执行）

### 8.1 单元测试（纯逻辑，不碰 GPUI 窗口）

- 可见行派生：展开集合 → 前序可见行向量；折叠子树不出行；祖先链可见性判定。
- 图标映射：§5.1 四类分支 × 边界（越界 id、`nullptr` 表项、code 语法、共享节点）；§5.2 八组合成表全枚举；`aux_icon_hide` 隐藏。
- 拖拽落点：§6.2 三位置 → 新父/锚点；§6.3 四类拒绝规则；同父校验；选中根裁剪。
- 多选模型：点击/Ctrl 切换/Shift 范围/锚点-游标分离；共享 master 去重；树序输出。
- 命令（M4 口径，离线锁文件）：

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true
cargo test -p ct-ui tree --offline --locked
cargo test -p ct-ui --offline --locked
bash scripts/check.sh
```

### 8.2 Xvfb 冒烟与性能

- 冒烟：Xvfb 下启动应用加载 fixture 文档，树渲染无空白/错位/ panic；截图存 `out/`（不入库，D6）。
- 性能目标（万节点合成树）：
  - 合成 **10,000** 节点树（可配置深度/扇出）；初始可见区间首屏渲染、连续垂直滚动帧耗时不慢于 M0 记录的原版基线 20%（D2 阈值，`acceptance.md` 性能行）；
  - 万节点下不为全量节点建 GPUI 行实体（实例化数量 ≈ 视口可见行数 + 缓冲）；
  - 展开/折叠单节点不触发全树重建。
- 指标数值与基线对比写入 `docs/rust/reports/T4.2.md`；阈值未达标按 §9 风险表登记，不自行放宽（计划 §11）。

### 8.3 走查清单（L4）

- fixture 文档逐节点走查：名/样式/主图标/辅助图标与上游一致（截图对照 `out/`）。
- 展开折叠、键盘导航、Ctrl/Shift 选择、拖拽落点位置视觉提示与上游一致。
- 只读/书签/排除搜索三态图标组合正确。

## 9. 已知差异、OBS 与风险登记

| 编号 | 项 | 等级 | 处置 / 待办 |
| --- | --- | --- | --- |
| OBS-1 | M4 为只读浏览波次：拖拽重排的 `NodeTree::move_node` 写调用是否在本任务接线，还是仅冻结语义、写路径留 M5 | [R] | A0 按 M4 Gate 口径拍板；B 阶段任务卡回填接线时点 |
| OBS-2 | 共享节点 master 尚未解析到（master 缺失/未读入）时的展示降级：上游回退影子行并记 error 日志（`ct_treestore.cc:1240-1247` [S]） | [S] | B 阶段对齐：回退展示影子 `data.name`，记 `tracing::warn`，不 panic |
| OBS-3 | 长节点名多行换行（`cherry_wrap_ena/width`）在 GPUI 虚拟行内的行高成本；若不支持，降级单行截断 + tooltip | [R] | B 阶段 spike 后回填；降级项登记 `known-diffs.md` |
| OBS-4 | `rest_exp_coll=FROM_STR` 初始展开态与 `expcol_<N>` 恢复串的解析属会话恢复，T4.2 仅消费 shell 传入集合 | [S] | T4.1 定稿后对齐；缺省初始态 B 复核上游默认值 |
| OBS-5 | 折叠后保留子孙展开态（再次展开恢复）在 GPUI 虚拟列表下的实现成本；不支持则降级「折叠即清空子层展开态」 | [R] | B 阶段评估；降级需登记 known-diffs |
| OBS-6 | 树 tooltip（`tree_tooltips`）内容：节点名/标签/链接提示，上游 `ct_main_win.cc` hover 链路；M4 可暂缓 | [S] | 与 T4.3/T4.4 协商落点；不阻塞树渲染 |
| OBS-7 | 上游图标主题依赖系统 icon theme 加载；Rust 内嵌资产的明/暗变体映射表需 B 阶段对照 `Breeze_*_icons` 155 文件清单固化 | [S] | B 阶段产出图标名→资产文件映射表与缺失回退用例 |
| OBS-8 | 树线（`tree_lines_visible`）、树右侧布局（`tree_right_side`）的 GPUI 等价呈现 | [S] | B 阶段按 GPUI 布局能力实现；差异登记 known-diffs |
| R-1 | gpui-rich 处于 pre 阶段，API 可能破坏性变更（计划 R1）；T4.2 只用 `gpui-kit` 公开安全 API，不直接依赖 `gpui` | [H] | 升级单独立任务，只改 ct-ui/ct-editor 与测试 |
| R-2 | Wayland 真机渲染未验证（spike §5）；v1 以 X11/Xvfb 为回归后端（D2） | [H] | 真机环境补验，记录差异 |

### 9.1 B 阶段落地情况（2026-12-27 回填）

| 编号 | B 阶段落地 |
| --- | --- |
| OBS-1 | 拖拽语义层已实现：`dnd.rs` 落点解析、四类拒绝规则、选中根裁剪、`keep_focus` 标志；**未**调用 `NodeTree::move_node`，实际写路径留 M5。 |
| OBS-2 | master 缺失时回退影子 `entry` 展示，不 panic；当前无 `tracing::warn`（ct-ui 未引入日志依赖）。 |
| OBS-3 | 长名换行（`cherry_wrap_ena/width`）未实现；行内按单行文本渲染，换行/截断+tooltip 降级待 T4.3 渲染层。 |
| OBS-4 | 展开集合初始为空（顶层可见、子层折叠）；`rest_exp_coll` 与 `expcol_<N>` 恢复串未消费，会话恢复留 T4.1/shell。 |
| OBS-5 | 折叠即从展开集合移除该节点，子孙展开态未持久保留（降级：再次展开时子层重新折叠）。 |
| OBS-6 | 树 tooltip 未实现。 |
| OBS-7 | 仅内嵌根平铺 372 个 SVG（4.8 MB，无单文件 >1 MB）；`48px/`、`Breeze_Light_icons/`、`Breeze_Dark_icons/` 主题变体目录未拷贝，明暗变体映射延后。 |
| OBS-8 | 树线（`tree_lines_visible`）未绘制；树槽位固定左侧 180 px；选中高亮为中性占位色（非 `tt_sel_bg`）。 |
| OBS-接线-1 | `TreeView` 实体已定型但**尚未挂载**进 `ShellApp`；`slots.tree` 仍为 `Reserved` 占位，shell 组装留合并阶段。 |
| OBS-接线-2 | Ctrl/Shift 修饰检测与键盘导航（↑/↓/←/→/Home/End/回车）GPUI 事件接线未完成；`SelectionModel::click/move_cursor` 语义已就绪，修饰解析与 key dispatch 待 shell/T4.3。 |
| OBS-接线-3 | `on_selection_change` / `on_activate_node` 事件出口未接线；`set_on_select` 回调已预留供 T4.4。 |
| OBS-性能 | 派生值未按 `NodeId` 缓存；当前每次 `render` 重算 `visible_rows`。10,000 节点投影实测 14 ms（见报告 §6），缓存按需在 M5 数据变更接线后补。 |

## 10. 给 C 的独立审查清单

1. 边界：未改 `ct-core/**`、`ct-format/**`、`ct-storage/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`；`ct-ui` 未引入 `gpui` 直连或存储类依赖；无 `unsafe`。
2. 模型投影：父子/根/顺序/共享 master 解析与 `core-model.md` 一致；未自创排序；可见行派生不变量正确（祖先链可见、折叠子树不出行）。
3. 图标：§5.1 分支顺序与回退、§5.2 八组合成表逐枚举核对；资产未读 `out/` 或系统主题目录；缺失回退不 panic。
4. 拖拽：§6.2 位置→新父映射、§6.3 拒绝规则（自身/后代环/同父/选中根裁剪）与上游一致；移动索引口径对齐 `NodeTree::move_node`。
5. 多选：四概念分离；Ctrl/Shift/锚点语义；共享 master 去重；树序输出；只读节点可选不可写。
6. 测试：单测覆盖 §8.1 全部分支；Xvfb 冒烟与万节点性能指标可复现；OBS 降级项已登记 known-diffs。

## 11. 禁止 / 边界

- 不写业务代码（A 阶段）；B 阶段只在 `crates/ct-ui/src/tree/**` 与 `crates/ct-ui/assets/**` 写域内落地。
- 不实现多节点分节编辑器、25 节分页、编辑器绑定（T5.12）；不实现节点内容编辑、剪贴板、上下文菜单编辑项（M5）。
- 不修改 `out/`、fixtures、门禁脚本、`status.json`；不 push、不 merge；不改动主仓库或其他 worktree。
- 不新增未登记三方依赖；不使用 `unsafe`；不绕过计划 §3 依赖硬规则。
