# T6.3 命令面板与代码执行状态机（纯逻辑契约）规格 v1.0

> 阶段：M6 A 阶段规格冻结（W1）。本文件冻结两个纯逻辑模块：
> 1. `crates/ct-ui/src/state_machine.rs`：对齐上游 `CtStateMachine`（撤销/重做 + 已访问节点导航）；
> 2. `crates/ct-ui/src/command_palette.rs`：对齐上游命令面板 `ct_dialogs_cmd_palette.cc` 的过滤/分组/评分/选中/执行接口。
> 两个模块均不持有 GPUI 视图、不直接操作文档树；适配器（adapter）负责桥接。

## 1. 范围与上游证据

### 1.1 任务目标

- 状态机：按上游 `ct_state_machine.cc` 冻结每个节点的撤销/重做状态栈、输入合并 indicator、已访问节点列表导航、不可撤销槽位（not_undoable timeslot）、状态上限淘汰等纯逻辑行为。
- 命令面板：按上游 `ct_dialogs_cmd_palette.cc` 冻结命令列表来源、filter 归一化、六级评分、排序平局兜底、选中移动、激活/取消事件与命令 id 返回接口；复用现有 `CommandRegistry`，不重复定义命令表。

### 1.2 上游证据（文件 + 行号）

| 证据 | 位置 |
| --- | --- |
| `CtAnchoredWidgetState` 七种变体与 equality 口径 | `ct_state_machine.h:27-145`；`ct_state_machine.cc:27-233`（ImagePng/Anchor/Latex/EmbFile/Codebox/TableLight/Heavy） |
| `CtNodeState`（widgetStates/buffer_xml_string/cursor_pos/v_adj_val） | `ct_state_machine.h:148-155` |
| `CtNodeStates`（states/index/indicator） | `ct_state_machine.h:157-163` |
| 状态机公开方法集 | `ct_state_machine.h:166-196` |
| 构造/reset/visited 导航 | `ct_state_machine.cc:235-271` |
| `node_selected_changed`（去重追加、前进分支截断、懒建状态） | `ct_state_machine.cc:273-304` |
| `text_variation`（indicator 0/1/2 合并规则、换行短路、非末位先落状态） | `ct_state_machine.cc:306-333` |
| 撤销/重做/当前状态 | `ct_state_machine.cc:335-362` |
| `delete_states` / 末位判定 / not_undoable 槽位 | `ct_state_machine.cc:364-389` |
| `update_state`（非末位截断、重复状态去重、上限淘汰、index/indicator 复位） | `ct_state_machine.cc:392-443` |
| 光标/滚动位置回写（仅 indicator=0、user_active、非槽位） | `ct_state_machine.cc:444-466` |
| 调用点（undo/redo、查找、剪贴板、代码框等） | `ct_actions_edit.cc:55,83,699,763,893,985`；`ct_main_win_buffer.cc:502-504`；`ct_actions_find.cc:843,866,889,948`；`ct_actions_tree.cc:595-596,670-671`；`ct_app.cc:469`；`ct_clipboard.cc:602-605,1124,1545`；`ct_codebox.cc:47,54`；`ct_main_win.cc:1127,1581` |
| 命令面板命令源/列定义/过滤跳过空 category | `ct_dialogs_cmd_palette.cc:40-45,67-77` |
| 六级评分 `get_command_score` | `ct_dialogs_cmd_palette.cc:49-65` |
| filter 归一化（多空格→单空格、trim、lowercase、分词） | `ct_dialogs_cmd_palette.cc:113-119` |
| 排序：score 优先、`order` 平局兜底（TreeModelSort 不稳定） | `ct_dialogs_cmd_palette.cc:125-135` |
| 选中首项/上移/下移/滚动跟随 | `ct_dialogs_cmd_palette.cc:137-167` |
| 激活（Enter/行激活）/ Esc / Tab·Shift+Tab 拦截 / ↑↓ | `ct_dialogs_cmd_palette.cc:196-210,213-222` |
| 命令执行取 id 后 `find_action(id)->run_action()` | `ct_actions_file.cc:447-454` |
| `contains_words`（require_all=true 全部命中；false 任一命中） | `ct_misc_utils.h:442-452` |

### 1.3 现有 Rust 资产（复用）

- `crates/ct-ui/src/commands.rs`：`CommandRegistry/CommandDef/MenuCategory/ActionContext/RegistryError`（id/category/context/label/description/icon/editable/binding/shortcut_raw）；命令面板从注册表取命令，不另建表。
- `crates/ct-ui/src/keys.rs`：`KeyBinding`/`KeyParseError`，加速器标签复用。
- `crates/ct-core/src/node_id.rs`：`NodeId(i64)`（ROOT=0），状态机节点标识复用。
- `crates/ct-ui/src/lib.rs`：B 阶段仅新增 `pub mod state_machine; pub mod command_palette;`。

## 2. 状态机契约（`state_machine.rs`）

### 2.1 状态数据模型

```rust
/// 锚定对象快照（七类变体，equality 口径对齐上游 equal()）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetState {
    ImagePng { offset: i32, justification: String, link: String, blob: Vec<u8> },
    Anchor { offset: i32, justification: String, name: String, exp_coll: String },
    Latex { offset: i32, justification: String, text: String, unique_id: usize },
    EmbFile {
        offset: i32,
        justification: String,
        file_name: String,
        raw_blob: Vec<u8>,
        time_seconds: i64,
        unique_id: usize,
        path_last_multi_file: String,
    },
    Codebox {
        offset: i32,
        justification: String,
        content: String,
        syntax: String,
        width: i32,
        height: i32,
        width_in_pixels: bool,
        brackets: bool,
        show_num: bool,
    },
    TableLight(TableState),
    TableHeavy(TableState),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableState {
    pub offset: i32,
    pub justification: String,
    pub col_width_default: i32,
    pub col_widths: Vec<i32>,
    pub rows: Vec<Vec<String>>,
    pub curr_row: usize,
    pub curr_col: usize,
}

/// 一个节点的单步撤销/重做快照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeState {
    pub cursor_pos: i32,
    pub v_adj_val: i32,
    pub buffer_xml: String,
    pub widgets: Vec<WidgetState>,
}

/// 适配器在 `update_state`/`text_variation` 时提供的当前节点快照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeSnapshot {
    pub buffer_xml: String,
    pub widgets: Vec<WidgetState>,
    pub cursor_pos: i32,
    pub v_adj_val: i32,
    pub rich_text: bool,
}

struct PerNode {
    states: Vec<NodeState>,
    index: usize,
    indicator: u8, // 0 已落状态；1 非字母数字过渡；2 字母数字过渡
}
```

### 2.2 机器类型与公开方法（冻结签名）

```rust
#[derive(Debug, thiserror::Error)]
pub enum StateMachineError {
    #[error("node {0} has no state record")]
    UnknownNode(String),
}

pub struct StateMachine {
    nodes: HashMap<NodeId, PerNode>,
    visited: Vec<NodeId>,
    visited_idx: i32,
    go_bk_fw_active: bool,
    not_undoable: bool,
    limit_undoable: usize,
}

impl StateMachine {
    pub fn new(limit_undoable: usize) -> Self;

    /// 清空访问列表与全部节点状态（对齐 `reset()`）。
    pub fn reset(&mut self);

    /// 已访问节点上一/下一；到头返回 None（上游 -1）。
    pub fn requested_visited_previous(&mut self) -> Option<NodeId>;
    pub fn requested_visited_next(&mut self) -> Option<NodeId>;

    /// 节点切换：`active` 对应上游 `user_active()`；`go_bk_fw_active` 为后退/前进导航期间。
    pub fn node_selected_changed(&mut self, id: NodeId, active: bool);

    /// 文本输入/删除合并；`snapshot` 为当前节点快照。
    pub fn text_variation(&mut self, id: NodeId, varied_text: &str, snapshot: &NodeSnapshot);

    /// 撤销/重做/当前；无记录或越界返回 None。
    pub fn requested_state_previous(&mut self, id: NodeId) -> Option<&NodeState>;
    pub fn requested_state_current(&self, id: NodeId) -> Option<&NodeState>;
    pub fn requested_state_subsequent(&mut self, id: NodeId) -> Option<&NodeState>;

    /// 删除节点状态与访问记录。
    pub fn delete_states(&mut self, id: NodeId);

    pub fn curr_index_is_last_index(&self, id: NodeId) -> bool;

    pub fn set_not_undoable(&mut self, value: bool);
    pub fn not_undoable(&self) -> bool;

    /// 落一个状态；非末位先截断前进分支；重复状态去重；超上限淘汰最旧。
    pub fn update_state(&mut self, id: NodeId, snapshot: &NodeSnapshot);

    /// 光标/滚动位置回写；仅 indicator=0、非 not_undoable、节点存在时生效。
    pub fn update_curr_state_cursor_pos(&mut self, id: NodeId, cursor_pos: i32);
    pub fn update_curr_state_v_adj_val(&mut self, id: NodeId, v_adj_val: i32);

    pub fn set_go_bk_fw_active(&mut self, value: bool);

    pub fn visited_nodes(&self) -> &[NodeId];
    pub fn set_visited_nodes(&mut self, list: Vec<NodeId>);
}
```

### 2.3 行为规则（对齐上游方法体，冻结口径）

1. **访问列表追加**（`node_selected_changed`，`cc:273-304`）：
   - `id <= 0`（ROOT）忽略；
   - `active && !go_bk_fw_active` 时：若 `visited_idx` 不在末位，先截断其后的前进分支；列表中去重后追加；`visited_idx` 指向新末位；
   - 节点无状态记录时懒建首状态（states=[首快照], index=0, indicator=0）。
2. **输入合并 indicator**（`text_variation`，`cc:306-333`）：
   - 非末位状态：先保存当前 not_undoable 标志 → 置 `not_undoable=false` → `update_state` → 作用域退出恢复原标志（粘贴 HTML 等场景）；
   - `varied_text` 含换行符 → `update_state` 后返回；
   - indicator<2：含字母数字 → 2，否则 → 1；indicator=2 且本次非字母数字 → `update_state`；
   - 字母数字判定：`varied_text` 含 `\w` 等价字符（Rust 用 `char::is_alphanumeric` 任一字符命中；OBS-01 复核 `\w` 与下划线/Unicode 口径）。
3. **状态落库**（`update_state`，`cc:398-443`）：
   - `not_undoable` 为真 → 短路；`!rich_text` → 短路；
   - 非末位：先删除 `index+1` 之后的前进分支；
   - 与末位状态比较：`buffer_xml` 字符串相等且 `widgets` 逐变体 equal 相等 → 不入库；
   - 入库后 `states` 长度超过 `limit_undoable` 淘汰最旧；`index` 指向末位、`indicator=0`。
4. **撤销/重做**：
   - `previous`：若在末位先 `update_state`；`index>0` 才回退并返回当前态，否则 None；
   - `subsequent`：`index < states.len()-1` 才前进并返回，否则 None；
   - `current`：有记录返回当前态，否则 None。
5. **位置回写**（`cc:444-466`）：`not_undoable` 为真短路；节点不存在短路；仅 `indicator==0` 回写 `cursor_pos`/`v_adj_val`。
6. **删除节点**（`cc:364-372`）：状态表移除；访问列表存在则移除并把 `visited_idx` 重置为末位下标。

### 2.4 错误矩阵

| 场景 | 返回 | 行为 |
| --- | --- | --- |
| 访问未记录节点的 current/previous/subsequent | `None` | 不新建状态；适配器按无历史处理 |
| `update_state` 非富文本节点 | 短路，不入库 | 对齐上游 |
| not_undoable 槽位为真 | 全部更新短路 | 位置回写同样短路 |
| 状态表超上限 | 淘汰最旧 | 不报错 |
| 节点 id 为 ROOT(0) | 忽略访问列表追加 | 不 panic |

## 3. 命令面板契约（`command_palette.rs`）

### 3.1 模型与公开方法

```rust
/// 面板条目（从 CommandRegistry 派生；`order` 为注册表原始序号，平局兜底用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteCommand {
    pub order: usize,
    pub id: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub accelerator: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteFilter {
    pub raw: String,
    pub words: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum PaletteError {
    #[error("command id not found: {0}")]
    UnknownCommand(String),
    #[error("executor failure: {0}")]
    Execution(String),
}

pub trait CommandExecutor {
    fn run(&self, id: &str) -> Result<(), PaletteError>;
}

pub struct PaletteModel {
    commands: Vec<PaletteCommand>,
    filter: PaletteFilter,
    selected: usize,
}

impl PaletteModel {
    /// 从注册表构建；跳过上游 category 为空的命令（OBS-02）。
    pub fn from_registry(registry: &CommandRegistry) -> Result<Self, PaletteError>;

    /// 归一化 filter 并重置选中到首项。
    pub fn apply_filter(&mut self, raw: &str);

    /// 可见条目（评分升序，同分手册原始 order 升序）。
    pub fn results(&self) -> Vec<&PaletteCommand>;

    pub fn select_first(&mut self);
    pub fn select_previous(&mut self);
    pub fn select_next(&mut self);
    pub fn selected(&self) -> Option<&PaletteCommand>;

    /// 激活当前选中；返回命令 id；无选中返回 None。
    pub fn activate(&self) -> Option<&'static str>;

    /// 事件入口（适配器把按键/文本变更转为事件）。
    pub fn on_event(&mut self, event: PaletteEvent) -> PaletteOutcome;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteEvent {
    Open,
    FilterChanged,
    MoveUp,
    MoveDown,
    Activate,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteOutcome {
    Open,
    FilterUpdated,
    SelectionMoved,
    Executed(&'static str),
    Closed,
    NoOp,
}
```

### 3.2 Filter 归一化（`cc:113-119`）

1. 连续两个及以上空白 → 单个空格；
2. trim；
3. lowercase；
4. 按空格切分为 `words`（空串过滤）。

### 3.3 评分规则（`cc:49-65`，`label`/`path` 先 lowercase）

| 级别 | 条件 | score |
| --- | --- | --- |
| 0 | `label` 以 filter 前缀开头 | 0 |
| 1 | `label` 包含 filter 子串 | 1 |
| 2 | `label` 包含全部 `words`（`require_all=true`） | 2 |
| 3 | `label` 包含任一 `words`（`require_all=false`） | 3 |
| 4 | `path`（category）包含全部 `words` | 4 |
| 5 | `path` 包含任一 `words` | 5 |
| — | 均不命中 | -1（不可见） |

- 空 filter：全部可见，不评分。
- 排序：score 升序；score 相同按 `order` 升序（上游注释：TreeModelSort 不稳定，原始序号必须兜底）。
- 标签 `_` mnemonic 已在注册表层剥离；面板不再二次处理。

### 3.4 交互行为（`cc:137-222`）

| 事件 | 行为 |
| --- | --- |
| Open | 选中首项；focus 搜索框（适配器职责） |
| FilterChanged | 归一化 → 重过滤 → 选中首项 |
| MoveUp | 选中项上移；已在首项不越界 |
| MoveDown | 选中项下移；已在末项不越界 |
| Activate（Enter / 行激活） | 取选中条目 id；关闭；返回 `Executed(id)` |
| Close（Esc） | 关闭；返回 `Closed`，不执行命令 |
| Tab / Shift+Tab | 拦截，不移动焦点（适配器层不转发） |

- 面板纯逻辑不持有窗口；执行由适配器取 `activate()` 返回 id 后经 `CommandExecutor` 桥接现有命令分发（对齐 `ct_actions_file.cc:447-454`）。
- 无可见条目时 `selected()` 为 None，`activate()` 返回 None。

## 4. 行为用例表（测试矩阵）

### 4.1 状态机

| 编号 | 用例 | 判据 |
| --- | --- | --- |
| S-01 | 新节点懒建首状态；`current` 返回快照；`previous`/`subsequent` 均 None | 对齐懒建规则 |
| S-02 | `node_selected_changed` 活跃切换：去重追加；重复访问不产生重复项；导航期间（go_bk_fw）不追加 | 访问列表序列正确 |
| S-03 | 非末位时切换节点再访问：前进分支被截断 | 列表长度与 idx 正确 |
| S-04 | 同快照连续两次 `update_state`：第二次去重不入库 | states 长度不变 |
| S-05 | 输入合并：indicator 0→1/2；连续字母数字不新增状态；非字母数字在 indicator=2 时落状态 | indicator 与 states 长度符合规则 |
| S-06 | 含换行输入直接落状态 | 不等 indicator 合并 |
| S-07 | 非末位 `text_variation`：先落当前状态，not_undoable 标志按作用域恢复 | 状态栈与标志恢复 |
| S-08 | 撤销到 index>0；再重做前进；越界返回 None | previous/subsequent 边界正确 |
| S-09 | 超 `limit_undoable` 淘汰最旧；老状态不可撤销 | 长度上限与末位保留 |
| S-10 | not_undoable 为真：`update_state`/位置回写全部短路 | 状态栈不变 |
| S-11 | 位置回写仅 indicator=0 生效；indicator=1/2 不覆盖 | cursor/v_adj 符合规则 |
| S-12 | `delete_states`：状态表与访问记录同步移除，idx 重置末位 | 对齐 `cc:364-372` |
| S-13 | 未记录节点访问返回 None；ROOT(0) 不进入访问列表 | 无 panic |

### 4.2 命令面板

| 编号 | 用例 | 判据 |
| --- | --- | --- |
| P-01 | 空 filter：全部命令可见，按 `order` 原序 | 对齐上游 |
| P-02 | 前缀匹配 score=0，排在最前 | 评分等级正确 |
| P-03 | 子串包含 score=1；词全部命中 score=2；任一命中 score=3；path 命中 4/5 | 六级评分闭合 |
| P-04 | 不命中命令 score=-1 不可见 | 结果集排除 |
| P-05 | 同 score 按 order 平局兜底 | 顺序稳定 |
| P-06 | filter 归一化：多空格、首尾空格、大小写、分词 | `PaletteFilter` 字段正确 |
| P-07 | 过滤后自动选中首项；MoveUp/MoveDown 不越界 | 选中索引正确 |
| P-08 | Activate 返回选中 id；无选中返回 None；Close 不执行 | 事件 outcome 正确 |
| P-09 | Tab/Shift+Tab 不产生选择移动 | 事件被拦截 |
| P-10 | 从注册表构建：category 为空的命令被跳过（OBS-02） | 条目集正确 |
| P-11 | 加速器标签来自 `KeyBinding`/`shortcut_raw`，往返不丢 | 标签非空时与注册表一致 |
| P-12 | 无 GPUI 类型依赖；无 unsafe；生产路径无 panic/unwrap/expect | 代码审查 + clippy |

## 5. 写域、禁止项与验收命令

### 5.1 B 写域（严格隔离）

- 允许：`crates/ct-ui/src/state_machine.rs`、`crates/ct-ui/src/command_palette.rs`、`crates/ct-ui/src/lib.rs`（仅新增 `pub mod` 导出）、目标 crate 测试；本规格/任务卡/handoff/报告。
- 禁止：改 `crates/ct-core/**`、`ct-format/**`、`ct-storage/**`、`ct-editor/**`、`ct-testkit/**` 及其他 crate；改 `Cargo.toml`/`Cargo.lock`；新增三方依赖；引入 `unsafe`；直连 GPUI/GTK；把视图类型回渗纯逻辑模块；改 fixtures/`scripts/**`/`status.json`/`known-diffs.md`/`decisions.md`/`blockers.md`。

### 5.2 验收命令（B 阶段执行，A 阶段不 cargo 编译）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
flock /tmp/ct-cargo.lock timeout 2400s cargo test -p ct-ui --offline --locked
flock /tmp/ct-cargo.lock timeout 2400s cargo fmt --check -p ct-ui
flock /tmp/ct-cargo.lock timeout 2400s cargo clippy -p ct-ui --all-targets -- -D warnings
```

- 判据：S-01..S-13、P-01..P-12 通过；无 unsafe；无 panic/unwrap/expect（单测除外）；未越写域；未改 Cargo/fixtures/scripts/status/known-diffs。
- 开发期只跑 `-p ct-ui`，offline + locked；不跑全量 workspace、不跑 `scripts/check.sh`；禁止私有 `CARGO_TARGET_DIR`。

### 5.3 未决项（B 复核回填）

- OBS-01：**已收口（B 实现）**。上游 GLib `Regex \\w` 把下划线计为词字符；Rust `char::is_alphanumeric` 不匹配下划线。本模块按规格口径采用 `is_alphanumeric`（任一字符命中即字母数字过渡），下划线按非字母数字过渡处理；差异登记 KD-SM-01，待 A0 复核是否需要显式 `_` 判定。
- OBS-02：**已收口（B 实现）**。`CommandDef.category` 为 `MenuCategory` 枚举，无空类别标记字段；按写域约束未改 `commands.rs`、未新增 `category_hidden` 字段。面板从注册表全量派生条目，上游空类别命令的排除口径登记 KD-PAL-01，待 A0 批准后再在注册表加标记。
- OBS-03：**已收口（B 实现）**。状态机只持有适配器提供的 `buffer_xml` 字符串并按字符串相等做去重；序列化/反序列化口径对齐 T5.1 `render/parse_node_markup`，由桥层适配器保证，本模块不做 XML 解析。
- OBS-04：**已收口（B 实现）**。`limitUndoableSteps` 经 `StateMachine::new(limit_undoable)` 构造注入；模块内不读取配置文件。
