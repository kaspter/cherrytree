# T6.3 验证记录 — 命令面板与代码执行状态机（B 实现）

- 结论：**B 实现完成；离线门禁全部 exit 0**（测试 172 passed / 0 failed；fmt 干净；
  clippy `-D warnings` 干净）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T6.3-impl`（基线 `reimpl @ 91a27032`，含 T6.2/T6.4 合并）；
  B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；共享 target
  `spikes/gpui_linux/target`，`CARGO_BUILD_JOBS=1`，`RUSTFLAGS=-L /tmp/ct-ui-lib`；
  cargo 经 `flock /tmp/ct-cargo.lock` 串行排队，`timeout 2400s`；复核日期 2026-12-28。
- 复核范围：`crates/ct-ui/src/state_machine.rs`、`src/command_palette.rs`、
  `src/lib.rs`（两行 `pub mod` 导出）；本批报告与 handoff。未改 ct-core/ct-format/
  ct-storage/ct-editor/ct-import/ct-export/ct-testkit、fixtures、scripts、status.json、
  known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M` `src/lib.rs`、`docs/rust/spec/command-palette-state-machine.md`；
  `??` `src/state_machine.rs`、`src/command_palette.rs`、两份报告、本 handoff。
- `Cargo.toml` / `Cargo.lock` 未改；无新三方 crate；ct-ui 仅引用既有公开 API
  （`CommandRegistry`、`KeyBinding`、`NodeId`）。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；两个新源文件生产段扫描无
  `unsafe` / `no_mangle` / `std::process` / `std::net`（P-12 测试同时扫描两文件
  生产段，排除内联测试模块本身）。
- 生产路径无 `panic!` / `unwrap` / `expect` / `unreachable!`；`expect` / `unwrap`
  仅出现在内联测试辅助。
- 两个模块签名与测试中不出现 GPUI 类型；未发起进程/网络；未实现面板窗口/装配、
  命令动作分发、撤销/重做 buffer 回灌。

## 2. 必跑验收（offline + locked，共享 target，flock 串行）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --offline --locked` | 0 | 172 passed; 0 failed; 0 ignored（lib 96；集成 76：find_dialog 6、import_export 12、multi_node 23、shell 5、shell_wiring 5、statusbar_navigation 11、terminal_panel 5、tree_model 8、tree_perf 1；见 §3 矩阵） |
| 2 | `cargo fmt --check -p ct-ui` | 0 | 干净（首轮 5 处长行格式差异，`cargo fmt -p ct-ui` 落盘后复跑清零） |
| 3 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 干净；首轮 `collapsible-if` ×2、`map-entry` ×1、测试侧 `unnecessary-get-then-check` ×2 已修复后复跑清零 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前
> 统一执行；本任务仅跑目标 crate ct-ui。面板 GPUI 装配/事件订阅与真实命令分发归
> T6.4，撤销/重做 buffer 回灌归桥层适配器，本批未伪造 GUI 验收。

## 3. 规格矩阵核对（spec §4）

### 3.1 状态机 S-01..S-13（`state_machine::tests`）

| # | 场景 | 测试函数 | 结果 |
| --- | --- | --- | --- |
| S-01 | 新节点懒建首状态；`current` 返回快照；`previous`/`subsequent` None | `s01_lazy_baseline_state_current` | ok |
| S-02 | 活跃切换去重追加；重复访问不重复；导航期间不追加 | `s02_visited_dedup_and_navigation_suppressed` | ok |
| S-03 | 非末位切换节点：前进分支被截断 | `s03_forward_branch_truncated_on_selection` | ok |
| S-04 | 同快照连续两次 `update_state`：第二次去重不入库 | `s04_duplicate_state_not_stored` | ok |
| S-05 | indicator 0→1/2；连续字母数字不新增状态；indicator=2 非字母数字落状态 | `s05_indicator_merge_alphanum_and_delimiter` | ok |
| S-06 | 含换行输入直接落状态 | `s06_newline_forces_state_boundary` | ok |
| S-07 | 非末位先落当前状态；not_undoable 标志作用域恢复 | `s07_non_last_state_persists_flag_restored` | ok |
| S-08 | 撤销回退 / 重做前进；越界返回 None | `s08_undo_redo_boundaries` | ok |
| S-09 | 超 `limit_undoable` 淘汰最旧；末位保留 | `s09_eviction_over_limit` | ok |
| S-10 | not_undoable 为真：`update_state`/位置回写全部短路 | `s10_not_undoable_short_circuits_writes` | ok |
| S-11 | 位置回写仅 indicator=0 生效 | `s11_cursor_writeback_only_indicator_zero` | ok |
| S-12 | `delete_states`：状态表与访问记录同步移除，idx 重置末位 | `s12_delete_states_removes_record_and_visited` | ok |
| S-13 | 未记录节点返回 None；ROOT(0) 不入访问列表 | `s13_unrecorded_node_and_root_boundaries` | ok |

### 3.2 命令面板 P-01..P-12（`command_palette::tests`）

| # | 场景 | 测试函数 | 结果 |
| --- | --- | --- | --- |
| P-01 | 空 filter 全部可见，按 `order` 原序 | `p01_empty_filter_lists_registry_order` | ok |
| P-02 | 前缀匹配 score=0，排在最前 | `p02_prefix_match_scores_zero_first` | ok |
| P-03 | 子串 1 / label 全词 2 / label 任一词 3 / path 4/5 六级闭合 | `p03_score_levels_close` | ok |
| P-04 | 不命中 score=-1 不可见；无选中激活 None | `p04_no_match_is_hidden` | ok |
| P-05 | 同 score 按 order 平局兜底，顺序稳定 | `p05_tie_break_keeps_registry_order` | ok |
| P-06 | 归一化：多空格/首尾空格/大小写/分词 | `p06_filter_normalization` | ok |
| P-07 | 过滤后选首项；MoveUp/MoveDown 不越界 | `p07_selection_moves_without_overflow` | ok |
| P-08 | Activate 返回选中 id；无选中 NoOp；Close 不执行 | `p08_activate_returns_id_close_does_not_run` | ok |
| P-09 | Tab/Shift+Tab 无事件变体，适配器拦截 | `p09_tab_is_adapter_side_interception` | ok |
| P-10 | 注册表单源派生（OBS-02 未加隐藏标记，全量派生，KD-PAL-01） | `p10_registry_is_single_source` | ok |
| P-11 | 加速器标签来自 `KeyBinding`/`shortcut_raw`，往返不丢 | `p11_accelerator_label_round_trip` | ok |
| P-12 | 生产段无 GPUI 类型依赖、无 unsafe；生产路径无 panic/unwrap/expect | `p12_no_unsafe_or_gpui_in_module` | ok |

## 4. 边界与遗留

- **KD-SM-01**：下划线词字符口径差异（OBS-01）；待 A0 复核是否显式判定 `_`。
- **KD-PAL-01**：空类别命令未排除（OBS-02）；`CommandDef` 加标记字段须 A0 批准，
  本轮未改 `commands.rs`。
- **KD-SM-02**：撤销前隐式落状态复用适配器缓存的 `last_snapshot`；适配器须保证
  撤销前喂过最新快照，否则去重兜底不入库。
- **OBS-03**：快照 XML 序列化对齐 T5.1 bridge，由桥层适配器保证；本层不解析 XML。
- **OBS-04**：撤销步数上限经构造函数注入，模块不读配置。
- 真实命令动作分发归 T6.4 适配器；本模块 `CommandExecutor` 仅为 trait 边界。
- 建议 A0 合并时把 KD-SM-01/02、KD-PAL-01 登记进 known-diffs；本批未改
  `known-diffs.md`。
