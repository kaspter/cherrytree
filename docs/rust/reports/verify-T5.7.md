# T5.7 验证记录 — `ct-editor` 表格编辑纯逻辑层（B 实现）

- 结论：**B 实现完成，离线门禁全绿**（25 lib + 5 bridge + 5 fixtures + 23 table_edit，0 failed；
  fmt/clippy 干净）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T5.7-impl`（基线 `reimpl @ 674b0367`）；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；共享 target
  `spikes/gpui_linux/target`，`CARGO_BUILD_JOBS=1`，`RUSTFLAGS=-L /tmp/ct-ui-lib`；复核日期 2026-12-27。
- 复核范围：`crates/ct-editor/src/table_edit.rs`、`src/table_service.rs`、`src/lib.rs`、
  `tests/table_edit.rs`、本批 spec/handoff/报告；未改 ct-core/ct-format/ct-storage/ct-testkit/
  ct-ui、render/**、bridge 既有文件、fixtures、scripts、status.json、known-diffs、decisions、
  blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M src/lib.rs`、`M docs/rust/spec/table-edit.md`；
  `??` 两个源文件 + 集成测试 + handoff + 两份报告。
- 未改动 `render/**`、bridge 既有文件任何签名/语义；`Cargo.toml`/`Cargo.lock` 未改；
  无新三方 crate。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；两源文件扫描无 `unsafe`/`no_mangle`/
  `std::process`/`std::net`/`std::fs`。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；仅 `unwrap_or`/`unwrap_or_default`
  容错兜底；`expect` 只出现在集成测试断言辅助。

## 2. 必跑验收（offline + locked，共享 target）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --offline --locked` | 0 | **25 lib + 5 bridge integration + 5 fixtures + 23 table_edit, 0 failed** |
| 2 | `cargo fmt --check -p ct-editor` | 0 | clean |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-editor；ct-ui 未改动，未跑 `-p ct-ui`。

## 3. 规格矩阵核对（spec §12 E1–E20）

| # | 场景 | 测试 | 结果 |
| --- | --- | --- | --- |
| E1 | 解析 light 片段，表头在 row 0 | `e1_parses_light_grid` | ✅ |
| E2 | 解析 heavy 片段，`is_light=false` | `e2_parses_heavy_grid` | ✅ |
| E3 | 短行/缺格补 `""`，不报错 | `e3_short_rows_padded_empty` | ✅ |
| E4 | 序列化表头在最后 `<row>` | `e4_serializes_header_last` | ✅ |
| E5 | 解析→序列化→解析往返不错位 | `e5_roundtrip_header_data_not_swapped` | ✅ |
| E6 | `Next` 行优先；末格越界 | `e6_tab_next_row_major_and_boundary` | ✅ |
| E7 | `Prev` 行优先；首格越界 | `e7_shift_tab_prev_row_major` | ✅ |
| E8 | 同列上下；边界停住 | `e8_same_column_navigation` | ✅ |
| E9 | 方向键跨格仅 heavy；light 不跨格 | `e9_arrows_cross_cell_heavy_only` | ✅ |
| E10 | 行增：插空行，列宽对齐 | `e10_row_add_empty` | ✅ |
| E11 | 仅剩 1 行拒删，网格不变 | `e11_single_row_delete_rejected` | ✅ |
| E12 | 删表头下行升表头 | `e12_header_delete_promotes_next_row` | ✅ |
| E13 | 列增/删，`col_widths` 同步伸缩 | `e13_column_add_delete_widths` | ✅ |
| E14 | 列移动单元格与列宽一起交换 | `e14_column_move_swap_cells_widths` | ✅ |
| E15 | 0 占位→默认宽；显式宽覆盖 | `e15_column_width_resolution` | ✅ |
| E16 | 旧值==新值不置脏/不上报变更 | `e16_same_cell_value_no_change` | ✅ |
| E17 | XML 实体转义往返无损 | `e17_entity_escape_roundtrip` | ✅ |
| E18 | `colspan/rowspan` 容错忽略 | `e18_span_attributes_ignored` | ✅ |
| E19 | 损坏/非表格片段返回错误态，不 panic | `e19_malformed_snippet_error_state` | ✅ |
| E20 | 只读节点变更被拒，导航可用 | `e20_readonly_rejects_mutations` | ✅ |

附加：`light_threshold_rule`（>25 → light）、`row_column_append_at_end`（尾部追加不 panic）、
`service_commit_roundtrips_snippet_via_host`（fake host 提交往返）。

## 4. 容错核对

- 无 `<table>` 开标签 / 无 `<row>` / 无 `<cell>`：返回 `InvalidGrid`，不构造空网格兜底。
- 短行补 `""`；`col_widths` 不足补 0、负值钳 0；未知布尔/整数属性按默认值解析。
- 格内标签剥离（`inner_text`）；合并格属性 `colspan/rowspan` 丢弃。
- 只读门禁先于任何变更；导航不受只读限制。

## 5. 对齐项核对

- **T5.1**：`TableHost::{current_table, commit_table_snippet}` 为边界；service 不直改 core 节点；
  `char_offset`/`justification` 占位；只读位外部传入；格内不持缓冲（spec §16.2）。
- **T5.2**：`TableChange` 逐动作上报；service 无 undo 历史；commit 交事务层包 `Atomic`
  （spec §16.3）。
- 命名偏差见 spec §16.4：`TableEditError` 合并、`NavDir` 补 `Up/Down`、`set_cell` 返回 bool。

## 6. 待 C / A0 复核要点

- 不变量：行列齐平、`col_widths` 等长、表头恒在 row 0；解析/变更路径无 panic/unwrap/expect。
- 表头倒置成对：写出末行 = 内存 row 0；读回末行插回首行；往返不错位（E4/E5）。
- 导航 row-major；light 不响应跨格方向键；边界返回 `None`。
- 写域外文件零改动；无新三方依赖；`unsafe`/`no_mangle`/进程/网络/FS 扫描干净；commit 信息全英文。
- OBS-01/02/03/04/05 维持 A 阶段登记；GPUI 视图接线与 `TableHost` 适配器对接 T5.3/T5.9 留后续波次。
- 并行 worker 共享 target；本次门禁在锁等待后完成，未杀他人 cargo/rustc 进程。
