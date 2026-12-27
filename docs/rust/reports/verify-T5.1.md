# T5.1 验证记录 — `ct-editor` 文档桥（B 实现）

- 结论：**B 实现完成，离线门禁全绿**（25 lib 单测 + 5 bridge 集成 + 5 T4.3 fixtures
  冒烟；fmt/clippy 干净）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T5.1`（基线 `reimpl @ ec110a8d`）；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27。
- 复核范围：`crates/ct-editor/src/bridge.rs`、`bridge_forward.rs`、`bridge_reverse.rs`、
  `src/lib.rs`、`tests/bridge_roundtrip.rs`、本批 spec/任务卡/handoff/报告；未改 ct-core/
  ct-format/ct-storage/ct-testkit/ct-ui、render/**、fixtures、scripts、status.json、
  known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M src/lib.rs`；`??` 三个 bridge 源文件 + 集成测试 + 本批文档。
- 未改动 `render/**` 任何现有文件（仅复用其 pub 符号）；`Cargo.toml`/`Cargo.lock` 未改；
  无新三方 crate。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；bridge 源扫描无 `unsafe`/
  `no_mangle`/`std::process`/`std::net`/`std::fs`。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`panic!` 仅出现在
  `#[cfg(test)]` 断言匹配分支。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --offline --locked` | 0 | **25 lib + 5 bridge integration + 5 fixtures, 0 failed** |
| 2 | `cargo fmt --check -p ct-editor` | 0 | clean |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前
> 统一执行；本任务仅跑目标 crate ct-editor；ct-ui 未改动，未跑 `-p ct-ui`。

## 3. 桥接覆盖核对（spec §5.1 可逆项）

| 类别 | 前向 | 反向 | 单测 |
| --- | --- | --- | --- |
| 纯文本 / span 文本与顺序 | ✅ | ✅ | `plain_text_roundtrips_unchanged` |
| 粗/斜/下划线/删除线/等宽/前景/背景/链接 | ✅ | ✅ | `inline_style_roundtrips` |
| 标题层级 / 缩进 / 对齐 | ✅ | ✅ | `heading_indent_and_justify_roundtrip` |
| 上标 / 下标 | ✅ | ✅ | `super_sub_roundtrip` |
| CodeBox（text/syntax/对齐） | ✅ | ✅ | `codebox_roundtrips_text_syntax` |
| Table（网格 / heavy-light） | ✅ | ✅ | `table_roundtrips_cells_and_light_flag` |
| PNG（bytes/link） | ✅ | ✅ | `png_roundtrips_bytes_and_link` |
| Anchor（name/state） | ✅ | ✅ | `anchor_roundtrips_name_and_state` |
| LaTeX（全文） | ✅ | ✅ | `latex_roundtrips_full_source` |
| EmbFile（name/blob/time） | ✅ | ✅ | `embedded_file_roundtrips_name_blob_time` |
| 空块 / 空节点 | ✅ | ✅ | `empty_content_roundtrips` |

集成测试：5 个 fixtures 逐节点 `plain_text()` 一致；反向 anchor 种类为源持久化种类子集。

## 4. 容错核对

- 非法颜色串：沿用 T4.3 `parse_color` → `None`，不 panic。
- 损坏 PNG / 空 PNG：跳过该内联对象。
- 畸形 anchor chip 标签 / EmbFile 头部或 base64：跳过该对象，继续后续元素。
- 未知块 kind / 未知内联对象变体：`tracing::debug!` 后跳过。
- 空 `NodeContent` → 含一个空段落的文档；空 rich 文档 → 空 `NodeContent`。

## 5. 不可逆项（KD-BR-01..10，见 report §7）

色深/alpha、Small 字号近似、`invisible`、CodeBox 几何与开关、Table 原始 XML/列宽极值、
PNG alt/尺寸、块内中段偏移、格内富文本、部分对象对齐、非标下划线/字族——均不参与往返
相等断言，已在 report §7 登记候选编号，正式 known-diffs 登记由 A0 合并流程处理。

## 6. 待 C / A0 复核要点

- 前向/反向样式映射表逐字段无遗漏；§5.1 可逆项与 KD-BR 一一对应。
- 桥接不泄露 gpui 类型到 core/format；`render/**` 公开符号签名未变。
- 编码旁路（chip 标签 / EmbFile 文本块 / 自定义 kind 串）格式与 spec §3 一致；边界
  （name 含 `|`、blob 含换行）解码口径复核。
- OBS-01（serde 类型化旁路是否引入）需 A0 拍板；OBS-02/03/04 留给 T5.7/T5.2/后续。
- 并行 worker 共享 target；本任务未与其他 worktree 同时编译错峰冲突。
