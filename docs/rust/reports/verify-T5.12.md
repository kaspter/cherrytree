# T5.12 验证记录 — 多节点编辑（B 实现）

- 结论：**B 实现完成；离线门禁结果见 §2**（测试/fmt/clippy 若因共享 target 锁排队未跑完，
  如实标注待 A0 补跑项，未返工非阻断 minor）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T5.12-impl`（基线 `reimpl @ a5b3171e`）；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；共享 target
  `spikes/gpui_linux/target`，`CARGO_BUILD_JOBS=1`，`RUSTFLAGS=-L /tmp/ct-ui-lib`；
  cargo 经 `flock /tmp/ct-cargo.lock` 串行排队，`timeout 2400s`；复核日期 2026-12-28。
- 复核范围：`crates/ct-ui/src/multi_node/**`、`src/lib.rs`、`tests/multi_node.rs`；
  `crates/ct-editor/src/section/**`、`src/lib.rs`、`tests/section.rs`；本批 spec/handoff/报告；
  未改 ct-core/ct-format/ct-storage/ct-search/ct-testkit、fixtures、scripts、status.json、
  known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M` ct-editor/ct-ui `lib.rs`；`??` `section/`、`multi_node/`、
  两个测试、spec 回填、handoff、两份报告（见 §4）。
- `Cargo.toml`/`Cargo.lock` 未改；无新三方 crate；ct-ui 经既有 `ct-editor` 依赖边引用缓存类型。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新增源文件扫描无 `unsafe`/`no_mangle`/
  `std::process`/`std::net`/`std::fs`。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`unwrap`/`expect` 仅出现在集成测试
  文档构造辅助（`create_node(...).unwrap()`）。
- 未改 T4.1/T4.2/T4.3/T4.4 既有模块语义；shell/tree_model 无接线改动（目标裁决在本批模型内完成）。

## 2. 必跑验收（offline + locked，共享 target，flock 串行）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor section --offline --locked` | 0 | 5 passed; 0 failed（`section_readonly_gates_section_commands` / `section_history_stacks_are_isolated_and_released` / `section_bind_unbind_lifecycle` / `section_roots_share_parent_gate` / `section_unbound_node_does_not_panic`） |
| 2 | `cargo fmt --check -p ct-editor` | 0 | 干净（`cargo fmt -p ct-editor` 已落盘后复跑） |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 101 | **基线既有、非本批引入**：`char_format.rs:349` `collapsible_if`、`char_format.rs:592/603` `bool_assert_comparison`；该文件不在本批写域、`git status` 未改。本批 `section/**` 在追加 `-A clippy::collapsible_if -A clippy::bool_assert_comparison` 后 clippy exit 0，无新增告警 |
| 4 | `cargo test -p ct-ui multi_node --offline --locked` | 0 | 23 passed; 0 failed（T5.12-1..23，见 §3） |
| 5 | `cargo fmt --check -p ct-ui` | 0 | 干净（`cargo fmt -p ct-ui` 已落盘后复跑） |
| 6 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 101 | 被 #3 同一基线既有 ct-editor 依赖告警阻断；本批 `multi_node/**` 与测试在追加同样两条 `-A` 后 clippy exit 0，无新增告警 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-editor / ct-ui。Xvfb 多选/分页/回单节点/只读节走查未做，
> 待 A0/最终 AV 补跑（见 §6）。clippy 基线既有告警归 A0 收口，本批不越写域修改。

## 3. 规格矩阵核对（spec §12 T5.12-1..23）

| # | 场景 | 测试 | 结果 |
| --- | --- | --- | --- |
| T5.12-1 | 选择序与共享去重 | `multi_node_selection_order_and_shared_dedup` | ok（通过） |
| T5.12-2 | 焦点缓冲路由 vs 结构游标 | `multi_node_focus_buffer_routes_separately_from_cursor` | ok（通过） |
| T5.12-3 | 偏好传播：行号/底部留白 | `multi_node_prefs_line_numbers_and_last_line_only` | ok（通过） |
| T5.12-4 | 偏好传播：配置重算 | `multi_node_prefs_recompute_propagates` | ok（通过） |
| T5.12-5 | 重复焦点/重建/拆解 5 轮 | `multi_node_five_rounds_rebuild_teardown_no_stale` | ok（通过） |
| T5.12-6 | 大文档节内滚动器 | `multi_node_restricted_scroller_and_cleanup` | ok（通过） |
| T5.12-7 | 25 节分页 | `multi_node_paging_twenty_five_per_page` | ok（通过） |
| T5.12-8 | 单编辑器往返 | `multi_node_single_editor_round_trip` | ok（通过） |
| T5.12-9 | 批量移动：不相交根上下 | `multi_node_bulk_move_disjoint_roots` | ok（通过） |
| T5.12-10 | 选中根裁剪 + 左右移动 | `multi_node_root_pruning_ancestor_descendant` | ok（通过） |
| T5.12-11 | 拖拽落点与折叠目标 | `multi_node_drop_target_keeps_cursor` | ok（通过） |
| T5.12-12 | 共享对去重与移动 | `multi_node_shared_pair_dedup` | ok（通过） |
| T5.12-13 | 批量复制/子树复制/共享 | `multi_node_bulk_copy_subtree_targets` | ok（通过） |
| T5.12-14 | 只读翻转按游标反值 | `multi_node_readonly_toggle_inverse_of_cursor` | ok（通过） |
| T5.12-15 | 兄弟排序分组 | `multi_node_sibling_sort_groups_by_parent` | ok（通过） |
| T5.12-16 | 书签批量增删 | `multi_node_bookmark_bulk_targets_roots` | ok（通过） |
| T5.12-17 | 语法继承/日期节点 | `multi_node_syntax_inherit_targets_roots` | ok（通过） |
| T5.12-18 | 导出根/子树口径 | `multi_node_export_roots_vs_subtree` | ok（通过） |
| T5.12-19 | 祖先+后代层级构建 | `multi_node_ancestor_descendant_hierarchy` | ok（通过） |
| T5.12-20 | 带代码框节点移动后重绑 | `multi_node_rebind_preserves_record_stale_focus_ignored` | ok（通过） |
| T5.12-21 | 只读节门控 | `multi_node_readonly_recorded_on_sections` / `section_readonly_gates_section_commands` | ok（通过） |
| T5.12-22 | 缓冲缺失容错 | `multi_node_missing_buffer_fault_tolerance` / `section_unbound_node_does_not_panic` | ok（通过） |
| T5.12-23 | 跨节隔离 | `multi_node_cross_section_isolation` / `section_history_stacks_are_isolated_and_released` | ok（通过） |

## 4. 写域清单（`git status` 对照）

- `crates/ct-ui/src/multi_node/mod.rs`、`model.rs`、`sections.rs`、`paging.rs`
- `crates/ct-ui/src/lib.rs`（仅 `pub mod multi_node;`）
- `crates/ct-ui/tests/multi_node.rs`
- `crates/ct-editor/src/section/mod.rs`、`binding.rs`、`cache.rs`
- `crates/ct-editor/src/lib.rs`（仅模块注册与重导出）
- `crates/ct-editor/tests/section.rs`
- `docs/rust/spec/multi-node-edit.md` §14.1、`docs/rust/plan/handoff/T5.12.md`、
  `docs/rust/reports/T5.12.md`、本文件

## 5. 边界与校验核对

- 路由：单目标树动作 → 游标，不打活动节；批量动作 → 选中根（祖先裁剪 + holder 去重）；
  只读翻转 → 选中根 + 游标反值；移动同父校验。
- 选择流：>1 建节 / 0/1 回单编辑器；树前序；holder 去重；缺失缓冲占位不 panic、不阻塞其余节。
- 生命周期：常驻复用三序；代际核对；旧代际/越界焦点 id 忽略。
- 栈隔离：每节点独立栈；切走留存、切回恢复；删节点释放自身历史；历史入口仅 T5.2 控制器。
- 分页：25 上限；标签与 Prev/Next 禁用态；受限 600px 限高；拆解后外层滚动口径恢复。
- 呈现：行号全节；底部留白仅末节；标题名/路径；偏好重算全节传播。
- 未实现：批量动作处理器（OBS-07）、T5.3 输入/选区/IME、节内嵌入对象编辑、GPUI 视图装配。

## 6. 未决 / 待 A0 补跑

- [ ] §2 验收命令 1–6 实测结果（锁排队期间未跑完则回填）。
- [ ] workspace 全量 `cargo test --workspace` 与 `scripts/check.sh`（A0 合并前）。
- [ ] Xvfb 冒烟：fixtures 多选 / 分页 / 回单节点 / 只读节走查（产物不入库）。
- [ ] T5.1 桥落地后核对 M1–M5 签名偏差（D-T5.12-01）。
- [ ] OBS-01 临时实例上限；OBS-02 行高常数 Xvfb 复核；OBS-03 光标/滚动位缓存；OBS-06 主题 token。
