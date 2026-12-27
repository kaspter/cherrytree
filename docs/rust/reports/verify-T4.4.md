# T4.4 验证记录 — 状态栏 / 书签 / 链接跳转 / 只读标记（B 实现）

- 结论：**B 实现完成，离线门禁全绿**（63 个 ct-ui 用例：47 lib 单测 + 5 T4.1 shell 集成 +
  11 T4.4 集成；fmt/clippy 干净）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T4.4`（基线 `reimpl @ 63fd8a4e`）；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27。
- 复核范围：`crates/ct-ui/src/{statusbar,bookmarks,navigation,readonly}.rs`、
  `crates/ct-ui/src/lib.rs`、`crates/ct-ui/tests/statusbar_navigation.rs`、本批 handoff/报告/spec
  回填；未改 ct-core/ct-format/ct-storage/其他 crate、fixtures、scripts、status.json、
  known-diffs、out/。

## 1. 写域与合规

- `git status --porcelain`：`M Cargo.lock`（未提交，留 A0）、`M crates/ct-ui/Cargo.toml`、
  `M crates/ct-ui/src/lib.rs`、`??` 四个新模块 + `tests/statusbar_navigation.rs` + 本批文档。
- 未改动 `app.rs`/`shell_state.rs`/`theme.rs`/`config.rs`/`tree/**`/`readonly_pane.rs`/
  `ct-editor/**`；`lib.rs` 仅追加 `pub mod` 导出。
- 生产依赖：新增内部 path 成员 `ct-core`、`ct-format`；无新三方 crate；`base64` 经
  `ct-format` 传递，ct-ui 不直接引用。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新文件扫描无 `unsafe`/`no_mangle`/
  `std::process`/`std::net`/`std::fs`。
- opener 经 trait 出口；单测注入 fake opener，未启真实子进程；无 shell 拼接外部路径。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --offline --locked` | 0 | **63 passed, 0 failed**（47 lib + 5 shell + 11 T4.4） |
| 2 | `cargo fmt --check -p ct-ui` | 0 | clean |
| 3 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error |

> 说明：workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前
> 统一跑；本任务仅跑目标 crate ct-ui。

## 3. T4.4 集成用例（11 个）

```
statusbar_no_selection_and_sections
statusbar_config_from_file_applies_overrides
statusbar_cursor_label_dedup
bookmark_plan_add_remove_idempotent
bookmark_menu_entries_canonical_order_and_missing_flag
bookmark_command_id_mapping
navigation_webs_dispatches_to_default_opener
navigation_node_reveals_and_missing_reports_error
navigation_unknown_link_reports_tag_error
readonly_markers_and_gate
readonly_command_classification
```

模块内联单测覆盖：Rich/Plain/代码语法标签、条件段跳过、子节点直接/子孙数、时间格式化、
书签规范序与缺失节点、五类链接解析、Base64、锚点含空格、控制字符剥离、文件/目录校验、
锚点命中/未命中截断、header 锚点正则、自定义 argv 构建、只读门控与批量翻转。

## 4. Spec 对照（§7.1 矩阵）

| 规格要求 | 落地 |
| --- | --- |
| 无选中 / Rich / Plain / 代码语法 / Tags / 拼写 / 字数 / 两个时间戳 / 直接≠子孙 | `statusbar.rs` 单测 + 集成用例 |
| 书签加入重复拒绝 / 移出不存在拒绝 / 规范序 / 菜单名解析 / 缺失跳过 | `bookmarks.rs` 单测 + 集成用例 |
| 五类解析 / Base64 / 锚点剩余串含空格 / URL 控制字符剥离 | `navigation.rs` 复用 `ct-format::LinkTarget` + 单测 |
| 分发决策表 × 命中/缺失/相对路径；fake opener 断言参数 | `resolve` + `Navigator` 用例 |
| 锚点命中 / 未命中截断 / header 正则 / blob 缺失降级 | `find_anchor`/`is_header_anchor`/`truncate_anchor_name` 用例 |
| 导航允许、编辑禁用；批量翻转取游标反值 | `readonly.rs` 用例 |

## 5. OBS / 未决项

- **OBS-1**：书签/只读写路径接线与 core 辅助方法归属待 A0 拍板；本任务未写盘。
- **OBS-3/4/6/7**：管理对话框、进度链路、最近访问按钮、滚轮父目录打开均暂缓，语义已记录。
- **OBS-5**：字数空白分词；细分规则待复测。
- **OBS-9**：UTC + 自包含 strftime；本地时区/chrono 引入留后续。
- **接线后续**：T4.2 实现 `TreeNav`，T4.3 实现 `AnchorNav` 并回调 `Navigator`；状态栏/头部
  GPUI 视图挂 `ViewSlots.statusbar`。

## 6. 边界复核

- 未实现链接/锚点编辑对话框、书签管理界面、最近访问按钮、后台进度链路。
- 未实现内容编辑、剪贴板、格式命令（M5）；未修改 `out/`、fixtures、门禁脚本、
  `status.json`、`known-diffs.md`；未 push、未 merge；未改动主仓库或其他 worktree。
