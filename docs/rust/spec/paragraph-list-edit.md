# T5.5 段落与列表规格（M5 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 T5.5「段落与列表」在 `crates/ct-editor` 的操作口径：无序/有序/待办三类列表、缩进层级、换行合并/拆分、列表与普通段落互转；上游场景逐条对照 `tests_lists.cpp`。上游行为以 `out/oracle-src/src/ct/` 源码为准，引用处注明文件与行号。
> 阶段边界：本文件是 **A 阶段规格**；T5.1 文档桥尚未合入，依赖桥面的签名标注 `[T5.1-ALIGN]`（§10），B 阶段落地后回填。本任务不改产品代码、不改 core/storage/format/testkit，不新增三方依赖。
> 关联规格：`core-model.md` §4（`Block`/`TextSpan`/`SpanStyle`）、`richtext-markup.md` §2.2/§5.4、`editor-transactions.md` §5.1（段落/结构动作分组）、`text-input-ime.md`（选区模型）、`char-format-edit.md`（字符格式边界）。

## 1. 范围与边界

### 1.1 本任务覆盖

| 能力 | 上游入口 | 证据 |
| --- | --- | --- |
| 无序列表（Bullet）切换/建立 | `list_bulleted_handler` → `CtList::list_handler(Bullet)` | `ct_actions_format.cc:274-280` |
| 有序列表（Number）切换/建立 | `list_numbered_handler` → `list_handler(Number)` | `:283-289` |
| 待办列表（Todo）切换/建立 | `list_todo_handler` → `list_handler(Todo)` | `:292-298` |
| 缩进 / 反缩进（列表层级） | `selection_indent(start, end, level_increase)` | `ct_list.cc:555-607` |
| 编号重排 | `renumber_following_numbered_items` | `ct_list.cc:460-477` |
| 回车续表 / 空项退出 | `ct_text_view.cc:625-689` | 见 §6 |
| 待办状态三态循环 | `todo_list_rotate_status` | `ct_list.cc:367-382` |
| 段落缩进 / 反缩进 | `apply_tag_indent`/`reduce_tag_indent` | `ct_actions_format.cc:194-220`（段落缩进，非列表层级） |

### 1.2 本任务不覆盖（归属其他任务）

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| 字符格式（粗/斜/颜色/链接等） | T5.4 | 列表操作只动前缀/层级/编号，不触碰 span 字符属性 |
| 事务/撤销粒度 | T5.2 | 段落/结构动作入 `Atomic` 组；栈与去重归 txn |
| 选区/光标/IME | T5.3 | 段落迭代、选区范围复用 T5.3 |
| 剪贴板（列表/富文本粘贴落树） | T5.9 | 粘贴后列表识别归导入/剪贴板链路 |
| 导入缩排行文件 | 导入器（T3.x） | `import_nodes_from_indented_list_file` 不在本任务 |
| 代码框/表格内列表 | T5.6 / T5.7 | 作用域为宿主正文 TextView |

### 1.3 上游取证清单

- [S] `ct_types.h:65`（`CtListType`）、`:111-127`（`CtListInfo`）；`ct_list.h:32-58`（公共接口）；`ct_list.cc`（解析/切换/缩进/重排/待办循环）。
- [S] `ct_actions_format.cc:194-220,274-298`（段落缩进、三类列表入口）；`ct_text_view.cc:604-613,625-689`（Shift+Enter、回车续表/退出）。
- [S] `ct_const.h:92,94,201`（bullet/待办/编号符号默认集）；`ct_config.h:169-171`、`ct_config.cc:352-354,689-700`（`chars_listbul`/`chars_todo` 配置与回退）。
- [T] `tests/tests_lists.cpp`（11 个场景，矩阵 §9 逐条映射）；配置键 `config-keys.md:218,224,241,240,257,259`。

## 2. 上游列表模型（关键事实）

### 2.1 列表是「纯文本前缀 + 实时解析」，不是独立块类型

- 上游 buffer 中，列表项以**行首前缀文本**存在：bullet 符号 + 空格、编号 `N.)/-/> ` 或待办 `☐/☑/☒ + 空格`；层级由行首 3 个空格/级表示。`CtList::get_paragraph_list_info` 逐行解析前缀得到 `CtListInfo`，不依赖单独的块类型标记（`ct_list.cc:158-200,232-310`）。
- `CtListType { None, Todo, Bullet, Number }`（`ct_types.h:65`）；`CtListInfo` 字段：`type`、`num_seq`（编号序号，bullet/todo 为 -1）、`level`、`aux`（符号在字符集中的下标）、`startoffs`（段落起点偏移）、`count_nl`（多行续行计数，`ct_types.h:111-127`）。
- core 模型现状：`Block { justification, spans }` 无列表类型字段；列表前缀属于 span 文本，段落缩进余量存 `SpanStyle.indent`（`core-model.md:111-112`）。**v1 沿用上游纯文本前缀模型**；在 IR 中引入显式列表块类型为 OBS-04。

### 2.2 符号与层级编码

| 项 | 取值 | 证据 |
| --- | --- | --- |
| Bullet 符号集 | `•◇▪-→⇒`（`charsListbul`）；`aux = level % 集长` | `ct_const.h:92`、`ct_list.cc:84-85,497-502` |
| 待办符号集 | `☐☑☒`（`charsTodo`），三态循环 | `ct_const.h:94`、`ct_list.cc:367-382` |
| 编号分隔符 | `. ) - >`（`CHARS_LISTNUM`）；`aux` 为其下标 | `ct_const.h:201`、`ct_list.cc:196-199` |
| 层级缩进 | 每级 3 个空格；`leading_chars_num`：Number = 位数 + 2，其余 = 2 | `ct_list.cc:151-156,525-531` |
| 编号格式 | `序号 + 分隔符 + 空格`；序号从 1 起，同级递增 | `ct_list.cc:117,471,683-685` |

### 2.3 配置项

| 键 | 默认 | 用途 |
| --- | --- | --- |
| `chars_listbul` | `•◇▪-→⇒` | bullet 符号集；长度小于默认值回退默认（`ct_config.cc:690-692`） |
| `chars_todo` | `☐☑☒` | 待办符号集；长度不等于默认值回退（`ct_config.cc:697-700`） |
| `spaces_instead_tabs` | `false` | 非列表行缩进用空格还是 Tab |
| `tabs_width` | `4` | 空格缩进宽度（`spaces_instead_tabs=true` 时） |
| `auto_indent` | `true` | 非列表行回车继承上行缩进 |

## 3. 列表建立 / 切换（`list_handler`）

### 3.1 逐段落处理

- 选区存在：选区末段为界；无选区：以光标段为界（`ct_list.cc:22-30`）。
- 逐段取 `CtListInfo`；段落无列表前缀且遇到空行 → 首项插入目标类型前缀后结束（`:36-45`）。
- 目标类型与当前段一致：移除旧前缀（`list_check_n_remove_old_list_type_leading`，`:131-149`）后段落转为普通文本（**再次触发同类型 = 退出该列表**）。
- 目标类型不同：移除旧前缀后插入新类型前缀（`:72-121`）。
- 编号项：按层级计数生成 `序号 + 分隔符 + 空格`；同级计数在 `leading_num_count` 中累积（`:87-120`）。

### 3.2 与普通段落互转

- 列表段 → 普通段落：移除行首前缀（含编号/bullet/待办符号与尾随空格），保留段内文本与字符格式。
- 普通段落 → 列表段：行首插入目标前缀；层级默认 0。
- 混合选区：逐段独立判定，非列表行不被强行加前缀（缩进另见 §4）。

## 4. 缩进 / 反缩进（`selection_indent`）

### 4.1 列表项层级调整

- 选区扫描收集：列表项（按 `startoffs` 去重）与非列表行号（`ct_list.cc:557-578`）。
- `level_increase=true`：列表项 `list_change_level` 升一级；`false`：降一级，且仅 `level > 0` 的项可降（`:569,585-586`）。
- `list_change_level`（`:479-553`）：
  - 调整行首 3 空格/级；bullet 符号按新层级在符号集中重选；编号项按上一同级项序号 +1，无上一级则从 1 起；
  - 编号项变更后，旧层级与新层级后续项分别 `renumber_following_numbered_items` 重排（`:539-551`）。
- 无任何可处理行（列表项与非列表行均空）→ 返回 `false`，文档不变（`:579-581`）。

### 4.2 非列表行缩进

- 升缩进：行首插入 `indent_str`（Tab，或 `tabs_width` 个空格）；降缩进：仅当行首恰为该 `indent_str` 时移除（`:589-605`）。
- 该行为与列表层级调整相互独立：混排选区中列表项改层级，普通行只加减缩进空白。

### 4.3 部分选区

- 选区起点位于行首前缀之后（如 offset 7）：段落仍按整段参与缩进判定（`tests_lists.cpp` `SelectionIndentPartialFirstLine`）。

## 5. 编号重排（Number）

- 触发点：列表项回车新建、缩进/反缩进变更层级、插入中间项。
- `renumber_following_numbered_items(iter_from, start_num, level)`：从起点起收集同层级后续 Number 项，按顺序从 `start_num` 递增重写前缀；跨层级项停止（`ct_list.cc:460-477`）。
- 重排只改编号前缀文本，不改段内文本与字符格式；编号分隔符沿用该项 `aux` 对应符号。
- 断开的编号段（空行分隔）各自独立计数（`tests_lists.cpp` `NumberedListNestedSeparateSections`）。

## 6. 换行：续表 / 退出 / 软换行

### 6.1 回车（Enter / KP_Enter）

- **非空列表项**：在同层级新建同类型前缀；Number 项序号 = 当前项 +1，随后重排后续同级项（`ct_text_view.cc:673-689`）。
- **空列表项**（光标位于前缀之后、行尾）：**段落保留，不删行**（上游 `ct_text_view.cc:649-661`，空项回车不 `delete` 当前段）：
  - `level > 0`：先降一级（`list_change_level` 反缩进），再移除该项前缀；
  - `level == 0`：直接移除前缀，段落转为普通文本（空 body 即留空普通段）；
  - Number 项退出后重排后续同级编号（`:648-666`）。
- 非列表行：按 `auto_indent` 继承上行缩进（`:637-643`）。
- 连续空行（前一段已是空行）不重复处理（`:634-635`）。

### 6.2 Shift+Enter（软换行 / 多行续行）

- 在列表项内插入 `3 × (level+1)` 个空格作为续行缩进，不新建列表项（`ct_text_view.cc:604-613`）。
- 多行续行的归属：续行 `count_nl` 计入上一列表项（`get_multiline_list_element_end_offset`，`ct_list.cc:203-217`）。

### 6.3 段落合并 / 拆分

- 拆分：回车按 §6.1 产生新段落/前缀；合并（退格于段首）的选区/文本删除归 T5.3，列表前缀的继承/消除口径 B 阶段对照上游 `char_iter_forward/backward_to_newline` 复核（OBS-02）。

## 7. 待办状态循环

- 点击/空格命中待办符号位 → `todo_list_rotate_status`：`charsTodo[0] → [1] → [2] → [0]` 三态循环（`ct_list.cc:367-382`）。
- 防连点：`_todoRotateTime` 时间戳守卫，避免一次触发多步（`ct_text_view.cc:399,525-528`）。
- 状态切换只替换符号字符，不改文本/层级/编号。
- 待办项与 bullet/Number 互转走 §3.1 前缀替换流程。

## 8. gpui-rich 能力边界

| 能力 | 现状 | v1 口径 |
| --- | --- | --- |
| 列表项渲染（符号/编号/层级缩进） | gpui-rich 无内置列表块；`BlockStyle` 提供 `indent_start_pt` 与命名样式 | v1 沿用上游「前缀文本 + 解析」模型：渲染层按行首前缀解析类型/层级，符号与缩进在视图层呈现；IR 不另存列表类型（OBS-04） |
| 编号自动续号 | 视图层不自动编号；编号是文本前缀 | 重排由本规格 §5 纯函数改写前缀文本 |
| 待办勾选交互 | 无内置 checkbox | 符号位点击事件经 T5.3 命中判定 → §7 循环；v1 不绘制独立勾选控件 |
| 混排文本行缩进 | `indent_start_pt` 可映射 | §4.2 非列表行缩进口径对齐 |

## 9. 测试用例矩阵（对照 `tests_lists.cpp`）

> 纯函数层解析/前缀改写可无显示环境单测；回放后 canonical dump 文本与 oracle 一致。

| # | 上游用例（tests_lists.cpp） | 场景 | 期望 |
| --- | --- | --- | --- |
| L-01 | `CtListInfo_2` | 普通文本后接 Bullet 两项；项内含粗体 span | 首行 `None`；两项 Bullet/level 0/`startoffs` 正确；HTML 导出等价 `<ul><li>…<strong>con</strong>…</li></ul>` 口径（解析信息不丢字符格式） |
| L-02 | `CtListInfo_1` | 嵌套 Bullet + Number 混合，多级续行 | 各级 `type/level/num_seq/startoffs/count_nl` 与上游断言逐条一致；续行归属正确 |
| L-03 | `RenumberFollowingNumberedItems` | 空行分隔的编号段，从第 3 号重排 | 后续项改写为 3、4；前段不变 |
| L-04 | `InsertMiddleNumberedItem` | 中间插入新编号项后重排 | 新项 `3) `，后续顺延为 4、5；续行归属不变 |
| L-05 | `SelectionIndentOnlyLists` | 全选纯列表，Tab 升、Shift+Tab 降 | 层级整体 +1/-1；符号按层级轮换；还原后文本全等 |
| L-06 | `SelectionIndentMixedListAndText` | 列表行 + 普通文本行混排 | 列表项改层级；非列表行插入/移除 Tab；往返还原初始文本 |
| L-07 | `SelectionIndentMixedSpaces` | `spaces_instead_tabs=true, tabs_width=4` | 非列表行插入 4 空格；列表项前缀 3 空格/级；往返还原 |
| L-08 | `SelectionIndentPartialFirstLine` | 选区起点在行首前缀之后 | 段落仍整段参与升缩进 |
| L-09 | `NumberedListIndentRenumber` | 单项缩进后重排 | 升层级后编号重置为 1-；反缩进还原 |
| L-10 | `NumberedListMultiIndentRenumber` | 多项连续缩进后重排 | 新层级编号 1-、2-；外层编号不变；反缩进还原 |
| L-11 | `NumberedListNestedSeparateSections` | 嵌套分段；单项升层级后分段计数 | 新层级项编号重置；相邻独立段不受影响；反缩进还原 |
| L-12 | 列表建立/退出（§3.1） | 普通段触发 Bullet → 再触发退出 | 前缀插入/移除成对；段内文本与字符格式不变 |
| L-13 | 类型互转（§3.1） | Bullet 段切 Number | 旧 bullet 前缀移除，编号前缀落值 |
| L-14 | 空项退出（§6.1） | level 0 空项回车 → 转普通段；level>0 空项回车 → 降一级 | 前缀移除/层级下降正确；Number 后续重排 |
| L-15 | 续行软换行（§6.2） | Shift+Enter 项内 | 插入 3×(level+1) 空格；不产生新列表项 |
| L-16 | 待办循环（§7） | 连续触发符号位 | `☐→☑→☒→☐`；防连点不跳态 |
| L-17 | 混排选区非列表行 | 非列表行升/降缩进 | 仅行首空白变化；列表项不受影响 |
| L-18 | 只读门禁 | 只读节点 | 列表/缩进/待办切换返回 `ReadOnly`，文档不变 |

## 10. 公开 API 草案（`crates/ct-editor/src/list_edit*.rs` / `paragraph_edit*.rs`）

> 签名为 A 阶段假设，待 T5.1 桥合入后 B 对齐（`[T5.1-ALIGN]`）。

```text
pub enum ListType { None, Bullet, Number, Todo }
pub struct ListInfo {
    pub r#type: ListType,
    pub num_seq: i32,          // bullet/todo = -1
    pub level: u32,
    pub aux: i32,
    pub startoffs: usize,
}

pub trait ListEditor {
    /// 解析光标/选区所在段落列表信息；无列表 → ListType::None。
    fn paragraph_list_info(&self, pos: DocPos) -> Option<ListInfo>;
    /// 选区逐段切换到目标类型；重复触发同类型 = 退出列表（§3.1）。
    fn toggle_list(&mut self, range: DocRange, target: ListType) -> Result<bool, ListEditError>;
    /// 选区缩进/反缩进；列表项改层级，非列表行加减缩进空白（§4）。
    fn selection_indent(&mut self, range: DocRange, increase: bool) -> Result<bool, ListEditError>;
    /// 待办符号位三态循环（§7）。
    fn todo_rotate(&mut self, todo_pos: DocPos) -> Result<bool, ListEditError>;
    /// 段落级缩进/反缩进（§1.1，归本任务边界内的段落缩进）。
    fn indent_paragraph(&mut self, range: DocRange, increase: bool) -> Result<bool, ListEditError>;
}

pub enum ListEditError { OutOfRange, ReadOnly, InvalidList, ... }
```

- 模块建议：`list_edit.rs`（解析、前缀改写、层级/编号纯函数）；`paragraph_edit.rs`（段落迭代、段落缩进、回车续表/退出接线）；GPUI 事件分派另置薄视图层。
- 约束：不 `panic!`/`unwrap`/`expect`（单测除外）；`#![forbid(unsafe_code)]`；gpui 类型不回渗 core；前缀改写不改变 `plain_text()` 中除前缀外的文本。

## 11. 事务边界与联动

- 列表切换、缩进/反缩进、编号重排、待办循环、段落缩进均为**段落/结构动作**，入 `Atomic` undo 步，动作前 `break_coalescing()`（`editor-transactions.md` §5.1「段落/结构动作」行）。
- 一次选区多段操作合并为一个事务步；编号重排作为该动作内部的纯文本改写，不单独入栈。
- 程序化批量落树（粘贴/导入）走非记录槽，归 T5.9/T5.2。
- 动作完成后置脏 `nbuf`；只读节点拒绝写入。

## 12. 对 T5.1 bridge / T5.2 / T5.3 的假设

1. **假设 A1**：bridge 提供段落迭代器（段首/段尾、行首偏移）与选区到段落集合的映射；列表解析在视图模型侧完成后回写 core 内容快照。`[T5.1-ALIGN]`
2. **假设 A2**：core 无字符级写 API；前缀文本改写先在视图模型完成，桥层回写；T5.5 不直接改 core 结构。
3. **假设 A3**：回车/退格/软换行的输入主路径归 T5.3；本规格提供「续表/退出/续行」语义回调，由 T5.3 输入层在换行时调用。
4. **假设 A4**：事务包裹、`break_coalescing`、脏标记由 T5.2 执行；本任务只提交动作意图与变更结果。
5. **B 对齐项**：bridge 合入后核对段落范围解析与上游 `get_paragraph_iters` 一致；核对混排选区中非列表行的判定；核对待办符号位命中事件与 T5.3 选区/点击的衔接。

## 13. 验收命令（B 阶段，预期 exit 0）

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
cargo test -p ct-editor list_edit --offline --locked
cargo test -p ct-editor --offline --locked
cargo test --workspace --offline --locked
bash scripts/check.sh
# 回放对照：ct-testkit replay 向量（L3）
cargo run -p ct-testkit -- replay --all
```

- 判据：L-01..L-18 通过；解析信息与 `tests_lists.cpp` 断言一致；前缀改写不丢失段内字符格式；只读拒绝路径覆盖；无 unsafe、无 panic/unwrap/expect（单测除外）；gpui 类型未回渗 core。

## 14. OBS / 待 A0 决策项

| 编号 | 事项 | 现状 |
| --- | --- | --- |
| OBS-01 | 非列表行缩进用 Tab 还是空格，跟随 `spaces_instead_tabs/tabs_width`；混排往返语义以上游 `SelectionIndentMixed*` 为准 | B 阶段 Xvfb/单测复核 |
| OBS-02 | 段首退格合并段落、跨段退格的前缀继承/消除口径 | 待 T5.3 输入层定稿后对照上游复核 |
| OBS-03 | 待办勾选控件外观（☐/☑/☒ 文本符号 vs 独立 checkbox 渲染） | v1 文本符号口径；独立控件待 gpui-rich 能力确认 |
| OBS-04 | 是否在 IR 引入显式列表块类型（替代纯文本前缀解析） | v1 沿用上游纯文本模型；显式模型属后续波次评估，需同步改 core/format/storage 与回放基准 |
| OBS-05 | 多语言 bullet/编号符号集与 `chars_listbul/chars_todo` 自定义 | 跟随配置；配置缺失/非法回退默认集（§2.3） |

## 15. B 阶段回填（2026-12-27，`agent/T5.5-impl`，基线 `c58381e8`）

> 本节为 B 实现落地后的回填记录；A 阶段冻结口径以 §2–§11 为准。

### 15.1 实现落点

| 层 | 文件 | 内容 |
| --- | --- | --- |
| 解析/前缀改写/层级/重排 | `crates/ct-editor/src/list_edit.rs` | 符号常量、`ListType/ListInfo/IndentConfig/ListEditError`、`parse_list_info`、`strip_body_runs`、`render_prefix`、`renumber`、`ListEditService` |
| 段落换行回调 | `crates/ct-editor/src/paragraph_edit.rs` | `ParagraphEditService::on_enter` / `on_soft_break`（续表/空项退出/软换行） |
| 导出 | `crates/ct-editor/src/lib.rs` | `pub mod list_edit/paragraph_edit`；类型与服务 re-export |
| 集成测试 | `tests/list_edit.rs`、`tests/paragraph_edit.rs` | L-01..L-13、L-16..L-18 与 L-14/L-15，含只读门禁、越界、桥往返 |

### 15.2 实际公开 API（替代 §10 trait 草案的 B 落地形态）

服务直接作用于 `ct_core::NodeContent`，行/段以 `usize` 索引定位；`DocPos/DocRange` 与段落迭代器由 T5.1 桥/T5.3 视图层映射后传入。

```text
ListEditService::new(readonly: bool, config: IndentConfig)
ListEditService::list_info_at(&NodeContent, index) -> Option<ListInfo>
ListEditService::toggle_list(&mut NodeContent, Range<usize>, ListType) -> Result<bool, ListEditError>
ListEditService::selection_indent(&mut NodeContent, Range<usize>, increase: bool) -> Result<bool, ListEditError>
ListEditService::todo_rotate(&mut NodeContent, index) -> Result<bool, ListEditError>
ListEditService::indent_paragraph(&mut NodeContent, Range<usize>, increase: bool) -> Result<bool, ListEditError>
ListEditService::renumber_following(&mut NodeContent, from, start: i32, level: u32) -> Result<(), ListEditError>

ParagraphEditService::new(readonly: bool)
ParagraphEditService::on_enter(&mut NodeContent, index) -> Result<Option<usize>, ListEditError>
ParagraphEditService::on_soft_break(&mut NodeContent, index) -> Result<Option<usize>, ListEditError>
```

- 类型：`ListType { None, Bullet, Number, Todo }`；`ListInfo { r#type, num_seq, level, aux, startoffs }`；
  `IndentConfig { spaces_instead_tabs, tabs_width }`；`ListEditError { ReadOnly, OutOfRange, InvalidList }`。
- 常量：`BULLET_CHARS[6]`、`TODO_CHARS[3]`、`NUM_SEPARATORS[4]`、`SPACES_PER_LEVEL=3`。

### 15.3 对齐状态

| 假设 | B 落地 | 状态 |
| --- | --- | --- |
| A1 桥提供段落迭代器/选区映射 | 服务以 `usize` 行索引接收；`startoffs` 保留在 `ListInfo` 供桥层回填 | `[T5.1-ALIGN]` 待桥视图接线核对段首/段尾偏移 |
| A2 core 无字符级写 API | 前缀改写在本层完成后整体回写 `NodeContent`；不触碰 core 结构 | `[T5.1-ALIGN]` |
| A3 回车/退格/软换行输入主路径归 T5.3 | `on_enter/on_soft_break` 为语义回调；点击命中待办符号位、IME、选区归 T5.3 | `[T5.3-ALIGN]` |
| A4 事务包裹/脏标记归 T5.2 | 列表切换、缩进、重排、待办、段落缩进各出一个变更请求；重排为内部改写不单独入栈 | `[T5.2-ALIGN]` |

### 15.4 B 阶段口径备注

- 前缀改写保留段内多 run 字符格式：`strip_body_runs` 按字符数剥离前缀，剩余 run 原样保留（§3.2，L-01）。
- 层级变更后的双重编号：旧层级存活兄弟按前序同级兄弟 +1 续号；新层级被移动项按选区顺序 1..k 编号，外部后续兄弟续 k+1（对照 `ct_list.cc:539-551`）。
- 空行分隔的编号段各自独立计数；缩排续行（`None` 但有行首空格）在重排扫描中跳过，空白行才断开分段（§5）。
- 待办防连点时间戳守卫在视图层；服务每次调用走一步（§7，OBS-03）。
- 非列表行回车的 `auto_indent` 缩进继承 v1 未实现（OBS-01）；`on_enter` 对 `None` 行返回 `Ok(None)`。
- 段首退格合并/跨段前缀继承口径未实现，待 T5.3 输入层定稿（OBS-02）。
