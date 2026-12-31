# Verify T11.4 — 树/节点/附属对话框族与树右键菜单（A0 独立复核）

- 复核日期：2026-12-31；被复核提交：`3b230657`（`feat(ct-ui): add T11.4 tree/node dialog family and tree context menu`，基线 `017210be`）。
- 结论：**PASS WITH NOTES（0 阻断）**，同意合并 `reimpl`。

## 1. 写域与边界

| 检查 | 结果 |
| --- | --- |
| 改动文件 | 仅 `crates/ct-ui/src/dialogs/tree_dialogs.rs`、`crates/ct-ui/tests/dialogs_tree.rs`、`docs/rust/{plan/handoff,reports}/T11.4.md`（4 文件 +3246 行）— 全在写域内 |
| Cargo / lock / 新依赖 | 无改动 |
| `unsafe` / panic | 源码无 `unsafe`/`panic`/`unwrap`/`expect` |
| 禁写域（`bookmarks.rs`/`tree/**`/`dialogs/{frame,message,input}`） | 未改 |
| 提交 | 单条英文；worktree 干净；未 push/merge/tag |

## 2. 功能核对

- `tree_dialogs.rs`（7 个 `impl Render`）：`NodePropsDialog`（L645）、`BookmarksDialog`（L991）、`QuickSelectDialog`（L1328）、`InvolvedNodesDialog`（L1649）、`TreeSummaryDialog`（L1919）、`AboutDialog`（L2170）、`TreeContextMenu`（L2498）——均为真实 GPUI 视图。
- 结果类型齐备：`NodePropsResult`、`BookmarksResult`、`QuickSelectResult`（`Selected(NodeId)`）、`InvolvedResult`、`SummaryResult`、`AboutResult`、`TreeMenuAction`。
- 节点属性：名称/语法/只读/书签/排除本节点/排除子节点/标签/图标 id/创建·修改时间；空名拒绝。书签：复用 `bookmarks::menu_entries`，跳转/移除/重排/升降序/缺失节点标记/空态安全。Quick Select：前序拍平 + 过滤 + Enter。摘要：节点/图片/LaTeX/嵌入文件/表格/代码框/锚点/共享节点/字符数。About：`CARGO_PKG_VERSION`、不联网。右键菜单：17 条命令 id，循环导航，Enter/Esc。

## 3. 门禁复核（A0 核对 worker 报告与日志）

| 命令 | Worker 实测 | A0 复核 |
| --- | --- | --- |
| `cargo test -p ct-ui --test dialogs_tree` | exit 0，17 passed / 0 failed | 报告一致 |
| `cargo test -p ct-ui` | exit 0，**487 passed / 0 failed**（470 基线 + 17） | `/tmp/t114-fulltest.log` 27 行 `test result: ok` 合计 487 passed / 0 failed，`FULLTEST_EXIT=0` |
| `cargo fmt --check -p ct-ui` | exit 0 | 报告记录无差异 |
| `cargo clippy -p ct-ui --all-targets -- -D warnings` | exit 0（3m37s） | 报告一致 |

## 4. 观察项（非阻断，交 T11.7 / Gate）

1. **KD-M11-ICON**：图标选择未接图标数据集（节点属性仅携带图标 id，`dialogs::input` 数据集待 T11.7 注入或登记非阻断差异）。
2. **KD-M11-SYNTAX**：语法选项默认仅 plain/rich，程序语言语法列表待 T11.7 从配置/树注入；日期字段为 Unix 秒原文未做日历格式化；节点名加粗/斜体/下划线/删除线/前景色未投影（`ct-core`/既有能力边界，登记）。
3. **KD-M11-MENU**：右键菜单缺重命名/复制/粘贴行（`commands.rs` 无独立命令 id，已如实登记未静默丢弃）；书签重排/排序仅本地投影，落库由 T11.7 处理。
4. 真实窗口挂载、焦点/遮罩、1280×800 截图、指针点击 NOT VERIFIED（KD-ENV-04）归 T11.7。
5. `dialogs/mod.rs` 注册由 T11.7 完成。

## 5. 结论

- 阻断项：0。批准合并 `agent/T11.4` → `reimpl`。
