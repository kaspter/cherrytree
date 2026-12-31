# verify-T10.2 — A0 独立复核记录（单轮聚焦 C/AV）

- 日期：2026-12-30（+08:00）；复核人：A0（独立于 W1 实现）。
- 复核对象：分支 `agent/T10.2` @ `e70999488178a407ef5ea83dc50fc98a0f653afe`（基线 `1fba7f32`，单条英文 commit `feat(ct-editor): enrich rich-content bridge round-trip fidelity for M10`）。
- 任务卡：`docs/rust/plan/tasks/T10.2.md`；报告：`docs/rust/reports/T10.2.md`；交接：`docs/rust/plan/handoff/T10.2.md`。

## 1. 结论

**PASS WITH NOTES（0 阻断）→ 允许合并 `reimpl`。** 桥接增强保持 `core_to_rich`/`rich_to_core` 签名，新增列表块映射、表格列宽/轻表回写与转义统一入口，修复嵌入文件名含 `|` 截断缺陷；`tests/bridge_rich.rs` 23 用例；写域严格、无新依赖、无 `unsafe`、无 panic（生产路径）。

## 2. 写域与规范核对

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 写域 | 通过 | `git diff --name-status reimpl...agent/T10.2`：`M bridge.rs`、`M bridge_forward.rs`、`M bridge_reverse.rs`、`M render/table_grid.rs`、`A tests/bridge_rich.rs`、`A handoff/T10.2.md`、`A reports/T10.2.md`；未改 editable/builder/model/style_map/pane/M5 引擎/ct-ui/ct-core/Cargo/lock/status/scripts/known-diffs/fixtures |
| 签名保持 | 通过 | `core_to_rich(&NodeContent) -> RichDocument`、`rich_to_core(&RichDocument) -> NodeContent` 未变 |
| 表格 | 通过 | 反向按 `ColumnSpec::FixedPt` 回写 `col_widths`、`is_light="1"`；`table_grid::serialize_table`/`escape_cell` 统一转义与列宽输出；全 Auto 省略 `col_widths` |
| 代码框 | 通过 | 抽出 `bridge::normalize_codebox_language` 唯一口径（`""`/`plain-text`/`custom-colors` → `None`）；宽高/flags 等不可逆项登记 KD-BR-04 |
| 列表/待办 | 通过（附注 1） | 正向解析前缀为 `BlockKind::list_item`（Bullet / Ordered(Decimal) / Checklist，带 layer 与 checked）；反向显式 `LIST_ITEM` 分支回落普通块保留原文前缀 |
| 图片/锚点/嵌入文件/LaTeX/链接 | 通过 | 各对象正反向往返断言；修复 `decode_emb_file` 文件名含 `|` 截断（`split_once`）；空名称/空 blob/畸形编码防御 |
| 无 unsafe/panic | 通过 | 源码 `grep` 无 `unsafe`/`unwrap(`/`expect(`/`panic!`（`panic!` 仅出现于 `tests/bridge_rich.rs` 测试断言） |
| 测试 | 通过（附注 2） | worker 记录四条验收命令 exit 0：`--test bridge_rich` 23 passed（203s）；`-p ct-editor` 全量 276 passed / 0 failed（lib 81 + 集成 195，1512s）；`fmt --check` exit 0；`clippy --all-targets -D warnings` exit 0（153s） |
| 单条英文 commit | 通过 | `e7099948`；未 push/merge/tag |

## 3. 观察项（非阻断，带入 T10.6/后续）

1. **列表双重符号风险（须 T10.6 真实窗口检查）**：正向桥生成的 `list_item` 块文本仍携带 core 原始前缀字形（如 `•`、`1.`、`☐`），gpui-rich 渲染列表块时自绘项目符号/复选框，可能在可编辑/只读视图中出现“双符号”。T10.2 选择保留前缀文本以保证 core 纯文本事实来源与往返；T10.4/T10.6 需二选一处理（剥离前缀并以元数据渲染，或在渲染/文本层避免重绘）并留下 e2e 视觉证据；若保留现状须登记 known-diffs。
2. **测试计数口径（已由 A0 实测定案）**：T10.3 报告称 `-p ct-editor` 350 passed 与 M9 基线 253 + 新增用例不自洽（共享 target 跨 worktree 串扰，KD-ENV-06）。A0 在四分支全部合并后的主仓库 clean 状态重跑 `cargo test -p ct-editor --offline --locked`：exit 0，**316 passed / 0 failed**（lib 81 + 集成 235 = 253 + T10.2 23 + T10.3 16 + T10.4 24）。T10.2 的 276 与 T10.4 的 277 均为各自分支单测口径，自洽。
3. 本轮新增不可逆候选（带入 `known-diffs.md` §4.15 汇总）：列表细粒度元信息（bullet 字形/数字分隔符/显式序号/字母罗马编号/跨非连续分组）、尾部无宿主块内联对象、单元格多段落拼接无分隔符、链接 title/瞬态 Link 对象；格内富文本/列比例宽度/PNG alt/尺寸按 KD-BR-05/06/08 沿用。
4. 代码框宽高/行号/括号高亮/逐 token 配色 KD-BR-04；Table/PNG/Anchor 对象 justification KD-BR-09；均登记不冒充。

## 4. 合并

- A0 以 `git merge --no-ff agent/T10.2` 合入 `reimpl`；与 T10.3/T10.4 写域无重叠（T10.4 未改 `table_grid.rs`）。