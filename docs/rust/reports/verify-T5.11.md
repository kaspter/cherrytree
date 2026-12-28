# T5.11 验证记录 — 查找替换接入编辑区（B 实现）

- 结论：**B 实现完成，离线门禁全绿**（结果见 §2）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T5.11-impl`（基线 `reimpl @ f6cc3e02`）；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；共享 target
  `spikes/gpui_linux/target`，`CARGO_BUILD_JOBS=1`，`RUSTFLAGS=-L /tmp/ct-ui-lib`；复核日期 2026-12-27。
- 复核范围：`crates/ct-editor/src/find.rs`、`src/lib.rs`、`tests/find.rs`；`crates/ct-ui/src/find_dialog.rs`、
  `src/lib.rs`、`tests/find_dialog.rs`；本批 spec/handoff/报告；未改 ct-core/ct-format/ct-storage/ct-search/
  ct-testkit、fixtures、scripts、status.json、known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M` ct-editor/ct-ui `lib.rs`、spec、`Cargo.toml`/`Cargo.lock`；`??` 两个源文件、
  两个测试、handoff、两份报告（见 §4）。
- 未改 bridge/render/object/codebox/table 既有签名与语义；未改 T4.1 命令注册表 id/快捷键。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新增源文件扫描无 `unsafe`/`no_mangle`/
  `std::process`/`std::net`/`std::fs`。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`expect` 仅出现在集成测试断言辅助。
- **依赖偏差（待 C/A0 复核，manifest 不入本批提交）**：ct-editor 需引用本仓首方成员 `ct-search`
  path 依赖；`crates/ct-editor/Cargo.toml` +1 行、`Cargo.lock` +1 行仅保留在工作树，按写域约束不随
  feat/docs 提交，由 A0 收口落盘；无 registry 版本变更、无新第三方 crate（详见报告 §7）。

## 2. 必跑验收（offline + locked，共享 target）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --offline --locked` | 0 | 既有套件全绿；`find.rs` **24 passed, 0 failed** |
| 2 | `cargo fmt --check -p ct-editor` | 0 | clean |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error |
| 4 | `cargo test -p ct-ui --offline --locked` | 0 | 既有套件全绿；`find_dialog.rs` **6 passed, 0 failed**（lib 71 + find_dialog 6 + shell 5 + shell_wiring 5 + statusbar 11 + tree_model 8 + tree_perf 1） |
| 5 | `cargo fmt --check -p ct-ui` | 0 | clean |
| 6 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-editor / ct-ui。

## 3. 规格矩阵核对（spec §9 FR-01..FR-22）

| # | 场景 | 测试 | 结果 |
| --- | --- | --- | --- |
| FR-01 | 打开定位首条匹配 | `fr01_open_locates_first_match` | ✅ |
| FR-02 | 前向迭代尾部回绕 | `fr02_forward_iteration_wraps_at_tail` | ✅ |
| FR-03 | 后向迭代头部回绕 | `fr03_backward_iteration_wraps_at_head` | ✅ |
| FR-04 | 无命中空快照，不报错 | `fr04_no_match_keeps_empty_snapshot` | ✅ |
| FR-05 | 空查询门禁 | `fr05_empty_query_is_rejected` | ✅ |
| FR-06 | 区分大小写选项透传 | `fr06_match_case_option_delegated` | ✅ |
| FR-07 | 全词匹配选项透传 | `fr07_whole_word_option_delegated` | ✅ |
| FR-08 | 子树范围限制 | `fr08_subtree_scope_restricts_matches` | ✅ |
| FR-09 | 跨节点整份文档收集 | `fr09_whole_document_collects_cross_node` | ✅ |
| FR-10 | 替换当前 + 失效快照 | `fr10_replace_current_replaces_and_invalidates` | ✅ |
| FR-11 | 只读匹配跳过并前进 | `fr11_readonly_match_is_skipped_and_advanced` | ✅ |
| FR-12 | 全部替换只读计数 | `fr12_replace_all_counts_readonly_skips` | ✅ |
| FR-13 | 不可替换字段跳过 | `fr13_unsupported_field_is_skipped` | ✅ |
| FR-14 | 失效快照重算 | `fr14_stale_snapshot_is_recomputed` | ✅ |
| FR-15 | 跨 span 样式委托引擎 | `fr15_cross_span_replacement_delegated_to_engine` | ✅ |
| FR-16 | 链接目标替换开关 | `fr16_link_target_switch_delegated` | ✅ |
| FR-17 | 排除位字段 + 覆盖开关 | `fr17_exclusion_bits_delegated` | ✅ |
| FR-18 | 只读节点匹配可见 | `fr18_readonly_match_visible` | ✅ |
| FR-19 | 禁用 deferred 选项不调引擎 | `fr19_deferred_options_not_exposed` | ✅ |
| FR-20 | 切换节点后状态保留 | `fr20_session_state_retained_after_switch` | ✅ |
| FR-21 | 替换为单动作边界，不入历史 | `fr21_replace_pass_is_single_action_boundary` | ✅ |
| FR-22 | 命令映射/注册表一致性（视图层） | `fr22_command_ids_map_to_actions_and_exist_in_registry` 等 6 例 | ✅ |

附加：`engine_errors_propagate_without_rejudging`（错误透传）、`match_descriptors_come_from_engine`
（描述符归属）；视图侧 `dialog_state_projects_session_label`、`dialog_state_empty_snapshot_label_and_guard`、
`every_engine_error_branch_has_message`、`error_severity_matches_engine_branch`、
`all_matches_dialog_reserved_without_registry_binding`。

## 4. 交付文件清单

```
crates/ct-editor/src/find.rs
crates/ct-editor/src/lib.rs
crates/ct-editor/tests/find.rs
crates/ct-ui/src/find_dialog.rs
crates/ct-ui/src/lib.rs
crates/ct-ui/tests/find_dialog.rs
docs/rust/spec/find-replace-edit.md（§14 回填）
docs/rust/plan/handoff/T5.11.md
docs/rust/reports/T5.11.md
docs/rust/reports/verify-T5.11.md
```

## 5. 容错核对

- 空查询在任何引擎调用前被门禁拦截；无活动文档/快照过期由 `FindError` 显式出口。
- `MatchNotFound`：失效快照并重算；只读/不可替换字段计入报告并前进，不中断流程。
- 迭代在空快照上返回 `None`，不取模除零；替换当前在无当前匹配时返回 `SessionExpired`。
- 引擎错误八变体全分支映射到非空 `UiMessage`；未在编辑器层复刻匹配/统计语义。

## 6. 对齐项核对

- **T5.1**：文档由调用方注入；跨节点定位/锚点落位待 T5.3/T4.4（spec §14.3）。
- **T5.2**：会话无 undo 历史；替换边界交事务层包 `Atomic`；查找/迭代不入历史。
- **T4.4**：命令 id 复用既有桩；全局会话挂载与面板装配留后续视图波次。
- 命名/签名偏差见 spec §14.4；依赖偏差见 §1 与报告 §7。

## 7. 待 C / A0 复核要点

- 引擎委托边界：无二次过滤/改判；错误全分支有 UI 出口；选项映射与 `search.md` §5 一致。
- 快照失效条件、回绕口径、替换前进、只读/不可替换计数、跨失效保留。
- 命令 id/上下文与 §5 表、`commands.rs` 桩一致；未新增绑定。
- 写域外文件零改动；无新三方依赖；`unsafe`/`no_mangle`/进程/网络/FS 扫描干净；commit 信息全英文。
- 依赖偏差（ct-editor → ct-search path 边）请 C/A0 确认是否接受；不接受则回退为 trait 边界 +
  适配器后续接线方案。
- OBS-01..05 维持 A 阶段登记；并行 worker 共享 target，本次门禁在锁等待后完成，未杀他人 cargo/rustc 进程。
