# Verify T11.2 — 通用对话框框架与基础对话框（A0 独立复核）

- 复核日期：2026-12-31；被复核提交：`b826e709`（`feat(ct-ui): add reusable dialog framework and base dialogs`，基线 `fb9b1de5`）。
- 结论：**PASS WITH NOTES（0 阻断）**，同意合并 `reimpl`。

## 1. 写域与边界

| 检查 | 结果 |
| --- | --- |
| 改动文件（`git diff fb9b1de5..b826e709 --name-only`） | 仅 `crates/ct-ui/src/dialogs/{mod,frame,message,input}.rs`、`crates/ct-ui/src/lib.rs`（+`pub mod dialogs;`）、`crates/ct-ui/tests/dialogs_common.rs`、`docs/rust/{plan/handoff,reports}/T11.2.md` — 全部在写域内 |
| `Cargo.toml` / `Cargo.lock` 改动 | 0 行（无新三方依赖） |
| `unsafe` | 仅文档注释提及，无代码 `unsafe` |
| 越界改其他任务写域 | 无 |
| 提交 | 单条英文 subject/body，worktree 干净，未 push/merge/tag |

## 2. 功能核对

- `frame.rs`（430 行）：`DialogButton/DialogButtonRole/DialogOutcome/DialogFrameSpec/DialogKey/FrameAction/classify_frame_key/FocusCycle/DialogFrameShell`；Esc=取消、Enter=默认确认、Tab/Shift+Tab 焦点循环、和弦落穿；`DialogFrameShell` 遮罩 + 居中面板（520×600 约束）+ 按钮行。
- `message.rs`（498 行）：`MessageKind::{Question,Info,Warning,Error}`、`MessageButton`、`MessageState`（`decide`/`apply_key`）、`MessageDialog`（`impl Render` 在 L478）；Question 默认 Yes、Info/Warning/Error 默认 OK、Esc 仅在含 Cancel 时取消。
- `input.rs`（1356 行）：`TextEntryState`/`TextEntryView`（L334）、`ChooseItemState`/`ChooseItemView`（L647）、`ColorPickState`/`ColorPickView`（L982）、`DateSelectState`/`DateSelectView`（L1335）；四类均有真实 `impl Render`；校验失败保持打开、空列表安全、hex/闰年/月日校验。
- 无 placeholder / 仅 logic-only：五个视图均为真实 GPUI `Render` 实现，状态机 headless 可测。

## 3. 门禁复核（A0 核对 worker 日志 + 抽样）

| 命令 | Worker 实测 | A0 复核 |
| --- | --- | --- |
| `cargo test -p ct-ui --test dialogs_common --offline --locked` | exit 0，32 passed / 0 failed（5m13s） | 日志 `/tmp/T11.2-t1.log` 末尾 `test result: ok. 32 passed; 0 failed`，EXIT=0 |
| `cargo test -p ct-ui --offline --locked` | exit 0，**470 passed / 0 failed**（39m42s） | `/tmp/T11.2-tall.log` 26 行 `test result: ok` 合计 470 passed / 0 failed，无 FAILED；基线 438 + 32 = 470 |
| `cargo fmt --check -p ct-ui` | exit 0 | 报告记录无差异 |
| `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | exit 0（4m05s） | `/tmp/T11.2-clippy.log` 末尾 `Finished dev profile ... 4m 03s`，EXIT=0 |

## 4. 观察项（非阻断，交 T11.7 / Gate）

1. **角色命名口径**：实现为 `Positive/Negative/Other`（任务卡步骤），规格 §6 文案为 `Primary/Secondary/Destructive`，语义一一对应；Gate 汇总时统一口径即可。
2. **滚动容器**：当前 gpui-pre 快照 `Div` 无滚动 overflow 样式，body 仅 `max_h` 裁剪；长内容真实滚动留在 T11.7 e2e 阶段核验（退路：沿用 `palette_view` overlay 方案）。
3. **真实窗口挂载**：本任务不含 `app.rs`；焦点归属/归还、遮罩点击关闭、1280×800 截图取证归 T11.7。
4. **环境备注**：worker 在 `/tmp/ct-ui-lib` 补齐系统库 dev 符号链接（指向运行时 `.so`）以完成链接，未改系统包与仓库文件；A0 侧同环境可见。
5. 日期快捷行静态文案、指针点击 NOT VERIFIED（KD-ENV-04）已在 handoff §4 登记。

## 5. 结论

- 阻断项：0。批准合并 `agent/T11.2` → `reimpl`；T11.3–T11.6 可从合并后的 `reimpl` 拉分支并行开工。
