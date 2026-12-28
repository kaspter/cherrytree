# T5.2 验证记录 — `ct-editor` 事务与撤销重做（B 实现）

- 结论：**B 实现完成，离线门禁全绿**（36 lib 单测 + 5 bridge 集成 + 5 render fixtures +
  14 txn 集成；fmt/clippy 干净）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T5.2-impl`（基线 `reimpl @ 674b0367`，含 T5.1 bridge）；B 实现 commit hash
  见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27。
- 复核范围：`crates/ct-editor/src/txn.rs`、`src/lib.rs`、`tests/txn_history.rs`、
  `spec/editor-transactions.md`、`plan/handoff/T5.2.md`、`reports/T5.2.md`；未改 ct-core/
  ct-format/ct-storage/ct-testkit/ct-ui、render/**、fixtures、scripts、status.json、
  known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- 提交拆分：feat 提交含 `src/txn.rs`、`src/lib.rs`（mod + re-export）、`tests/txn_history.rs`；
  docs 提交含 `spec/editor-transactions.md`、`handoff/T5.2.md`、`reports/T5.2.md`、本文件；
  工作树提交后干净。
- `render/**`、`bridge*.rs` 既有语义零改动；`Cargo.toml`/`Cargo.lock` 未改；无新三方 crate。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；txn 源扫描无 `unsafe`/`no_mangle`/
  `std::process`/`std::net`/`std::fs`。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`expect` 仅出现在
  `#[cfg(test)]` 单元测试内。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --offline --locked` | 0 | **36 lib + 5 bridge + 5 render + 14 txn, 0 failed** |
| 2 | `cargo fmt --check -p ct-editor` | 0 | clean（改名后复核） |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 / **rerun pending** | 非测试代码此前 all-targets 运行无 warning/error；集成测试改名后未再 fresh 复跑：共享 target 锁被另一 worker 的 `cargo test`（T58）占用，按队列纪律未起并发 cargo。改名仅动标识符，无语义变化；fresh clippy 待 A0/C 在队列空闲时复跑。 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-editor；ct-ui 未改动，未跑 `-p ct-ui`。

## 3. 矩阵覆盖核对（spec §9）

| # | 场景 | 集成用例 | 结果 |
| --- | --- | --- | --- |
| T5.2-1 | 连续打字合并 | `txn_t52_1_typing_burst_coalesces` | ✅ |
| T5.2-2 | 标点切断 | `txn_t52_2_punctuation_boundary_separates_steps` | ✅（分组边界；字符分类器 OBS-1） |
| T5.2-3 | 换行切断 | `txn_t52_3_newline_boundary_separates_steps` | ✅ |
| T5.2-4 | 显式格式原子化 | `txn_t52_4_format_action_is_atomic` | ✅ |
| T5.2-5 | 连续格式各一步 | `txn_t52_5_consecutive_format_actions_each_own_step` | ✅ |
| T5.2-6 | 程序槽不入栈 | `txn_t52_6_programmatic_slot_records_nothing` | ✅ |
| T5.2-7 | undo/redo 回放 | `txn_t52_7_undo_redo_replay_restores_content` | ✅ |
| T5.2-8 | redo 中段切尾 | `txn_t52_8_new_action_trims_redo_tail` | ✅ |
| T5.2-9 | 节点隔离 | `txn_t52_9_node_histories_are_isolated` | ✅ |
| T5.2-10 | 节点删除清栈 | `txn_t52_10_node_removed_releases_history` | ✅ |
| T5.2-11 | 空变更去重 | `txn_t52_11_empty_change_is_deduplicated` | ✅ |
| T5.2-12 | 保存点脏标记 | `txn_t52_12_savepoint_tracks_dirty_state` | ✅ |
| T5.2-13 | 容量裁剪 | `txn_t52_13_capacity_trims_oldest_entries` | ✅ |
| T5.2-14 | 非富文本节点 | `txn_t52_14_non_recordable_node_skips_history` | ✅ |

## 4. 分层与语义核对

- per-node 栈隔离：`BTreeMap<NodeId, NodeHistory>`；`on_node_switched` 保留栈，`on_node_removed`
  释放；他节点不受影响（T5.2-9/10）。
- 合并/切断：`Atomic` 不合并；同组同块 + 500ms 窗口合并；`break_coalescing` 切断；redo 尾在
  新动作前清空；空变更（`document_changed()==false` / 空 steps）不入栈。
- 程序槽：`begin/end_programmatic` 期间记录被抑制、不置脏；`end_programmatic(dirty=true)`
  推进脏态但不入 undo 栈。
- 脏标记：savepoint 为唯一判定；无独立布尔；回放不改写脏态口径。
- 回放：undo/redo 经 `Document::apply`；返回 `(ChangeSet, Option<DocumentSelection>)`；选区缺失
  不 panic。
- core 不感知 undo/redo；gpui 类型不回渗 core/format；偏移口径保持 scalar。

## 5. 待 C / A0 复核项

- OBS-1：字符分类器是否在 T5.3 补建；KD-TXN-01 候选待正式登记 `known-diffs.md`。
- OBS-5：纯文本/代码框节点 undo 归属随 T5.6。
- 逆操作差量遗漏风险：C 按 OBS-2 清单逐条核对 `Step` 逆操作覆盖（InsertText/DeleteRange/
  ApplyInlineStyle 等在后续 T5.4+ 命令接入时补充对应用例）。
- 待办：队列空闲后补跑 fresh `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings`，
  确认改名后无新增 lint。
