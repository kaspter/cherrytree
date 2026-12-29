# Gate M9 记录（树侧栏与编辑交互闭环）— 自动判定 PASS / AH/北仑已确认放行（2026-12-30）

- 时间：2026-12-30（UTC+8）；阶段：M9（T9.1–T9.5）；计划：`docs/rust/REIMPLEMENTATION_PLAN.md` v3.0 §17.5 与 `docs/rust/spec/m9-tree-edit.md` v1.0。
- 结论：**M9 Gate PASS，AH/北仑已确认放行（2026-12-30）**——`status.json` 中 T9.1–T9.5 均 `done`、`last_check.exit = 0`、`gates.M9 = passed / approved_by: AH`；`known-diffs.md` §4.14 与 `ui-parity-matrix.md` 确认声明已落库；放行后执行 `reimpl → RustCT` `--no-ff` 合并、annotated tag `m9` 与推送（实际 SHA 与 `ls-remote` 复核结果见 §8 及飞书在线计划文档 §48）。
- 集成分支：`reimpl`，最终集成提交 `184c62db`（T9.5 merge）；基线 `72d8abd1`（T9.1 规格冻结）；放行前文档收口提交 `2d0099a0`（`docs(m9): record M9 gate evidence and known diffs for AH release`）；放行记录提交见 §8。既有 `m7`/`m7-release`/`m8` 未移动。
- 任务卡/报告：`docs/rust/plan/tasks/T9.1–T9.5.md`、`docs/rust/plan/handoff/T9.1–T9.5.md`、`docs/rust/reports/T9.1–T9.5.md`、`docs/rust/reports/verify-T9.1–T9.5.md`、规格 `docs/rust/spec/m9-tree-edit.md`。

## 1. 任务、提交与独立复核

| 任务 | AU | 关键提交（实现 → merge） | 独立 C/AV 复核 | verify SHA-256 |
| --- | --- | --- | --- | --- |
| T9.1 规格/B9 冻结 | 2/2 | `72d8abd1`（`docs(m9): freeze M9 task cards and editable path`，直接入 `reimpl`） | A0 自检 PASS（B9 关键路径：gpui-rich editable/policy/keybindings 已在锁中可用，无需新三方依赖） | — |
| T9.2 树侧栏交互与 `tree/ops.rs` | 4/4 | `b91e48bf` → merge `8f671f75`（注：merge 顺序 T9.4→T9.3→T9.2→T9.5） | PASS WITH NOTES（0 阻断）：真实 GPUI `TreeView` 交互/键盘/拖拽 handler/过滤 + display-free `apply_tree_op`；指针直入受 KD-ENV-04 限制如实标注；`tree_interactions` 31 passed、ct-ui 全量 341 passed、fmt/clippy 0 | `da82d7fd27f9422321f7c414c918f3d005e7a925199bc0fe224612bf9af7b7f1` |
| T9.3 可编辑视图 `EditablePane` | 5/5 | `a3f5ec6e` → merge `89e32cfb` | PASS WITH NOTES（0 阻断）：全程 `dispatch_command` 用户门控未绕 policy，`ReadonlyPane` 零 diff；ct-editor 253 passed、ct-ui `editor_edit` 6 passed、fmt/clippy 0；实体级按键由 T9.5 e2e 补齐 | `4bbe47ac2df6f91d7f026d1d1e1804a425ddf439f9c3f8506d65cfaeac7e878e` |
| T9.4 查找替换行内条与树定位条 | 4/4 | `2758464e` → merge `fc0152c7` | PASS WITH NOTES（0 阻断）：`find_bar` 28 passed（pre-fix 全量 ct-ui 338 passed；post-fix 为等价 clippy 重构，fmt/clippy `--all-targets -D warnings` 0；全量由 T9.5 合并态 390 passed 复核）；`ShowAllMatches` 明确 unsupported 不冒充 | `617cfa4c281f2a87930b92c9c991b9f090568bc1c752fe82588b44e5bbcdf4c6` |
| T9.5 主窗集成与端到端闭环 | 5/5 | 首轮 `53601771`（A0 复核退回）→ 返工 `845113de` → merge `184c62db` | PASS WITH NOTES（0 阻断）：A0 首轮退回 3 项（截图几何/旧窗、定位不切面板、真实键盘证据不足），返工后复核通过；ct-ui 390 passed（含 doc_session 10、editor_edit 6、find_bar 28、tree_interactions 31）、ct-editor 253 passed、fmt/clippy 0、smoke OK、e2e 关键步骤 PASS + 三帧 1280×800 可复跑 | `299dac894f7605c4a0a90d90ae171a41dad4211cfdfe9bc86c6b0f1bfa08f0e7` |

- 独立复核均为 A0 单轮聚焦只读核对（提交/写域/diff/占位扫描/报告与日志/实看三帧截图）；0 阻断。
- T9.5 返工要点：`m9_e2e.sh` 改 PID 取 WID + 旧窗清空等待 + client `1280×780` + `windowmove 0 0` + 几何断言 + manifest 幂等保留非 T9.5 条目；`apply_locate_selection` 经 `select_node` 切首匹配与右面板；`FocusTarget{Tree,Editor}` + 既有命令 `toggle_focus_tree_text`（Ctrl+Tab）打通焦点链并修掉树回调/重命名两处重入 panic。

## 2. 最终集成态检查与证据

环境：`source scripts/m4-env.sh`（`CARGO_TARGET_DIR=spikes/gpui_linux/target`、`RUSTFLAGS="-L /tmp/ct-ui-lib"`、`CARGO_BUILD_JOBS=1`、`CARGO_NET_OFFLINE=true`）；cargo 经 `flock /tmp/ct-cargo.lock` 串行；共享 target 下跨 worktree 需先只清 `ct-editor` 旧产物（KD-ENV-06）。

| # | 命令 | exit | 实测结果 / 日志 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --offline --locked`（T9.5 返工后，`845113de` 同源） | 0 | **390 passed / 0 failed / 0 ignored**（lib 134 + 20 集成目标 256 + 其余空目标；含 `doc_session` 10、`editor_edit` 6、`find_bar` 28、`tree_interactions` 31；既有 `find_dialog` 6、`tree_model` 8、`tree_perf` 1 无回退）；日志 `/tmp/T9.5-test-ui.log` |
| 2 | `cargo test -p ct-editor --offline --locked` | 0 | **253 passed / 0 failed / 0 ignored**（新增 `editable_pane` 6；既有无回退）；日志 `/tmp/T9.5-test-editor.log` |
| 3 | `cargo fmt --check -p ct-ui -p ct-editor` | 0 | 无格式差异 |
| 4 | `cargo clippy -p ct-ui -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | 0 warning / 0 error |
| 5 | `bash scripts/check.sh`（放行前集成态 `184c62db`，完整门禁） | 0 | 依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --check` 通过、`cargo clippy --workspace --all-targets -- -D warnings` 通过、`cargo test --workspace` **1163 passed / 0 failed / 0 ignored（76 个 test result 行）**；日志 `/tmp/ct-m9-check.log`。注：clippy 阶段 `ct-cli` manifest 的 2 条 `unused_crate_dependencies`（`ct-import`/`ct-search`）由环境 `--force-warn` 产生，非 M9 引入、不导致失败（M8 同构） |
| 6 | `CT_UI_SMOKE_SECONDS=3 bash crates/ct-ui/scripts/smoke.sh` | 0 | `process alive after 3s: OK`（build 43.14s），零残留 `ct-ui`/`Xvfb`；日志 `/tmp/ct-m9-smoke.log` |
| 7 | `bash crates/ct-ui/scripts/m9_e2e.sh`（主仓库合并态复跑） | 0 | 关键步骤 PASS；三帧 1280×800 重采；`sha256sum -c out/ui-baseline/rustct/manifest.sha256` **15/15 OK**（M8 基线 12 条保留 + T9 3 条）；日志 `/tmp/ct-m9-e2e-final.log` |
| 8 | `bash scripts/gate.sh M9`（文档提交后 clean worktree） | 0 | `PASS M9: 5 个任务均 done 且检查通过` / `GATE M9: PASS`（文档提交后 clean worktree 复核，见 §8） |

> 说明：ct-ui 全量 390 passed 由 T9.5 worker 在其 worktree 最终态实跑（`/tmp/T9.5-test-ui.log`）；合并态同源（`184c62db` 仅合并 + 无代码改动）并在 `check.sh` 的 workspace 全量 1163 passed 中覆盖 ct-ui 全部目标与 T9.5 新增 `doc_session` 10。

## 3. 六条完成标准逐条证据

1. **真实 GPUI 界面可见**：真实 `ct-ui` 二进制在 `Xvfb :98 1280x800x24 + openbox` 启动，采集 `T9.1-tree-edit-1280x800-zh.png`（树选中行/可编辑正文/完整状态栏含光标与节点信息）、`T9.2-find-replace-1280x800-zh.png`（行内查找条 `ciao | 1 / 1` + 匹配黄色高亮）、`T9.3-tree-filter-1280x800-en.png`（EN 定位条 `b | 1 / 1` + 树过滤 + 右栏切到 `b` 富文本 `ciao rich`/粗斜下划线/删除线等真实内容）。三帧均 1280×800、client 1280×780 完整标题栏+状态栏，无 placeholder/静态图冒充。
2. **端到端可操作**：`m9_e2e.sh` 真实 `xdotool key/type` 断言逐项 PASS——Ctrl+F 打开行内条并输入 `ciao` 计数 1/1 + 高亮、F3 迭代、编辑器键入 `PERSIST9`、Home/Shift+End 选区、Ctrl+B（落盘 XML `weight="heavy"`）、Ctrl+N 新增兄弟节点 + 标题脏标记、Ctrl+S 保存（节点 10→11）、重启进程后持久化、Ctrl+Z/Y 撤销重做、Ctrl+T 定位 `b` 1/1 并切换右栏富文本；`toggle_focus_tree_text`（Ctrl+Tab）切树/编辑器焦点。受限项如实分组 RESTRICTED/NOT VERIFIED（见 §5）。
3. **禁止 placeholder / logic-only 冒充分级**：`TreeView` 真 GPUI 交互与 `tree::ops` 写回、`EditablePane` 真 gpui-rich 可编辑策略（全程 `dispatch_command` 门控，未绕 policy）、`FindBarView` 真行内条 + `FindBarHost` 队列桥接、`ShellApp` 真实双面板/会话/状态栏闭环；无 `todo!`/`unimplemented!`/假计数；`ShowAllMatches` 明确 unsupported 不造面板。
4. **固定 1280×800 截图对照**：全部 RustCT 帧 `manifest.sha256` 15/15 OK（M8 12 条 + T9 3 条）；`out/ui-baseline/oracle-main-1280x800-zh.png` 等 15 张原版基准在位；`out/` 未入库；脚本可复跑且幂等（保留非 T9.5 条目）。
5. **门禁不降级**：`scripts/check.sh`（依赖守卫/unsafe 守卫/fmt/clippy workspace/test workspace）、`smoke.sh`、`m9_e2e.sh`、`gate.sh M9` 规则未放宽；`#![forbid(unsafe_code)]` 全 crate 保留、无 `unsafe`、无新三方依赖、Cargo.toml/Cargo.lock 零改动；`gate.sh M9` 校验 5 任务 done/report/last_check exit 0/无 open blocker/known-diffs/acceptance/clean worktree/out 未入库/无 >1MB 入库文件。
6. **独立复核与写域隔离**：T9.2/T9.3/T9.4 写域严格隔离（T9.2 仅 `tree/**`+tests；T9.3 仅 `ct-editor` 导出/editable.rs+tests；T9.4 仅新建 `find_bar.rs`+tests，未改 `lib.rs`）；T9.5 写域 `app/wiring/lib/doc_session/tests/scripts/docs`；A0 单轮聚焦复核 0 阻断，首轮退回项已逐项闭环并复核。

## 4. 真实截图与交互证据

- 截图目录：`out/ui-baseline/rustct/`（manifest 15/15 OK）：
  - `T9.1-tree-edit-1280x800-zh.png`（52561 B，`b0fb8c08…ea0a66aa`）
  - `T9.2-find-replace-1280x800-zh.png`（59337 B，`73a680a4…faca69b`）
  - `T9.3-tree-filter-1280x800-en.png`（53719 B，`b9a2b94d…da6451`）
- 对照基准：`out/ui-baseline/oracle-main-1280x800-en.png`、`oracle-main-1280x800-zh.png` 等 15 张 P0.1 原版帧。
- 环境限制（沿用 KD-ENV-04）：`Xvfb + gpui-pre-linux` 下 XTest 鼠标不产生 XI2 `ButtonPress`，鼠标点击/拖拽/右键/tooltip 记 `NOT VERIFIED`（handler 单测 + 静态核对佐证）；树焦点/替换第二录入框等受限路径见 `known-diffs.md` §4.14 与 `verify-T9.5.md` §3.3。

## 5. 已知差异与 AH/北仑放行确认

`docs/rust/spec/known-diffs.md` §4.14 汇总 M9 非阻断差异（KD-T9.2-01..03、KD-T9.3-01..04、KD-T9.4-1..5、KD-T9.5-01..06、KD-ENV-06），另 `ui-parity-matrix.md` 已按 M9 实态更新为 implemented 27 / logic-only 50 / missing 59 / blocked 7（合计 143）。**AH/北仑确认（2026-12-30）**：接受 `known-diffs.md` §4.14 全部 M9 非阻断差异（含 Xvfb 受限键盘路径/鼠标拖拽/tooltip NOT VERIFIED、F2/Left-Right/Shift+Alt 等遗留项如实记录并留后续波次）；确认 `ui-parity-matrix.md` M9 更新统计；确认下列条款并批准放行：

1. 接受 §4.14 M9 全部非阻断差异，重点：F2 内联重命名真实键盘路径 `RESTRICTED`（冻结 TreeView 缓冲入口 + headless 焦点注册限制，写回由单测覆盖）；替换第二录入框键盘 `RESTRICTED`；树节点删除键盘入口缺失（注册表无绑定，写回单测覆盖，UI 入口走 M11）；Left/Right 范围选区与 `Shift+Alt` 和弦未闭环；鼠标点击/拖拽/右键/tooltip 按 `NOT VERIFIED`（KD-ENV-04）。
2. 确认 M9 范围仅树侧栏交互、可编辑视图、查找替换行内条与主窗端到端闭环；完整查找对话框/树右键菜单/节点属性对话框/全部匹配视图归 M11，i18n 全量/主题视觉归 M12，表格/列表/对象等富内容编辑归 M10。
3. 确认沿用 blocked 分级：IME B7、跨应用剪贴板 B2（未引入 `arboard`）、文件选择器 B5、终端、LaTeX B6、拼写 B3、语法高亮 B4、Wayland B8；M9 未新增三方依赖。
4. 确认 KD-ENV-06 共享 target 跨 worktree 污染处置（flock 内仅清 `ct-editor` 旧产物后串行重建）作为环境项，不阻断 Gate。
5. 批准 M9 Gate 放行，授权 `reimpl → RustCT` `--no-ff` 合并、创建 annotated tag `m9`、推送 `RustCT`/`reimpl`/`m9` 并 `git ls-remote` 复核。

## 6. 未决 / 后续波次

- 冻结 API 缺口（F2 重命名缓冲暴露、替换条第二录入框焦点遍历）如需打通，按失败升级回推 TreeView/find_bar；完整属性/右键菜单/模态查找对话框归 M11。
- 真实鼠标/菜单展开/tooltip/IME/跨应用剪贴板等环境受限项待可用环境补测。
- M10 富内容编辑（表格/列表/代码框/对象/字符段落格式全套）、M11 对话框与终端、M12 全量视觉/i18n 待按计划启动。

## 7. 环境与进程清理

- `source scripts/m4-env.sh` + `flock /tmp/ct-cargo.lock` 串行；`/tmp/ct-ui-lib` 符号链接在位；共享 target 下只清过 `ct-editor` 旧产物（KD-ENV-06）。
- `m9_e2e.sh` 结束 trap 清理自启 `ct-ui`/`Xvfb :98`/`openbox --sm-disable`；复核无残留 `ct-ui`/`Xvfb`/e2e openbox（仅环境自带系统 `/usr/bin/openbox --config-file /opt/gem/openbox.xml` pid 32339 未触碰）。
- 工作树在文档收口提交后保持干净；`out/` 未入库。

## 8. AH/北仑放行与发布记录（2026-12-30）

- 放行前集成提交 `184c62db`（T9.5 merge）；T9.2–T9.5 已合并 `reimpl`；`status.json` T9.1–T9.5 全 `done`、`last_check.exit=0`、`gates.M9.state=pending / approved_by=null`；`known-diffs.md` §4.14、`ui-parity-matrix.md`、`gate-M9.md` 已入库；文档收口后在 clean worktree 运行 `bash scripts/gate.sh M9`：`PASS M9: 5 个任务均 done 且检查通过` / `GATE M9: PASS`（exit 0）。
- **AH 决定**：北仑/AH 于 2026-12-30 批准 M9 Gate 放行；`status.json` `gates.M9 = passed / approved_by: AH`；确认事项见 §5 与 `known-diffs.md` §4.14 确认声明。
- **实现基线**：`reimpl` 放行前 `184c62db`（T9.5 merge）+ 文档提交 `2d0099a0`；`status.json` 的 T9.1–T9.5 均 `done`，handoff/report/verify/last_check(exit 0) 在位；`known-diffs.md` §4.14 与 `ui-parity-matrix.md` 确认声明已获确认。
- **发布动作**：放行记录提交 `reimpl`（`docs(plan): record AH approval and release of M9 gate`）后，`reimpl` 以 `--no-ff` 合并入 `RustCT`（`Merge reimpl into RustCT for M9 gate`）；在合并提交创建 annotated tag `m9`；推送 `RustCT`、`reimpl`、tag `m9` 并 `git ls-remote` 复核一致；既有 `m7`/`m7-release`/`m8` 未移动；工作树干净、无遗留 `ct-ui`/`Xvfb`/e2e/cargo 进程。放行提交、合并提交、tag 对象/指向 SHA 与远端复核记录见飞书在线计划文档 §48 及发布汇报。
- **后续**：M9 放行后按计划 v3.0 进入下一里程碑（M10 富内容编辑界面 / M11 对话框与附属功能 / M12 视觉与行为全量复刻）；M9 遗留 NOT VERIFIED 与 §4.14 非阻断项按计划留待后续波次补测。