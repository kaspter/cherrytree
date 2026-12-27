# T5.11 查找替换接入编辑区规格（M5 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 `ct-search` 引擎（T3.1）到编辑区/外壳的接入：查找/替换对话框状态、当前匹配高亮与跳转、前进/后退迭代、单条/全部替换、选项接线、快捷键、只读与多节点边界、事务分组；`crates/ct-editor/**` + `crates/ct-ui/**` 模块/API 草案与场景矩阵。
> 阶段边界：本文件是 **A 阶段规格**；T5.1 文档桥、T4.4 ShellApp 接口尚未全部合入，依赖处标注 `[T5.1-ALIGN]` / `[T4.4-ALIGN]`（§11）。本任务不改产品代码、不改 core/search/storage/testkit、不新增三方依赖、不改 Cargo。
> 关联规格：`search.md`（T3.1 引擎冻结 API 与语义）、`editor-transactions.md` §5.1（替换事务分组）、`text-input-ime.md`（选区/滚动定位）、`ui-shell.md`（命令注册表/快捷键/`ShellApp`）、`statusbar-navigation.md`（状态栏匹配计数）。

## 1. 范围与边界

### 1.1 本任务覆盖

| 能力 | 上游入口 | 证据 |
| --- | --- | --- |
| 打开查找对话框（当前节点内容 / 全部节点） | `find_in_selected_node` / `find_in_multiple_nodes_act` | `ct_menu_actions.cc:396,398` |
| 打开替换对话框（当前节点 / 全部节点） | `replace_in_selected_node` / `replace_in_multiple_nodes` | `ct_menu_actions.cc:404,406` |
| 再次查找（前进）/ 查找后退 | `find_again_iter` / `find_back_iter`（F3 / F4） | `ct_actions_find.cc:311-369`、`ct_menu_actions.cc:400,402` |
| 替换当前匹配 / 再次替换 | `replace_again`（F6） | `ct_actions_find.cc:389-396`、`ct_menu_actions.cc:409` |
| 全部替换 | `replace_all` 路径（对话框 Replace All） | `ct_actions_find.cc:780-951` |
| 匹配高亮 / 当前匹配定位 | 迭代态 `_s_state` + 文本视图选区 | `ct_actions_find.cc:86-126,197-310` |
| 选项接线：大小写/整词/起始词/范围/链接目标/排除覆盖 | `CtSearchOptions` 复选框 | `ct_dialogs_find.cc:208-231`、`search.md` §2.2 |

### 1.2 本任务不覆盖

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| 匹配算法/匹配集合生成 | T3.1 `ct-search` | 本任务只调用 `find_matches/count_matches/replace_one/replace_all` |
| 正则/多词 AND-OR/忽略变音符/时间过滤 | v1 不支持（KD-S1） | 引擎 `SearchError::RegexUnsupported/DeferredOption`；UI 对应控件禁用/隐藏 |
| 从光标处起迭代、跨节点方向游标 | v1 不支持（KD-S1） | 引擎固定前序；v1 迭代在整份匹配列表上做前后索引移动 |
| 多节点分节显示/每节独立查找 | T5.12 | 多节点编辑器落地后再分节迭代 |
| 替换后二次查找/结果对话框分页 | 后续波次 | v1 匹配计数在状态栏/对话框内显示 |
| 拼写检查建议 | T5.10 | 与本任务独立 |

### 1.3 上游取证清单

- [S] `ct_actions_find.cc:47-126`（单节点查找流程、`_s_options/_s_state` 初值）、`:178-310`（多节点迭代）、`:311-369`（前进/后退）、`:389-396`（再次替换）、`:622-678`（正则构造，v1 禁用）。
- [S] `ct_dialogs_find.cc:109-231`（查询/替换组合框、选项复选框、多词单选）、`:137`（空 query 禁用 OK）。
- [S] `ct_menu_actions.cc:392-415`（命令 ID、快捷键、上下文）。
- [H] `search.md` §2（冻结 API）、§3（语义/排除位域/共享节点）、§4（替换可替换矩阵/只读跳过）、§5（上游选项 → v1 状态映射）；`crates/ct-search/src/{lib,options,matching,replace}.rs`。

## 2. 引擎复用（不重写匹配语义）

- 直接复用 `ct-search` 公开 API（`search.md` §2，冻结签名）：
  - `SearchOptions { match_name, match_tags, match_content, match_case, whole_word, start_word, override_exclusions, scope_root, replace_in_link_targets }`；
  - `find_matches(document, query, options) -> Result<Vec<SearchMatch>, SearchError>`；
  - `count_matches(...) -> Result<usize, SearchError>`；
  - `replace_one(document, query, replacement, &SearchMatch, options) -> Result<ReplaceReport, SearchError>`；
  - `replace_all(document, query, replacement, options) -> Result<ReplaceReport, SearchError>`。
- 匹配集合顺序、去重、字段归属、跨 span 样式口径、锚点 offset 簿记、只读跳过统计全部以 `search.md` §3/§4 为准；本任务不在编辑器层二次过滤或改判字段。
- 引擎错误类型 `SearchError` 原样上抛：`EmptyQuery`（对话框禁用 OK）、`InvalidScopeRoot`、`MatchNotFound`、`RegexUnsupported`、`DeferredOption`、`ReplaceUnsupported`、`NodeReadOnly`、`AnchorIndexOutOfRange`；编辑器层映射为 UI 消息，不 panic。

## 3. 编辑器侧会话状态（冻结模型）

### 3.1 `FindSession`

```text
pub struct FindSession {
    pub options: SearchOptions,
    pub query: String,
    pub replacement: String,
    pub matches: Vec<SearchMatch>,   // 最近一次 find_matches 快照
    pub current: Option<usize>,     // matches 内索引；None = 未定位
    pub direction: Direction,       // Forward / Backward
    pub scope: Scope,               // SelectedNodeSubtree | WholeDocument
    pub replace_active: bool,       // 替换流程中（对齐上游 replace_subsequent）
}

pub enum Direction { Forward, Backward }
pub enum Scope { SelectedNodeSubtree, WholeDocument }
```

- 会话归属：外壳 `ShellApp` 持有单个全局 `FindSession`（对齐上游 `_s_options/_s_state` 全局单例，`ct_actions_find.cc:47-50`）；切换节点不清空选项与历史查询；匹配快照在查询/选项/文档变更后失效重算。`[T4.4-ALIGN]`
- 选项持久化：`SearchOptions` 与最近查询/替换串对齐上游 `s_options` 跨会话保留；v1 不写配置文件（外壳不写用户配置，`ui-shell.md` §121）；会话内有效。
- 匹配快照失效条件：文档内容变更、当前节点切换、`scope_root` 变更、选项变更；失效后 `current=None`，下次迭代先重算。

### 3.2 迭代语义（v1 口径）

1. **打开/应用查询**：`find_matches` 全量求集合；`current` 定位到首个匹配（Forward）或末个（Backward）；空集合 → 状态栏/对话框显示 0 匹配，选区不变。
2. **下一个（F3 / Find Again）**：`current` 按方向 +1/-1；到达首尾后回绕（wrap）到另一端；回绕记一次到达边界（对齐上游迭代语义，`ct_actions_find.cc:317-361`）。
3. **上一个（F4 / Find Back）**：方向取反后同 §3.2-2。
4. **定位**：匹配坐标 `MatchLocation::Content { block, span, span_start }` 经 T5.3 选区/滚动接口落到当前编辑区；元数据/锚点匹配（`Metadata`/`Anchor`）定位到所属节点并滚动到节点首/锚点位置（`[T5.1-ALIGN]`）。
5. **当前匹配高亮**：视图层叠加当前匹配选区；全量匹配高亮为渲染层装饰（v1 不修改 span 样式；能力边界见 §7）。
6. **范围**：`SelectedNodeSubtree` → `scope_root = Some(selected_node)`；`WholeDocument` → `None`；与上游 "Only Selected Node and Subnodes" 复选框对齐（`search.md` §2.2 `scope_root`）。

### 3.3 替换语义

- **替换当前（Replace / Replace Again，F6）**：对 `current` 指向的 `SearchMatch` 调 `replace_one`；成功后前进到下一个匹配（对齐上游 `replace_again`：`replace_active=true` 后迭代，`ct_actions_find.cc:389-396`）；`MatchNotFound` → 快照失效重算；`NodeReadOnly`/`ReplaceUnsupported` → 计入报告，跳过并前进。
- **全部替换（Replace All）**：调 `replace_all`；`ReplaceReport { replaced, skipped_readonly, skipped_unsupported }` 在对话框/状态栏反馈；替换后匹配快照失效，可重新查找。
- 替换不跨节点弹出确认；只读节点匹配计入 `skipped_readonly`，不报错中断。

## 4. 选项与上游控件映射

| 上游控件（`ct_dialogs_find.cc`） | v1 `SearchOptions` | 状态 |
| --- | --- | --- |
| Match Case | `match_case` | 启用 |
| Whole Word | `whole_word` | 启用 |
| Start Word | `start_word` | 启用 |
| Override Exclusions | `override_exclusions` | 启用 |
| Replace in Link Targets | `replace_in_link_targets` | 启用（仅替换流程可见） |
| Regular Expression | `reg_exp` | **禁用**；引擎 `RegexUnsupported`（KD-S1） |
| Accent Insensitive | `accent_insensitive` | **禁用**（KD-S1） |
| More Words Exact/Disregard Order/Match Any | `pMultipleWordsSearchType` | **禁用**，固定精确字面量（KD-S1） |
| 节点名/标签/正文范围 | `match_name/match_tags/match_content` | 启用（v1 独立开关，`search.md` §3.6） |
| Only Selected Node and Subnodes | `scope_root` | 启用 |
| 时间过滤（创建/修改） | — | v1 不支持（KD-S1） |

- 空 query：对话框 OK/替换按钮禁用（对齐 `ct_dialogs_find.cc:137`）；调用层仍防 `EmptyQuery`。
- 查询/替换组合框历史：v1 会话内保留最近条目（对齐上游 `latest_searches/latest_replaces`，`ct_dialogs_find.cc:109-181`）；不持久化到配置。

## 5. 命令与快捷键（对齐 T4.1 命令注册表）

上游命令 ID/快捷键已在 `crates/ct-ui/src/commands.rs` 注册（T4.1 桩），本任务接线到 `FindSession`：

| 动作 | 命令 ID（commands.rs） | 快捷键 | 上游证据 |
| --- | --- | --- | --- |
| 快速节点选择（跳转） | `select_node` | Ctrl+Shift+G | `ct_menu_actions.cc:392` |
| 查找节点名/标签 | `find_in_node_names` | Ctrl+T | `:394` |
| 查找当前节点内容 | `find_in_node` | Ctrl+F | `:396` |
| 查找多节点 | `find_in_allnodes` | Ctrl+Shift+F | `:398` |
| 再次查找（前进） | `find_iter_fw` | F3 | `:400` |
| 查找后退 | `find_iter_bw` | F4 | `:402` |
| 替换当前节点 | `replace_in_node` | Ctrl+H | `:404` |
| 替换多节点 | `replace_in_allnodes` | Ctrl+Shift+H | `:406` |
| 再次替换 | `replace_iter_fw` | F6 | `:409` |
| 显示全部匹配对话框 | `toggle_show_allmatches_dlg` | Ctrl+Shift+A | `:411` |

- 快捷键冲突/未映射键沿用 T4.1 注册表口径；命令可用性随 `ActionContext`（Tree/Text/Global）与只读门禁切换（`ui-shell.md` §70）。
- v1 不新增快捷键；注册表未登记的组合不绑。

## 6. 门禁、多节点与事务边界

### 6.1 门禁

- 只读节点：查找照常（匹配可见）；替换跳过并计 `skipped_readonly`；不弹写操作入口之外的模态确认。
- 无可写节点/无选中节点：查找命令按外壳 `editable`/选中态禁用（对齐 T4.1 `ActionContext` 灵敏度）。
- 搜索排除位域（`exclude_me/children_from_search`）过滤由引擎执行；`override_exclusions` 开关可见。

### 6.2 多节点边界

- v1 匹配集合可跨节点（`WholeDocument` 范围）；迭代跨节点跳转经 T4.4 选中节点 + 滚动定位。
- T5.12 多节点分节编辑器落地前，分节内独立迭代不做；跨节行为以全局 `FindSession` 为准。

### 6.3 事务分组（对接 T5.2）

- 一次「替换当前」= 一个 `Atomic` undo 步；一次「全部替换」= 一个 `Atomic` 步（内部多节点/多匹配改写不拆步）；动作前 `break_coalescing()`。
- 查找/迭代/定位不产生文档变更，不入历史。
- 替换后快照失效；空替换（`replaced=0`）不入栈。
- 只读/不可替换字段跳过不计入成功变更；事务口径与 T5.2 §5.1「段落/结构动作」行对齐。

## 7. gpui-rich 能力边界与降级

| 能力 | 现状 | v1 口径 |
| --- | --- | --- |
| 当前匹配选区/滚动 | gpui-rich 选区模型可承载 | 经 T5.3 选区接口落位；跨节点定位先切节点再定位 |
| 全量匹配高亮 | 无内置查找高亮装饰 | v1 仅当前匹配选区高亮；全量装饰色待渲染层能力确认（OBS-02） |
| 替换后样式保留 | 引擎 `search.md` §4.2 跨 span 取首 span 样式 | 编辑器层不补样式合并 |
| 对话框组件 | 无现成查找对话框组件 | v1 薄视图层：组合框 + 复选框 + 计数 + 按钮；不引 UI 框架新依赖 |
| 正则/变音符/AND-OR | 引擎未实现 | 控件禁用；登记 KD-S1，不前端伪装可用 |

## 8. 公开 API 草案

### 8.1 `crates/ct-editor/src/find.rs`（或 `find/` 模块）

```text
pub enum FindError {
    Engine(SearchError),
    NoActiveDocument,
    SessionExpired,
    ReadOnly,
}

pub trait FindController {
    /// 以当前 options/query 重算匹配快照，定位首个/末个匹配。
    fn open(&mut self, scope: Scope, query: String, options: SearchOptions) -> Result<usize, FindError>;
    /// 下一个/上一个匹配；回绕。返回当前匹配索引。
    fn iterate(&mut self, direction: Direction) -> Result<Option<usize>, FindError>;
    /// 替换当前匹配并前进到下一个。
    fn replace_current(&mut self, replacement: &str) -> Result<ReplaceReport, FindError>;
    /// 全部替换。
    fn replace_all(&mut self, replacement: &str) -> Result<ReplaceReport, FindError>;
    fn session(&self) -> &FindSession;
    fn matches(&self) -> &[SearchMatch];
}
```

### 8.2 `crates/ct-ui/src/find_dialog.rs`（薄视图层）

```text
pub struct FindDialogState {
    pub query: String,
    pub replacement: String,
    pub options: SearchOptions,
    pub scope: Scope,
    pub match_count: usize,
    pub current_label: String,   // "3 / 12" 口径
}

/// 命令到会话的接线：open/next/prev/replace_current/replace_all；
/// UiMessage 出口对齐 ShellApp 既有消息通道（`ui-shell.md` §113 ViewSlots/UiMessage）。
```

- 模块建议：`ct-editor`：`find.rs`（会话状态 + 引擎调用 + 定位/替换纯逻辑）；`ct-ui`：`find_dialog.rs`（对话框状态/渲染/命令接线）、`commands.rs` 既有命令桩接会话。
- 约束：不 `panic!`/`unwrap`/`expect`（单测除外）；`#![forbid(unsafe_code)]`；gpui 类型不回渗 core；`FindError` `thiserror` 派生，`Send + Sync + 'static'`；引擎类型经重导出或透传，不在编辑器层复刻匹配语义。

## 9. 场景用例矩阵

> 引擎侧语义向量（字段/偏移/样式/只读/共享节点）已由 T3.1 S-01..S-50 覆盖；本矩阵只验收接入层行为。

| # | 场景 | 前置 | 操作 | 期望 |
| --- | --- | --- | --- | --- |
| FR-01 | 打开查找 | 文档含 3 处匹配 | Ctrl+F，输入 query | 快照 3 条；当前定位首条；计数 "1 / 3" |
| FR-02 | 前进迭代 | FR-01 | F3 ×2 | 索引 1 → 2；末条再按回绕到 0 |
| FR-03 | 后退迭代 | FR-01 | F4 | 定位末条；再按回绕到 0 后继续 |
| FR-04 | 无匹配 | 文档无命中 | 打开 | 计数 0；选区不变；不报错 |
| FR-05 | 空 query | — | 输入空串 | OK/替换禁用；`EmptyQuery` 防护 |
| FR-06 | 大小写开关 | "Alpha"/"alpha" | `match_case` 开/关 | 计数随引擎 `search.md` S-07/S-08 |
| FR-07 | 整词/起始词 | "foobar"/"foo bar" | `whole_word/start_word` | 命中口径对齐 S-10..S-15 |
| FR-08 | 范围：子树 | A 含子 B 均命中 | `scope_root=A` | 仅 A 子树命中；外节点不受影响（S-35） |
| FR-09 | 范围：全文档 | 多节点 | `WholeDocument` | 跨节点集合前序；迭代跨节点跳转 |
| FR-10 | 替换当前 | 1 处命中 | Replace | `replaced=1`；快照失效；前进无命中 |
| FR-11 | 替换当前·只读节点 | 只读节点命中 | Replace | `skipped_readonly=1`；文档不变；继续前进 |
| FR-12 | 全部替换 | 5 处命中（1 只读） | Replace All | `replaced=4, skipped_readonly=1`；快照失效 |
| FR-13 | 不可替换字段 | Tags/嵌入文件名命中 | Replace All | `skipped_unsupported` 计数；字段不变（S-50） |
| FR-14 | 快照失效重算 | 替换后文档变更 | 再按 F3 | 重新 `find_matches`；不使用陈旧 offset |
| FR-15 | 跨 span 替换样式 | 承 S-21/S-22 | Replace All | 替换文本取首 span 样式（KD-S3，引擎口径） |
| FR-16 | 链接目标开关 | Webs 链接命中 | `replace_in_link_targets` 开/关 | 开：替换链接目标；关：命中但跳过（S-46/S-47） |
| FR-17 | 排除位域 | 承 S-36/S-37 | 默认/`override_exclusions` | 过滤行为随引擎；开关可见 |
| FR-18 | 只读节点查找 | 只读节点命中 | 打开查找 | 匹配可见、可定位；替换入口跳过 |
| FR-19 | 禁用选项 | 正则/变音符/多词 | 打开对话框 | 对应控件禁用/隐藏；不调用引擎 deferred 路径 |
| FR-20 | 会话选项保留 | 切换节点后返回 | 再打开查找 | `options/query/replacement` 会话内保留；快照按新文档重算 |
| FR-21 | 替换事务 | 可写节点 | Replace / Replace All | 各一个 `Atomic` 步；undo 一次还原整次替换 |
| FR-22 | 命令接线 | 外壳命令注册表 | 触发 Ctrl+F/Ctrl+H/F3/F4/F6 | 命中 `FindController` 对应方法；快捷键与 §5 表一致 |

## 10. 与上游/存储的一致性

- 匹配集合、字段归属、offset、样式、只读/共享节点口径全部委托 `ct-search`；编辑器层不做第二次匹配判定。
- 替换经桥层落 core 内容快照；锚定对象 offset 簿记由引擎 `search.md` §4.3 规则维护。
- 不修改存储层；不产生落盘行为；匹配计数/定位不写节点属性。

## 11. 对 T5.1 / T5.2 / T5.3 / T4.4 的假设

1. **假设 A1**：T5.1 桥层提供当前文档 `&Document/&mut Document` 访问、匹配坐标到选区/滚动的落位入口；跨节点定位经节点选中接口。`[T5.1-ALIGN]`
2. **假设 A2**：替换事务包裹、`break_coalescing`、脏标记由 T5.2 执行；「替换当前/全部」各一步，空变更不入栈。
3. **假设 A3**：选区/滚动/焦点复用 T5.3；本任务不实现光标/选区模型。
4. **假设 A4**：`ShellApp` 持有全局 `FindSession`，命令注册表（T4.1）与 `UiMessage` 通道（T4.4）复用；对话框状态在 `ct-ui` 薄视图层。`[T4.4-ALIGN]`
5. **B 对齐项**：桥层合入后核对跨节点定位顺序；核对只读/选中态命令灵敏度；核对匹配计数展示出口（状态栏 vs 对话框）。

## 12. 验收命令（B 阶段，预期 exit 0）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
cargo test -p ct-editor find --offline --locked
cargo test -p ct-ui find --offline --locked
cargo test -p ct-editor --offline --locked
cargo test -p ct-ui --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# Xvfb 冒烟：打开对话框、迭代定位、替换当前/全部、只读跳过、快捷键
```

- 判据：FR-01..FR-22 通过；引擎错误全分支有 UI 出口；无 unsafe、无 panic/unwrap/expect（单测除外）；gpui 类型未回渗 core；未越写域；未新增依赖。

## 13. OBS / 待 A0 决策项

| 编号 | 事项 | 现状 |
| --- | --- | --- |
| OBS-01 | 全量匹配高亮装饰（非仅当前匹配）是否随 T5.11 落地；依赖 gpui-rich 渲染层装饰能力 | B 阶段核实；不可用则仅当前匹配高亮，登记 KD |
| OBS-02 | 从光标处起迭代、方向游标记忆（上游 `first_fromsel/from_find_iterated`）v1 不做；待引擎/KD-S1 放宽后补 | 后续波次 |
| OBS-03 | 匹配计数展示位置（状态栏段 vs 对话框内）与 T4.4 状态栏口径对齐 | B 阶段按 ShellApp 定稿回填 |
| OBS-04 | 多词 AND/OR、忽略变音符、正则、时间过滤的 UI 占位（禁用提示文案）是否本期落地 | 待 A0 排期；v1 控件隐藏/禁用 |
| OBS-05 | 替换对话框与查找对话框是否共用同一面板（上游为同一对话框两种模式） | v1 按上游共用面板设计；视 T4.4 组件能力调整 |

## 14. B 阶段实现回填（2026-12-27，基线 `f6cc3e02` 含 T5.1/T5.2/T5.6/T5.7/T5.8）

> 本节为 B 实现落地后的落点与对齐记录；A 阶段冻结口径（§2–§11、FR-01..FR-22）未改。

### 14.1 模块落点

| 层 | 文件 | 职责 |
| --- | --- | --- |
| 会话/编排 | `crates/ct-editor/src/find.rs` | `FindSession` 快照/当前索引/方向/范围/替换态；`FindService` 实现 `FindController`；打开/迭代回绕/替换当前/全部替换/失效重算；引擎调用全部委托 `ct-search` |
| 导出 | `crates/ct-editor/src/lib.rs` | 追加 `pub mod find`；重导出 `ct-search` 引擎类型（`SearchOptions/SearchMatch/SearchError/MatchField/MatchLocation/ReplaceReport`），编辑器层不复刻匹配语义 |
| 测试 | `crates/ct-editor/tests/find.rs` | FR-01..FR-21 + 引擎错误透传 + 匹配描述符归属，纯内存合成文档 |
| 薄视图层 | `crates/ct-ui/src/find_dialog.rs` | `FindDialogState` 会话投影、命令 id → `FindAction` 映射、`FindError`/`SearchError` 全分支 → `UiMessage` 出口；不构造 GPUI 组件 |
| 视图测试 | `crates/ct-ui/tests/find_dialog.rs` | FR-22 命令映射与注册表一致性、对话框投影标签/空查询门禁、错误出口与严重级、保留面板动作 |

### 14.2 引擎委托边界（§2 对齐）

- 匹配集合、字段归属、offset、跨 span 样式、只读跳过、共享节点解析、不可替换字段计数全部由 `ct-search` 引擎函数（`find_matches/replace_one/replace_all`）产出；编辑器层不二次过滤、不改判字段、不自行统计命中。
- `SearchError` 八个变体原样包入 `FindError::Engine` 透传；`ct-ui` `find_error_message` 对每个分支给出非空 `UiMessage`（Warning/Error 分级见视图测试）。
- 正则/变音符/AND-OR/时间过滤在 v1 无选项字段可设（KD-S1）；会话不构造 deferred 路径调用，控件禁用/隐藏由视图层后续波次落地（OBS-04）。

### 14.3 T5.1 / T5.2 / T4.4 对齐

- **[T5.1-ALIGN]**：控制器方法以 `&ct_core::Document` / `&mut Document` 为入参，文档访问由桥层/外壳边界提供；跨节点定位、元数据/锚点匹配落位待 T5.3 选区接口与 T4.4 节点选中接线（OBS-01）。
- **[T5.2-ALIGN]**：会话不存 undo 历史；一次「替换当前」/「全部替换」各为一个动作边界，由 T5.2 事务层包为单个 `Atomic` 合并组并在动作前 `break_coalescing()`；空替换（`replaced=0`）不入栈。查找/迭代/定位不产生文档变更，不入历史。
- **[T4.4-ALIGN]**：命令 id 复用 T4.1 注册表既有桩（§5 表），不新增快捷键；`ShellApp` 持有全局会话的实体接线随 T4.4 文档桥落地，本 B 只交付纯逻辑/状态 API 与薄视图投影（§14.5）。

### 14.4 与 A 阶段 API 草案的命名/签名偏差

- `FindController` 方法携带文档入参（`&Document` / `&mut Document`）：草案 trait 未显式带文档，因 T5.1 桥尚未持有全局可变文档；文档边界由调用方注入，避免控制器持有文档或历史。
- `open` 补充 `direction: Direction` 入参（§3.2-1：Forward 定位首条 / Backward 定位末条）；草案 `open(scope, query, options)` 未带方向。
- `FindError` 手写 `Display + std::error::Error`（ct-editor 未声明 `thiserror`，且本任务不改三方依赖清单）；`From<SearchError>` 透传，满足 `Send + Sync + 'static'`。
- `FindService` 在 `FindController` 之外提供 `invalidate/note_document_changed/note_node_switched/set_replacement/update_options/current_match/match_count` 辅助访问器；快照失效清空 `matches/current`，保留 `query/replacement/options`（FR-20）。
- 替换当前成功后：先失效快照，再按旧索引在新快照上定位（`old.min(last)`）；`MatchNotFound` 失效重算；`NodeReadOnly/ReplaceUnsupported` 计入报告并在快照内前进，不中断流程。

### 14.5 未随 B 落地的接线项（OBS 回填）

- **OBS-01** 全量匹配高亮装饰：依赖 gpui-rich 渲染层装饰能力，v1 仅当前匹配选区高亮；全量高亮待渲染层能力确认后补。
- **OBS-02** 从光标处起迭代、方向游标记忆：v1 不做（KD-S1），会话在整份快照上做前后索引移动。
- **OBS-03** 匹配计数展示位置（状态栏段 vs 对话框内）：本 B 在 `FindDialogState.current_label` 内提供 `current / total` 投影；状态栏出口待 T4.4 状态栏口径定稿。`toggle_show_allmatches_dlg`（Ctrl+Shift+A）注册表桩尚缺，动作映射保留但不绑定快捷键。
- **OBS-04** 禁用选项（正则/变音符/AND-OR/时间过滤）的禁用提示文案占位：待 A0 排期；v1 不调引擎 deferred 路径。
- **OBS-05** 查找/替换共用面板：v1 状态模型按共用面板设计；GPUI 面板装配随 T4.4 组件能力落地。
- **ShellApp 实体接线**：`doc: Arc<Document>` 只读快照与可变替换适配器尚未落地；会话挂载、命令分派到控制器、跨节点选中/滚动定位在后续视图波次完成，不在本 B 伪造 GUI 验收。
