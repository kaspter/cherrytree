# Gate M10 记录（富内容编辑界面）— 自动判定 PASS / AH/北仑已确认放行（2026-12-31）

- 时间：2026-12-31（UTC+8）；阶段：M10（T10.1–T10.6）；计划：`docs/rust/REIMPLEMENTATION_PLAN.md` v3.0 与 `docs/rust/spec/m10-rich-edit.md` v1.0。
- 结论：**M10 Gate PASS，AH/北仑已确认放行（2026-12-31）**——`status.json` 中 T10.1–T10.6 均 `done`、`last_check.exit = 0`、`gates.M10 = passed / approved_by: AH`；`known-diffs.md` §4.15 与 `ui-parity-matrix.md` M10 更新已确认落库。放行后执行 `reimpl → RustCT` `--no-ff` 合并、annotated tag `m10` 与推送（实际 SHA 与 `ls-remote` 复核结果见 §8 及飞书在线计划文档 §51–§52）。
- 集成分支：`reimpl`，最终集成提交 `f3c97225`（T10.6 merge）；基线 `1fba7f32`（T10.1 规格冻结）；T10.2b 修复 merge `ab3406eb`；放行前文档收口提交见 §8。
- 任务卡/报告：`docs/rust/plan/tasks/T10.1–T10.6.md`、`docs/rust/plan/handoff/T10.1–T10.6.md`、`docs/rust/reports/T10.1–T10.6.md`（含 `T10.2b.md`）、`docs/rust/reports/verify-T10.1–T10.6.md`（含 `verify-T10.2b.md`）、规格 `docs/rust/spec/m10-rich-edit.md`。

## 1. 任务、提交与独立复核

| 任务 | AU | 关键提交（实现 → merge） | 独立 C/AV 复核 | verify SHA-256 |
| --- | --- | --- | --- | --- |
| T10.1 规格/B10 冻结 | 2/2 | `1fba7f32`（`docs(m10): freeze M10 rich-content edit task cards and spec`，直接入 `reimpl`） | A0 自检 PASS（B10 关键路径：全部主路径可用 gpui-rich 0.1.0-pre.3 原生能力完成，无需新三方依赖；B1–B8/`open` 保持 blocked） | — |
| T10.2 桥往返保真 | 5/5 | `e7099948` → merge `c6db34b3` | PASS WITH NOTES（0 阻断）：`bridge_forward.rs`/`bridge_reverse.rs` 覆盖重/轻表格、代码框、列表/待办、PNG、锚点三态、嵌入文件、LaTeX、链接；`tests/bridge_rich.rs` 23 用例；报告列明 KD-BR-01..10 不可逆项 | `8a0fdfa70ad2983c70fab71af11dbd4fbadcf774b107568eabddcf070ce843b0` |
| T10.2b 列表元数据/插表写回 | 3/3 | `ec27b170` → merge `ab3406eb` | PASS WITH NOTES（0 阻断）：前向桥剥离前缀为 `list_item` 元数据、反向按元数据重建 canonical 前缀（3 空格/级、`• `、`n. `、`☑ `/`☐ `，有序按层级栈重编号）；模型层 InsertTable/行列增删往返 5 例；ct-editor 321 passed（316+5） | `9760bf9fc6669627a7f7ad28db81eb187a940681d110dcfd0f5a9161c791cbd3` |
| T10.3 可编辑富内容命令面 | 5/5 | `469f680a` → merge `0df6415a` | PASS WITH NOTES（0 阻断）：`EditablePane` 表格/代码框/列表/对象/段落命令面，全部经 `dispatch_command(CommandSource::User)` 用户门控，未用 programmatic；`tests/rich_edit.rs` 16 用例；鼠标受限项如实标注（KD-ENV-04） | `03b262edc641c33ca93aa42a09a41b12ae60ed78cc2197f57cb770d1c97252a3` |
| T10.4 只读富内容渲染 | 5/5 | `db2fb793` → merge `43992760` | PASS WITH NOTES（0 阻断）：`render/builder.rs`/`style_map.rs` 补重/轻表格、代码框、列表块、锚点、嵌入文件、LaTeX、图片；`tests/render_rich.rs` 24 用例；与 T10.2 只读/可编辑前缀口径差异已说明 | `37a6b0cb2ab7766d74c345e51d3eaa63b94536df281e59ef5363fe3ace723ec3` |
| T10.5 `rich_ops` 决策层 | 5/5 | `e42df95d` → merge `a2e5e7f6` | PASS WITH NOTES（0 阻断）：display-free 分类层 59 个已映射 ID、11 条 blocked、`handle_table` 参数校验；文本转换 4 纯函数（Unicode 大小写/去尾空格/Tab⇄空格）；`tests/rich_ops.rs` 31 用例；预留意图待 T10.6/M11 | `38ddceff5297bb42a223d06703fc9032973646b459ee78d820265a87511b029a` |
| T10.6 主窗集成与端到端 | 6/6 | `fa3aed28`（功能）+ `e146223b`（A0 根因修复/定稿）→ merge `f3c97225` | PASS WITH NOTES（0 阻断）：`app.rs` 富内容分发、共享别名 `resolve_holder` 写回 master、`keys.rs` 标点键名归一化、命令面板可用性/焦点修复、`m10_e2e.sh` 表格三连 + 重开持久化；ct-ui 438 passed、workspace 1279 passed、e2e 40 PASS | `9dab10459bde43c075ef794267c16af633a74dfcf37da9a670cbb5677d2a66b4` |

- 独立复核均为 A0 单轮聚焦只读核对（提交/写域/diff/占位扫描/报告与日志/实看三帧截图）；0 阻断。
- **A0 自诊 + 修复的表格回写根因链**（`e146223b`，均实证，详见 `verify-T10.6.md` §3、`T10.6.md` §5）：
  1. fixture 节点 `e`（id 10）是共享别名（`master_id=5`），ctd 只写别名壳 → `DocSession::resolve_holder` 沿 `shared_master_id` 链解引用，读/写/只读判定统一落 master；闭环回归经 `save_ctd`/`load_ctd` 验证。
  2. e2e 在 `locate_node` 后光标仍在既有表格 cell（XTest 点击不达，KD-ENV-04）→ 插表被嵌套进 cell（`rich_to_core` 只投影顶层 Grid）→ 脚本加 `ctrl+Home`（`MoveDocStart`）插在顶层。
  3. ctd writer 每表一行，`grep -c` 计数塌缩 → 改 `count_doc`（`grep -o | wc -l`）。
  4. GPUI 上报 `","` 而 registry 用 GTK keysym `comma` → `keys::normalize_key_name`（31 项标点映射，`parse`/`from_parts` 共用，含单测）。
  5. `ctrl+shift+b` 属 Move Column Left、Add Column 无加速键 → 改用命令面板 `run_palette_command "Add Column"`。
  6. 命令面板构造期灵敏度快照致命令全灰 + 编辑器焦点吞 Enter/Escape 不收起 → 打开时按当前 router 重投影可用性、root 接管焦点、关闭归还焦点（`app.rs`；`palette_view.rs` 未改）。

## 2. 最终集成态检查与证据

环境：`source scripts/m4-env.sh`（`CARGO_TARGET_DIR=spikes/gpui_linux/target`、`RUSTFLAGS="-L /tmp/ct-ui-lib"`、`CARGO_BUILD_JOBS=1`、`CARGO_NET_OFFLINE=true`）；cargo 经 `flock /tmp/ct-cargo.lock` 串行；共享 target 跨 worktree 需先只清 `ct-editor` 旧产物（KD-ENV-06）。

| # | 命令 | exit | 实测结果 / 日志 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --offline --locked`（worktree `e146223b` = 合并源 `f3c97225` 同树） | 0 | **438 passed / 0 failed / 0 ignored**（25 个 test result 行；lib 137、`command_palette_i18n` 17、`command_wiring` 13、`doc_session` 10、`find_bar` 28、`menu_bar` 11、`multi_node` 23、`rich_ops` 31、`rich_ops_wiring` 14、`tree_interactions` 31 等；基线 437 + `keys` 标点归一化单测 1）；日志 `/tmp/T10.6-final-ui6.log` |
| 2 | `cargo test -p ct-editor --offline --locked` | 0 | **321 passed / 0 failed**（316 基线 + T10.2b 5 条桥用例；T10.6 未改 ct-editor，沿用合并后复测日志 `/tmp/T10.6-postmerge-editor.log`） |
| 3 | `cargo fmt --check -p ct-ui` | 0 | 无格式差异 |
| 4 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 0 warning / 0 error（2m40s）；`/tmp/T10.6-fmt-clippy3.log`；`rich_ops.rs` 的 `#![allow(dead_code)]` 为 T10.5 既定豁免（未放宽门禁） |
| 5 | `CT_UI_SMOKE_SECONDS=3 bash crates/ct-ui/scripts/smoke.sh` | 0 | `process alive after 3s: OK`（构建 16.04s），零残留 `ct-ui`/`Xvfb`；`/tmp/T10.6-final-smoke2.log` |
| 6 | `bash crates/ct-ui/scripts/m10_e2e.sh` | 0 | **`E2E_EXIT=0`，40 条 `[step]` PASS**：geometry、locate-rich-node、table-insert（tables 2→3 / rows 6→8 / cells 12→16）、table-add-row（rows→9 / cells 18）、table-add-column（cells→21 / rows 9）、reopen-table-persist（3/9/21）、find-regression、toggle-bullet、toggle-checklist、save、persist-transform-on-disk、reopen-persistence、reopen-list-persist、frame3 EN、manifest-sha256；日志 `/tmp/T10.6-final-e2e4.log` |
| 7 | `sha256sum -c out/ui-baseline/rustct/manifest.sha256` | 0 | **18/18 OK**（M8/M9 15 条保留 + T10 3 条）；脚本内亦校验 |
| 8 | `bash scripts/check.sh`（workspace 完整门禁） | 0 | 依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --all --check` 通过、`cargo clippy --workspace --all-targets -- -D warnings` 0 error（2m37s）、`cargo test --workspace` **1279 passed / 0 failed / 0 ignored**（81 个 test result 行）；日志 `/tmp/T10.6-check-final2.log` |
| 9 | `bash scripts/gate.sh M10`（文档收口提交后 clean worktree） | 0 | 见 §8 |

## 3. 六条完成标准逐条证据

1. **真实 GPUI 界面可见**：真实 `ct-ui` 二进制在 `Xvfb :98 1280x800x24 + openbox` 启动，采集三帧：
   `T10.1-rich-edit-1280x800-zh.png`（节点 `e` 中文富内容：heavy/light 表格、codebox python、anchored widgets、anchor chip）、
   `T10.2-table-edit-1280x800-zh.png`（新顶层 2×2 表格插在 `anchored widgets:` 之前，非嵌套）、
   `T10.3-objects-format-1280x800-en.png`（EN 界面对象/格式）。三帧均 1280×800，client 1280×780 含标题栏/菜单/工具栏/树/状态栏；无 placeholder/静态图冒充。
2. **端到端可操作**：`m10_e2e.sh` 真实 `xdotool key/type` 断言逐项 PASS——`ctrl+Home` + `Shift+Alt+H` 插表（落盘 tables 2→3）、`Ctrl+,` 增行（rows→9）、命令面板 `Ctrl+Shift+P` → `"Add Column"` → Enter 增列（cells→21）、保存、关窗重开后仍为 tables=3 rows=9 cells=21；列表/待办切换与前缀落盘、大写变换落盘并重载保留、查找回归 1/1、F3 迭代。受限项如实分组（§5）。
3. **资产与文案一致**：中文界面帧标题 `*e2e.ctd - /tmp/ct-t10-e2e - CherryTree 0.1.0`、菜单/工具栏/状态栏为 zh_CN；EN 帧为英文；列表/表格/代码框/锚点/嵌入文件渲染为真实 GPUI 控件。
4. **禁止 placeholder / logic-only 冒充分级**：表格/代码框/列表/锚点/图片/链接均经 gpui-rich 原生块渲染与 `dispatch_command` 用户门控可编辑；文本转换真实写回 `NodeContent` 并落盘；对象/代码框属性对话框明确走状态提示并登记 M11（KD-T10.6-04），无 `todo!`/`unimplemented!`/假计数。
5. **固定 1280×800 截图对照**：RustCT 帧 `manifest.sha256` 18/18 OK（M8/M9 15 条 + T10 3 条）；原版基准 `oracle-main-1280x800-{zh,en}.png` 在位；`out/` 未入库；脚本可复跑并幂等更新 manifest。
6. **门禁不降级 + 独立复核/写域隔离**：`scripts/check.sh`、`smoke.sh`、`m10_e2e.sh`、`gate.sh M10` 规则未放宽；无 `unsafe`、无新三方依赖、Cargo.toml/lock 零改动；T10.2/T10.3/T10.4/T10.5/T10.6 写域严格隔离（T10.6 仅 ct-ui 8 文件 + 2 文档）；A0 单轮聚焦复核 0 阻断。

## 4. 真实截图与交互证据

- 截图目录：`out/ui-baseline/rustct/`（manifest 18/18 OK）：
  - `T10.1-rich-edit-1280x800-zh.png`（56,214 B，`32540ebc…d876e`）
  - `T10.2-table-edit-1280x800-zh.png`（60,281 B，`f54419b4…d934`）
  - `T10.3-objects-format-1280x800-en.png`（48,158 B，`75c9d917…14b4`）
- 对照基准：`out/ui-baseline/oracle-main-1280x800-en.png`、`oracle-main-1280x800-zh.png` 等 P0.1 原版帧。
- 环境限制（沿用 KD-ENV-04）：Xvfb + gpui-pre-linux 下 XTest 鼠标不产生 XI2 `ButtonPress`，鼠标点击/拖拽/右键/tooltip 记 `NOT VERIFIED`；e2e 的 `click_at` 仅焦点兜底，光标显式用 `ctrl+Home` 定位。

## 5. 已知差异与 AH/北仑待确认事项

`docs/rust/spec/known-diffs.md` §4.15 汇总 M10 非阻断差异（KD-T10.2-01/02、KD-BR-04..09、KD-T10.4-01、KD-T10.5-01、KD-T10.6-01..07、KD-ENV-06），`ui-parity-matrix.md` M10 更新为 **implemented 36 / logic-only 44 / missing 56 / blocked 7（合计 143）**（变更行 6.5/6.6/6.11/6.12/7.2/7.3/8.4/10.1/10.2 → implemented；10.3 → logic-only）。**AH/北仑确认（2026-12-31）**：接受 §4.15 M10 全部非阻断差异并批准 M10 Gate 放行，确认事项见下：

1. 接受 §4.15 M10 全部非阻断差异，重点：文本转换/字符格式按整节点非选区（选区→核心偏移访问器缺 API，KD-T10.6-01）；表格行列移动/删表/重复行无 gpui-rich 原生命令（KD-T10.6-02）；嵌套表不落盘（KD-T10.6-03，非验收路径）；对象/代码框属性对话框、B5 文件选择器归 M11（KD-T10.6-04）；Xvfb 鼠标交互 NOT VERIFIED（KD-T10.6-06）；列表细粒度元信息与字形变体不可逆（KD-T10.2-01/02）；桥保真不可逆项 KD-BR-04..09；预留意图与 `rich_ops.rs` `#![allow(dead_code)]` 豁免（KD-T10.5-01）。
2. 确认 `ui-parity-matrix.md` M10 更新统计（implemented 36 / logic-only 44 / missing 56 / blocked 7，合计 143）。
3. 确认沿用 blocked 分级：终端/PTY、B2 `arboard`、B3 拼写、B4 语法高亮、B5 文件选择器（rfd）、B6 LaTeX 后端、B7 真实 IME、B8 Wayland；M10 未新增三方依赖。
4. 确认共享节点策略：当前实现为「渲染 master、写回 master」自洽，原版只读语义如需区分由 AH 决策（不阻断）。
5. 批准 M10 Gate 放行，授权按 M9 先例执行 `reimpl → RustCT` `--no-ff` 合并、创建 annotated tag `m10`、推送并 `git ls-remote` 复核。

## 6. 未决 / 后续波次

- 选区→核心偏移访问器、属性对话框（表格/代码框/图片/锚点/嵌入文件/LaTeX/链接）、树右键菜单、完整查找对话框、删表/重复行/行列移动所需 gpui-rich 命令或自定义块定位 API、嵌套表投影口径 → M11。
- 真实鼠标交互、tooltip、IME、跨应用剪贴板 → 待可用环境补测/审批。
- i18n 全量、主题视觉、代码框语法高亮/行号（B4）→ M12。
- 建议 M11 前补一条 ct-editor 侧实体事件级表格回归（与 T10.2b 稀疏文档模型级用例互补）。

## 7. 环境与进程清理

- `source scripts/m4-env.sh` + `flock /tmp/ct-cargo.lock` 串行；`/tmp/ct-ui-lib` 符号链接在位；共享 target 只清过 `ct-editor` 旧产物（KD-ENV-06）。
- `m10_e2e.sh` / `smoke.sh` 结束 trap 清理自启 `ct-ui`/`Xvfb :98`；复核无残留 `ct-ui`/`Xvfb`/e2e openbox。
- 工作树在文档收口提交后保持干净；`out/` 未入库；T10.6 worktree `out/worktrees/T10.6` 已合并且不参与后续。

## 8. 门禁与放行记录

- 放行前集成提交 `f3c97225`（T10.6 merge）；T10.2–T10.6（含 T10.2b）已合并 `reimpl`；`status.json` T10.1–T10.6 全 `done`、`last_check.exit=0`、`gates.M10.state=pending / approved_by=null`；`known-diffs.md` §4.15、`ui-parity-matrix.md`、`gate-M10.md`、`verify-T10.6.md` 已入库。
- `bash scripts/gate.sh M10`（文档收口提交后在 clean worktree 运行）：`PASS M10: 6 个任务均 done 且检查通过` / `GATE M10: PASS`（exit 0）。
- **AH 决定（2026-12-31）**：北仑/AH 确认放行 M10 Gate——1）接受 `known-diffs.md` §4.15 全部 M10 非阻断差异（含文本转换/字符格式整节点粒度、无原生命令的行列移动/删表/重复行、嵌套表不落盘、对象/代码框属性对话框与 B5 归 M11、Xvfb 鼠标 NOT VERIFIED、列表细粒度元信息不可逆、KD-ENV-06 等）；2）确认 parity 统计 implemented 36 / logic-only 44 / missing 56 / blocked 7；3）确认沿用 B2/B3/B4/B6/B7/B8、终端 blocked 分级，M10 未新增三方依赖、无 unsafe；4）确认共享节点「渲染 master、写回 master」策略作为 M10 实现口径，原版只读语义差异如需区分留后续单列决策。`status.json` `gates.M10 = passed / approved_by: AH`。
- **发布动作**：放行记录提交 `reimpl`（`docs(m10): record AH approval and release of M10 gate`）后，`reimpl` 以 `--no-ff` 合并入 `RustCT`；在合并提交创建 annotated tag `m10`；推送 `RustCT`、`reimpl`、tag `m10` 并 `git ls-remote` 复核一致；既有 `m6`/`m7`/`m7-release`/`m8`/`m9` 未移动。实际 SHA 见 §8 追加记录与飞书 §52。
- **放行与发布记录（2026-12-31）**：放行记录提交 `reimpl` `577cd36e`（`docs(m10): record AH approval and release of M10 gate`，`status.json gates.M10 = passed / approved_by: AH`）；`reimpl` 以 `--no-ff` 合并入 `RustCT` 生成合并提交 `35426a94`（`Merge reimpl into RustCT for M10 gate`）；在 `35426a94` 创建 annotated tag `m10`（tag 对象 `93c7b250`，指向 `35426a94`）；推送 `reimpl`（`577cd36e`）、`RustCT`（`35426a94`）、`refs/tags/m10`；`git ls-remote origin` 复核 `RustCT=35426a94…`、`reimpl=577cd36e…`、`m10=93c7b250…`，既有 tag `m6=6d58da3d…`、`m7=bc3e417f…`、`m8=d6a05732…`、`m9=1a81fb0f…` 未移动；放行时工作树干净、无残留 `ct-ui`/`Xvfb` 进程。飞书在线计划文档已同步 §51（M10 收口与自动 Gate）与 §52（AH 放行与发布记录）。
