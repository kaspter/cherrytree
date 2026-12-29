# verify-T9.5 — Worker 自检记录（W1）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；worktree
  `/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T9.5`；
  分支 `agent/T9.5`，基线 `8f671f75`。
- 性质：本轮为 **worker 自检**（命令、退出码、计数、写域核对）；独立 C/AV 只读复核
  由后续轮次追加，本文件不冒充已通过独立复核。
- 任务卡：`docs/rust/plan/tasks/T9.5.md`；交接：`docs/rust/plan/handoff/T9.5.md`；
  实现报告：`docs/rust/reports/T9.5.md`。
- 本轮为 A0 复核退回后的返工：首轮 3 项必须解决项已处理并复跑验收。

## 1. 自检结论

**PASS（附受限项；无阻断项）。** T9.2/T9.3/T9.4 模块真实装配进 `ShellApp` 主窗：树操作
→ 会话写回/脏标记、可编辑/只读双面板、查找替换队列桥接、状态栏光标/消息闭环；返工三项
（截图几何/旧窗清理/manifest 幂等、定位命中→面板切换、焦点链与真实键盘取证）已闭合。
ct-ui 390 passed、ct-editor 253 passed、fmt 干净、clippy `--all-targets -D warnings` 干净、
smoke 存活、Xvfb 端到端三帧落盘并通过 manifest 校验。写域隔离满足任务卡；无新依赖、
无 `unsafe`、无 panic 占位。

## 2. 命令与退出码（真实记录）

环境：`source scripts/m4-env.sh`；`CARGO_TARGET_DIR=…/spikes/gpui_linux/target`；
`RUSTFLAGS=-L /tmp/ct-ui-lib`；`CARGO_BUILD_JOBS=1`；`CARGO_NET_OFFLINE=true`；cargo 命令
一律 `flock /tmp/ct-cargo.lock timeout 2400s … --offline --locked`。

| # | 命令 | 退出码 | 计数 / 结果 | 日志 |
| --- | --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --offline --locked` | 0 | 390 passed / 0 failed / 0 ignored（22 目标 + doc-tests） | `/tmp/T9.5-test-ui.log` |
| 2 | `cargo test -p ct-editor --offline --locked` | 0 | 253 passed / 0 failed / 0 ignored（无回退） | `/tmp/T9.5-test-editor.log` |
| 3 | `cargo fmt -p ct-ui -p ct-editor` + `cargo fmt --check` | 0 | 无格式差异 | 同轮 flock |
| 4 | `cargo clippy -p ct-ui -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | 0 warning / 0 error | `/tmp/T9.5-clippy.log` |
| 5 | `CT_UI_SMOKE_SECONDS=3 bash crates/ct-ui/scripts/smoke.sh` | 0 | 进程存活 3s，deadline 18s，OK | `/tmp/T9.5-smoke.log` |
| 6 | `bash crates/ct-ui/scripts/m9_e2e.sh` | 0 | 三帧 1280×800；`sha256sum -c` 三帧 OK；关键步骤 PASS | `/tmp/T9.5-e2e.log` |

clippy 返工记录：`apply_locate_selection` 内嵌套 `if` 触发 `collapsible_if`，按建议
合并为 `if let Some(first) = first && …`；无 `#[allow]` 压制、未放宽 `-D warnings`。

## 3. 端到端取证（Xvfb :98 + openbox，真实 GPUI 窗口 + XTest/xdotool）

### 3.1 三帧观察

| 帧 | 语言 | 观察到的真实证据 |
| --- | --- | --- |
| `T9.1-tree-edit-1280x800-zh.png` | zh_CN.UTF-8 | 菜单/工具栏/树选中行/编辑器正文/状态栏完整可见；client 1280×780 置顶左，状态栏未被裁切 |
| `T9.2-find-replace-1280x800-zh.png` | zh_CN.UTF-8 | Ctrl+F 打开查找条；查询 `ciao`；计数 `1 / 1`；编辑器内匹配黄色高亮；F3 迭代计数保持 `1/1` |
| `T9.3-tree-filter-1280x800-en.png` | en_US.UTF-8 | Ctrl+T 打开定位；查询 `b`；树过滤仅剩匹配节点 `b`；首匹配选中并切换到 `b` 富文本面板；计数 `1 / 1` |

### 3.2 脚本内逐步断言（`/tmp/T9.5-e2e.log`，`steps.log` 同内容）

| 步骤 | 按键/动作 | 结果 | 观察 |
| --- | --- | --- | --- |
| geometry | 启动后取 PID WID + 几何断言 | PASS | 位置 (2,44)，外框 1280×780（client 1280×780） |
| find-in-node | Ctrl+F → `ciao` → Enter | PASS | 条计数 `1/1`，匹配高亮 |
| find-next | F3 | PASS | 计数保持 `1/1` |
| editor-type | 关闭条 → 点击编辑器 → 键入 | PASS | `PERSIST9` 进入编辑器 |
| format-bold | Home → Shift+End → Ctrl+B | PASS | 选区加粗；落盘后 XML `weight="heavy"` |
| tree-add-sibling | Ctrl+N | PASS | 树新增兄弟行，标题变 dirty |
| save | Ctrl+S | PASS | `PERSIST9` 落盘；节点数 10 → 11 |
| undo | Ctrl+Z | PASS | 加粗在视图内撤销 |
| redo | Ctrl+Y | PASS | 加粗在视图内重做 |
| window-teardown | phase 切换 | PASS | 旧 CherryTree 窗清空后再起新进程 |
| reopen-persistence | 重启进程加载同一文件 | PASS | `PERSIST9` 与新增节点跨进程存活 |
| locate-node | Ctrl+T → `b` | PASS | 计数 `1/1`，树过滤到 `b` |
| locate-switches-pane | 定位首匹配 | PASS | 右面板切到 `b` 富文本（`ciao rich`） |
| manifest-sha256 | 三帧哈希校验 | PASS | `sha256sum -c` 三帧 OK；既有非 T9.5 条目（M8 基线帧）原样保留，旧 T9.5 段按头注释整段替换 |

manifest 幂等性复核（返工项）：`rewrite_manifest` 读取现有 manifest，丢弃从 `^# T9.5 M9`
头注释到文件尾的旧 T9.5 段（无该头则保留全部），再追加新的 T9.5 段（头 + BEGIN/END +
三帧哈希）。已在两种场景各连跑验证：

- **合并场景**：worktree 内放入主仓库 M8 的 12 条基线帧 + 旧一波 T9.5 段（旧哈希）。
  首跑后 M8 条目全部保留、旧 T9.5 哈希被新三帧替换，`sha256sum -c` 15 条全部 OK；
  第二跑 manifest 与首跑逐字节一致、无重复段。
- **T9 独立场景**：worktree 无 M8 条目，manifest 仅含 T9.5 段，`sha256sum -c` 3 条 OK。

脚本可复跑：`bash crates/ct-ui/scripts/m9_e2e.sh`；fixture 复制到 `/tmp/ct-t95-e2e/`，
不污染原始 fixtures；trap 兜底清理 `ct-ui` / Xvfb / openbox 残留。

### 3.3 受限项（真实原因 + 可复现命令，非笼统 NOT VERIFIED）

| 步骤 | 状态 | 真实原因 / 复现 |
| --- | --- | --- |
| rename-F2 | RESTRICTED | `tree_node_prop` 在 app 层仅记录状态提示；重命名缓冲在 TreeView 自有 key handler 内，需树焦点持有 GPUI 焦点；headless 程序化焦点注册进不了 dispatch tree，XTest 点击行在 defer 快照后命中不可靠。复现：Ctrl+N 后 `xdotool key F2`，状态栏报 `Inline rename: press F2 in the tree…`。TreeView 内部冻结；属性对话框 M11。 |
| replace-second-entry | RESTRICTED | 替换条第二个合成条目键盘不可达：Tab 焦点遍历被吞，点击坐标命中不了第二条目。复现：Ctrl+H → Tab → 键入，文本落入查找框。替换写回由 ct-editor headless 测试覆盖。 |
| tree-node-delete | RESTRICTED | 注册表未给 `tree_node_del` 注册键盘绑定；删除走右键菜单/属性对话框（M11）。 |
| editor-arrow-selection | RESTRICTED | Home/Shift+End 选区已验证；Left/Right 范围选区与 Shift+Alt 树移动和弦本轮未闭环。 |

## 4. 未复跑 / 未验证项（如实标注）

- 真实指针交互（点击/拖拽/右键/tooltip）：XI2 限制 KD-ENV-04，NOT VERIFIED；树拖拽与
  右键菜单、节点属性对话框留 M11。
- 真实 IME（B7）、跨应用剪贴板（B2）、文件选择器（B5）、终端、LaTeX（B6）、拼写（B3）、
  语法高亮（B4）：沿用既有 blocked 分级，本轮不纳入。
- `ShowAllMatches` 对话框 M11（KD-T9.4-1）；完整右键菜单 / 节点属性对话框 M11；
  Find/Replace All i18n 缺 key（KD-T9.4-2，M12）；正则 deferred（KD-T9.4-3）；
  键入不实时搜索（KD-T9.4-4）；完整查找对话框 M11（KD-T9.4-5）。

## 5. 写域核对（`git status --short`）

```
 M crates/ct-ui/scripts/m9_e2e.sh    # 端到端脚本：PID WID、几何断言、旧窗等待、幂等 manifest、逐步键盘断言
 M crates/ct-ui/src/app.rs           # 焦点目标/分发窗口感知/定位切换/计数回填/重入修复/条焦点停放
 M crates/ct-ui/src/wiring.rs        # READY_IDS 增补 toggle_focus_tree_text
 M crates/ct-ui/tests/doc_session.rs # 定位首匹配切换 / 空过滤断言
```

未触碰（任务卡禁改）：`ct-editor/**`、`ct-core/**`、`ct-search/**`、`ct-storage/**`、
`tree/**` 模型/视图、`find_bar.rs`、`find_dialog.rs`、fixtures、`status.json`、
`known-diffs.md`、`scripts/check.sh` / `gate.sh`、`Cargo.toml`、`Cargo.lock`。

## 6. 约束核对

- 新代码无 `unsafe`（grep 仅命中 `#![forbid(unsafe_code)]`）；未新增三方依赖。
- 未 push / merge / tag；未写飞书；未更新 `status.json` / `known-diffs.md`。
- 截图不入库；`out/` 忽略，manifest 登记路径/SHA-256/复现命令。

## 7. 基线帧 SHA-256

| 帧 | SHA-256 |
| --- | --- |
| `T9.1-tree-edit-1280x800-zh.png` | `b0fb8c0897670f5e66357df2a39d60354fc43674dd087cd1a10106f3ea0a66aa` |
| `T9.2-find-replace-1280x800-zh.png` | `73a680a432807c0cd9e2706ec8b4e646ea3f6a690544c05e3becedaa1faca69b` |
| `T9.3-tree-filter-1280x800-en.png` | `b9a2b94de05549babf35b6ab03201456cd1532a89f1cedf0aaf9ecbc2fda6451` |

## 8. 待后续

- A0 汇总候选 known-diffs；独立 C/AV 只读复核。
- 冻结 API 缺口（F2 重命名缓冲暴露、替换条目第二框焦点遍历）如需打通，按任务卡失败升级
  流程在报告登记最小复现并报 A0，不跨写域直接改 TreeView / find_bar 内部。
