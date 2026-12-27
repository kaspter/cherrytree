# T5.6 验证记录 — `ct-editor` 代码框编辑服务（B 实现）

- 结论：**B 实现完成，离线门禁全绿**（35 lib 单测 + 5 bridge 集成 + 4 codebox 集成 + 5 T4.3
  fixtures 冒烟；fmt/clippy 干净）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T5.6-impl`（基线 `reimpl @ 674b0367`）；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27。
- 复核范围：`crates/ct-editor/src/codebox_edit.rs`、`src/lib.rs`、`tests/codebox_edit.rs`、
  本批 spec/任务卡/handoff/报告；未改 ct-core/ct-format/ct-storage/ct-testkit/ct-ui、
  bridge/**、render/**、fixtures、scripts、status.json、known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M src/lib.rs`；`?? src/codebox_edit.rs`、`tests/codebox_edit.rs`、
  本批文档。
- `Cargo.toml`/`Cargo.lock` 未改；无新三方 crate；未引入 syntect/tree-sitter 类高亮依赖。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新模块扫描无 `unsafe`/`no_mangle`/
  `std::process`/`std::net`/`std::fs`。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`panic!` 仅出现在
  `#[cfg(test)]` 断言匹配分支。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --offline --locked` | 0 | **35 lib + 5 bridge + 4 codebox + 5 fixtures, 0 failed** |
| 2 | `cargo fmt --check -p ct-editor` | 0 | clean |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前
> 统一执行；本任务仅跑目标 crate ct-editor；ct-ui 未改动，未跑 `-p ct-ui`。

## 3. 规格覆盖核对（spec §11 矩阵）

| # | 场景 | 核对 |
| --- | --- | --- |
| T5.6-1 | 空框插入 + 默认值 | ✅ `insert_empty_and_with_selection` |
| T5.6-2 | 选区文本入框 | ✅ 同上 |
| T5.6-3 | 打字/换行合并 | ➖ 归 T5.2 事务层；服务文本原样存储 |
| T5.6-4 | 属性一次原子写回 | ✅ `edit_properties_roundtrip_fields` |
| T5.6-5 | 像素/百分比宽步进与边界 | ✅ `pixel_width_step_clamps_to_minimum` / `percent_width_step_bounds` |
| T5.6-6 | 高步进下限 30 | ✅ `height_step_clamps_to_minimum` |
| T5.6-7 | 百分比宽渲染换算 | ➖ 渲染层；服务存百分比值（OBS-03） |
| T5.6-8 | 删框不留文本 | ✅ `delete_without_kept_text_removes_object` |
| T5.6-9 | 保留文本删除 | ✅ `delete_keeping_text_returns_text_to_stream` |
| T5.6-10 | 只读拒绝写、复制可用 | ✅ `read_only_refuses_write_actions` |
| T5.6-11 | 空框往返 | ✅ `insert_empty_and_with_selection` |
| T5.6-12 | 非高亮 id 原样存储 | ✅ `non_highlight_language_id_preserved` |
| T5.6-13 | 桥往返可逆子集 | ✅ `bridge_roundtrip_keeps_reversible_subset` / `fixture_codeboxes_are_readable` |
| T5.6-14 | 行号/括号字段保留、UI 关闭 | ✅ 属性断言落在 core 状态；无渲染扫描器 |

## 4. 步进常量与边界核对

- 像素宽步 15、下限 40；百分比宽步 9、区间 [9,100]；高步 15、下限 30；对话框上限 10000。
- 低于下限的步进返回 `InvalidSize`，不下沉到下限；越界上限裁剪到 10000。
- 非高亮标识 id（`plain-text` / `custom-colors`）不触发配色分支。

## 5. 不可逆项 / 残留 KD

- **KD-BR-04（open）**：gpui-rich 代码块仅承载 `language`；宽高/单位/括号/行号字段
  无可逆载体，桥往返后取反向默认值；本服务在 core 层保留这些字段，未改 bridge 迁就。
- 百分比宽父宽换算、自动 resize/折行、行号槽/括号高亮、Ctrl+Space/缩放、属性对话框、
  代码执行/文件 IO 均为 OBS-01..06，未在本任务夹带。

## 6. 待 C / A0 复核要点

- 服务不持有 History/缓冲/GPUI 类型；变更直接作用于 `NodeContent`，与 T5.2/T5.1 的
  接入点（变更请求 → 事务 → 桥回写）在后续波次接线时核对。
- `delete(keep_text=true)` 文本回插位置（块覆盖 offset；换行分段为桥/布局职责）。
- 桥往返断言只包含可逆子集；extras 字段不得被伪造为相等。
- 并行 worker 共享 target；本任务未与其他 worktree 同时编译冲突。
