# T5.5 验证记录 — `ct-editor` 段落与列表编辑服务（B 实现，返工轮）

- 结论：**返工轮三条离线门禁全绿**：`fmt --check` exit 0、定向集成测试 27 passed / 0 failed、
  clippy `-- -D warnings` exit 0。首轮 C/AV 标出的 MAJ-1（clippy 红灯）、MAJ-2（空项回车行为偏差）
  已修复并实跑复核。
- 被验分支：`agent/T5.5-impl`（基线 `reimpl @ c58381e8`）；返工 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-28。
  共享 target 排队期间所有 cargo 命令以 `flock /tmp/ct-cargo.lock timeout 2400s cargo ...` 包裹，
  排队发生在 timeout 之前；一次只跑一条 cargo。
- 复核范围：`crates/ct-editor/src/list_edit.rs`、`src/paragraph_edit.rs`、`src/lib.rs`、
  `tests/list_edit.rs`、`tests/paragraph_edit.rs`、本批 spec/任务卡/handoff/报告；未改
  ct-core/ct-format/ct-storage/ct-testkit/ct-ui、bridge/**、render/**、txn/**、
  codebox_edit/**、object_edit/**、fixtures、scripts、status.json、known-diffs、
  decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M src/lib.rs`、`M spec/paragraph-list-edit.md`；
  `?? src/list_edit.rs`、`src/paragraph_edit.rs`、`tests/list_edit.rs`、
  `tests/paragraph_edit.rs`、`plan/handoff/T5.5.md`、`reports/T5.5.md`、本记录。
- `Cargo.toml`/`Cargo.lock` 未改；无新三方 crate；未引入语法高亮/树-sitter/列表解析库。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新模块扫描无 `unsafe`/`no_mangle`/
  `std::process`/`std::net`/`std::fs`/墙钟读取。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`panic!`/`expect` 仅出现在集成测试断言。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo fmt --check -p ct-editor` | 0 | clean（先 `cargo fmt -p ct-editor` 后 check） |
| 2 | `cargo test -p ct-editor --test list_edit --test paragraph_edit --offline --locked` | 0 | **19 list_edit + 8 paragraph_edit = 27 passed, 0 failed** |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | clean，无 warning（`-D warnings`），无 `unsafe`/`unwrap`/`expect`/`panic!`/`unreachable!` |
| 4 | `cargo test -p ct-editor --offline --locked`（全量，含既有 bridge/render/codebox/object/txn 集成） | 待 A0 AV | 共享 target 多 worker 排队，返工轮未完成全量编译运行，留 A0 最终 AV 复跑 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前
> 统一执行；本任务仅跑目标 crate ct-editor；ct-ui 未改动，未跑 `-p ct-ui`。
> 并行 worker 共享 target（`spikes/gpui_linux/target`），单任务拿锁编译需 15–20 分钟；
> 本轮按指示一次只跑一条 cargo，未杀他人进程、未起 GUI/孤儿进程。全量 test 的
> 绿灯以 A0 AV 复跑记录为准。

### 测试结果（返工轮实测）

- 定向集成测试：`tests/list_edit.rs` 19 个（L-01..L-13、L-16..L-18 + 越界 + 桥往返），
  `tests/paragraph_edit.rs` 8 个（L-14、L-15 + 只读 + 越界 + 新增空 bullet 退出用例），
  合计 27 passed / 0 failed。
- 既有 lib 单测在改动前基线为 58 passed / 0 failed；本次未在 lib 内新增单测，
  既有集成二进制（bridge/codebox/object/txn/render fixtures）的全量复跑留待 AV。

### 返工项复核（首轮 C/AV FAIL 两项）

- **MAJ-1 clippy 红灯**：实跑 clippy 后逐条修复，最终 exit 0。修复项：
  `needless_range_loop`（`selection_indent` 前序扫描改 `iter().take(start)`）、
  两处 `collapsible_if`（`rebuild` 尾部空段用 let-chain 合并；`next_number` 嵌套 `if let`
  改 else-let 守卫）、`Range<usize>` 复用前捕获 `start`（避免 move 后使用）；
  首轮静态可疑的 `clone_on_copy` 经实跑未触发（Range 未实现 Copy，保留按值遍历）。
- **MAJ-2 空项回车行为偏差**：首轮实现对空项一律删行，与 spec §6.1 / 上游
  `ct_text_view.cc:649-661` 不符。已改为：`level == 0` 剥标记后**保留空普通段**；
  `level > 0` 先降一级（`level.saturating_sub(1)`）再去标记前缀；Number 空项退出后
  按原层级重排后续同级编号。上游取证未发现与冻结 spec 的冲突，无需提 A0 决策。
  对应断言修正：`l14_empty_level_zero_number_exits_and_renumbers` → `"\n1) second"`；
  `l14_empty_nested_number_exits` → `"\n   1- nested"`；新增
  `l14_empty_bullet_exits_to_plain_line`（level-0 bullet 退出留空普通段）。

## 3. 规格覆盖核对（spec §9 矩阵）

| # | 场景 | 核对 |
| --- | --- | --- |
| L-01 | 普通文本后两项 Bullet，格式保留 | ✅ `l01_parses_plain_then_two_bullets` |
| L-02 | 嵌套 Bullet/Number 层级与序号 | ✅ `l02_parses_nested_bullet_and_number_levels` |
| L-03 | 空行分段，重排 3、4；前段不变 | ✅ `l03_renumber_starts_after_blank_section_break` |
| L-04 | 中间插入，后续顺延 4、5 | ✅ `l04_continuation_renumbers_following_siblings` |
| L-05 | 纯列表升/降层级往返还原 | ✅ `l05_only_lists_indent_and_round_trip` |
| L-06 | 列表 + 普通行混排，Tab 往返 | ✅ `l06_mixed_list_and_text_tab_round_trip` |
| L-07 | 空格缩进 `tabs_width=4` 往返 | ✅ `l07_mixed_spaces_indent_round_trip` |
| L-08 | 前缀后起点整段参与 | ✅ `l08_partial_first_line_still_indents_whole_paragraph` |
| L-09 | 单项缩进重排，外层尾部续号 | ✅ `l09_single_number_indent_renumbers_outer_tail` |
| L-10 | 多项缩进，新旧两层重排 | ✅ `l10_multi_number_indent_renumbers_both_levels` |
| L-11 | 嵌套独立分段不受影响 | ✅ `l11_nested_separate_section_is_isolated` |
| L-12 | 普通段→Bullet→退出，文本保留 | ✅ `l12_toggle_bullet_twice_exits_list` |
| L-13 | Bullet→Number 前缀替换 | ✅ `l13_bullet_to_number_conversion` |
| L-14 | 空项退出（留段/降级）/ 非空续表 / 普通段 None | ✅ `l14_*`（5 用例） |
| L-15 | 软换行续行缩进，无新标记 | ✅ `l15_soft_break_inserts_continuation_indent` |
| L-16 | 待办三态循环；非 todo 拒绝 | ✅ `l16_todo_rotates_three_states` / `l16_todo_rejects_non_todo_line` |
| L-17 | 段落缩进仅动普通行空白 | ✅ `l17_paragraph_indent_plain_lines` |
| L-18 | 只读拒绝全部写操作 | ✅ `l18_readonly_refuses_all_writes` |

## 4. 边界与校验核对

- 符号集：bullet `•◇▪-→⇒`、todo `☐☑☒`、分隔 `. ) - >`；层级 3 空格/级；编号从 1 起。
- 解析：先消费层级空格，再识别 bullet/todo/编号；分隔符后必须跟空格；首位 `0` 不识别为编号。
- 切换：同类型再触发退出；互转先清旧前缀；段内多 run 字符格式保留。
- 缩进：列表项降层级仅 `level > 0`；普通行降缩进仅当行首恰为 `indent_str`；
  缩排续行跟随列表项增减 3 空格。
- 重排：同级递增；空行断段；缩排续行跳过；分隔符沿用该项 aux。
- 换行：非空项同级同类型续表；Number = 当前+1 后重排；空项退出；软换行 `3×(level+1)` 空格。
- 只读：所有写路径返回 `ReadOnly`，内容不变；越界 `OutOfRange`；非 todo 旋转 `InvalidList`。

## 5. 不可逆项 / 残留 KD

- **KD-BR-07（open，沿用 bridge）**：块内中段偏移 / 空文档 tail 通道；列表前缀挂段落。
- **KD-BR-09（open，沿用 bridge）**：部分 justification 桥层不可逆；服务不改既有 justification。
- OBS-01 `auto_indent` 回车继承上行缩进 deferred；OBS-02 段首退格合并/跨段前缀继承待 T5.3；
  OBS-03 独立 checkbox 控件；OBS-04 IR 显式列表块类型；OBS-05 多语言/自定义符号集。

## 6. 待 C / A0 复核要点

- 服务不持有 History/缓冲/GPUI 类型；变更直接作用于 `NodeContent`，与 T5.2/T5.1 的
  接入点（变更请求 → 事务 → 桥回写）在后续波次接线时核对。
- 行索引 → 段首/段尾偏移、选区到段落集合的映射由 T5.1 桥/T5.3 视图层提供；
  `ListInfo.startoffs` 保留供桥层回填。
- 重排为动作内部改写，不单独入事务栈；一次选区多段合并一个 `Atomic` 步（T5.2 执行）。
- 并行 worker 共享 target；本任务未与其他 worktree 同时编译冲突。
