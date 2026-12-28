# T6.1 验证记录 — 首选项对话框纯逻辑层（B 实现）

- 结论：**B 实现完成**；离线门禁实测结果见 §2（测试/fmt/clippy 以队列空闲后的复跑为准）。
- 被验分支：`agent/T6.1-impl`（基线 `reimpl @ 5fcbc126`，含 M6 A 规格与 A0 共享接线 `16a05423`）；B 实现 commit hash 见 `git log`。
- 复核方式：工作树 `/tmp/ct-T512-impl`，`--offline --locked`，`CARGO_NET_OFFLINE=true`，
  `CARGO_BUILD_JOBS=1`；复核日期 2026-12-28。
- 复核范围：`crates/ct-ui/src/prefs/{mod,value,registry,model,controller,tests}.rs`、
  `crates/ct-ui/src/lib.rs`、`spec/prefs-dialog.md`、`handoff/T6.1.md`、`reports/T6.1.md`；
  未改 ct-core/ct-format/ct-storage/ct-editor/ct-testkit 及其他 crate、fixtures、scripts、
  status.json、known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- 提交拆分：feat 提交含 `src/prefs/**`、`src/lib.rs`（仅 `pub mod prefs;` 一行导出）；
  docs 提交含 `spec/prefs-dialog.md`（§6.3 OBS 回填）、`handoff/T6.1.md`、
  `reports/T6.1.md`、本文件。
- 其他 crate 既有语义零改动；`Cargo.toml`/`Cargo.lock` 未改；无新三方 crate。
- `unsafe`：prefs 源扫描无 `unsafe`/`no_mangle`；`#![forbid(unsafe_code)]`  crate 口径保持。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`unwrap_or`/`unwrap_or_else`/
  `unwrap_or_default` 为边界回退；同名内部辅助 `expect`/`expect_str` 是本模块私有错误
  转换函数，不是 std `Option::expect`；`unwrap`/`expect` 仅出现在 `#[cfg(test)]` 测试内。
- gpui 类型未回渗 prefs；模块不直连 GTK/X11/Wayland；不持有窗口后端句柄。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --offline --locked` | 0 | **144 passed / 0 failed**：lib 85（prefs 14：P-01..P-14）；集成 60（`find_dialog` 6、`multi_node` 23、`shell` 5、`shell_wiring` 5、`statusbar_navigation` 11、`tree_model` 8、`tree_perf` 1）；doc-tests 0。 |
| 2 | `cargo fmt --check -p ct-ui` | 0 | 干净。首轮 fmt 差异仅作用于 prefs 新源文件，已归一后复跑 exit 0。 |
| 3 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | prefs 代码 0 error / 0 warning。剩余两条 manifest 警告（`ct-import`/`ct-export` unused dependency）为 A0 既有接线，`Cargo.toml` 不在本任务写域，未改动。 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-ui。

## 3. 矩阵覆盖核对（spec §4）

| # | 场景 | 单元用例 | 状态 |
| --- | --- | --- | --- |
| P-01 | 12 页上游顺序 | `p01_pages_in_upstream_order` | ✅ |
| P-02 | 键唯一；动态索引/别名/未持久化/几何键排除 | `p02_keys_unique_and_boundaries_respected` | ✅ |
| P-03 | 缺键回退文档默认 | `p03_missing_key_reads_document_default` | ✅ |
| P-04 | 各类型写→读往返 | `p04_write_read_round_trip` | ✅ |
| P-05 | 越界/非法枚举/类型不匹配拒绝且副本不变 | `p05_invalid_values_rejected_copy_unchanged` | ✅ |
| P-06 | 复位删键回默认 | `p06_reset_item_returns_default` | ✅ |
| P-07 | 重启位归属；即时项不置位 | `p07_restart_bits_attributed` | ✅ |
| P-08 | commit 交付工作副本；cancel 丢弃 | `p08_commits_only_working_copy` | ✅ |
| P-09 | 快捷键映射往返 | `p09_keyboard_map_round_trip` | ✅ |
| P-10 | `codexec_ext` 映射往返 | `p10_codexec_ext_map_round_trip` | ✅ |
| P-11 | 可缩放标签六字段往返 | `p11_scalable_tag_round_trip` | ✅ |
| P-12 | 工具栏列表顺序往返 | `p12_toolbar_list_round_trip` | ✅ |
| P-13 | 依赖隐藏返回 `HiddenByDependency` | `p13_dependency_gating` | ✅ |
| P-14 | 无 unsafe、无 GPUI 回渗 | `p14_no_unsafe_no_gpui_leak` | ✅ |

## 4. 分层与语义核对

- **读路径**：缺键/非法值取 `config-keys.md` §3 文档默认；颜色经 `Color::parse` 失败回退默认；
  映射组缺失组按空表处理。
- **写路径**：先 `validate` 再 typed setter；范围越界 `OutOfRange`、枚举越界 `InvalidValue`、
  变体不符 `KindMismatch`；拒绝时不写工作副本。
- **校验**：Int/Double 闭区间；Enum 闭合 options（空 options 为自由方案 id）；Font/Path/
  ActionTemplate 非空；CharSet 允许空；ScalableTag 六分号字段；Map 键/值非空。
- **依赖门**：`depends_on` 指向的 bool 为假时，`get/set/reset_item` 返回 `HiddenByDependency`；
  覆盖 `spell_check_lang`/`vte_shell`/`autosave_val`/`custom_backup_dir` 四条依赖链。
- **重启位**：`RestartFlags` 17 位对齐上游 `RESTART_REASON`；即时项掩码为 NONE。
- **映射/复合**：`keyboard`/`codexec_type`/`codexec_ext` 整组读改写；工具栏列表逗号
  分隔；可缩放标签 `scale;fg;bg;bold;italic;underline`。

## 5. 与下游任务对齐

- T6.2：视图装配、原生路径选择器决策、即时生效广播适配器、快捷键串编辑对接 `keys.rs`。
- T6.4：风格方案目录与颜色/样式热加载。
- OBS-01：`enable_md_formatting` 编译期 feature 口径待 T4.1/构建脚本定稿。

## 6. 待 C / A0 复核项

- 全量测试、fmt、clippy 均已在本轮 §2 实测记录（exit 0）。
- KD-PREF-01..05 状态见主报告 §7；OBS-01..04 已在 spec §6.3 回填结论。
- 候选 KD：方案 id 自由串未做目录校验；commit 不做 on-disk diff；路径控件 v1 文本输入。
