# verify-T8.1 — 独立复核记录（C/AV 只读复核）

- 日期/环境：2026-12-29（+08:00）；Linux x86_64；本轮为**只读静态复核**，未编译、未运行
  cargo test / fmt / clippy / smoke，未修改任何业务代码、worktree 文件、status、既有报告或提交。
- 评审对象：
  - worktree：`/home/user/Doubao/chats/38461984709403650/cherrytree/out/worktrees/T8.1`
  - 分支 `agent/T8.1`，复核 commit `ccd419858d329367fb9c559af17cc456cd305d15`（短 `ccd41985`），
    基线 `9eff7c97`（主仓库当前 HEAD）。
  - diff 命令：`git -C <worktree> diff 9eff7c97..ccd41985`。
- 任务卡：`docs/rust/plan/tasks/T8.1.md`；上游参考（只读）：
  `out/oracle-src/src/ct/ct_main_win.cc:260-316`、`ct_main_win_file.cc:29-102,119,168,331,365,392`。
- 复核口径：计划 §17.1 六条完成标准、§17.4 M8 表；任务卡「禁止 / 边界」节；gate-P0 §3 M8 冻结清单。
  未复跑的命令记 NOT RE-VERIFIED（静态核对），不冒充已执行。

## 1. 结论

**PASS WITH NOTES（通过，附观察项；无阻断项）。**

T8.1 在写域内把 T4.1 占位外壳替换为真实 GPUI 五区域布局，落地 display-free 文档生命周期
状态机与 new/open/save/close 编程入口钩子；菜单/工具栏/独立状态栏组件/命令接线/i18n 按
任务卡边界留给 T8.2–T8.7，未夹带实现；未改其他 crate、依赖、脚本、status、既有报告/spec。
生命周期四态与脏标记/标题前缀/关闭确认语义与上游口径一致；截图哈希、尺寸与报告/manifest
核对一致，截图内容来自真实渲染路径而非静态图。

不阻断本任务交接；但 A0 在 M8 Gate 前必须补跑全量 `cargo test -p ct-ui`（见 §3 观察项 O1），
并评估观察项 O2（生产路径新增一处 `expect`）是否在合入前清零。

## 2. 逐维度复核表

| # | 维度 | 判定 | 证据与说明 |
| --- | --- | --- | --- |
| 1 | 正确性：生命周期四态/迁移与上游一致性 | **PASS** | `lifecycle.rs:31-42` `DocState::{Empty, Opened, Dirty, PendingConfirmation}`；`:133-135` `save_needed` 仅 `Dirty/PendingConfirmation` 为真；`:146-148` `title_prefix` 脏态前缀 `"*"`，对齐上游 `window_title_update`（`ct_main_win_file.cc:29-102`：`saveNeeded` 为真时标题前加 `*`）。上游 `get_file_save_needed`（`ct_main_win_file.cc:168-171`）= `_fileSaveNeeded or buffer modified`；本任务脏态由 `mark_modified` 钩子驱动（编辑桥归 M9，报告 §8/§10 已如实登记），语义映射成立。`record_saved` 清脏并保留路径（`:168-176`）；`request_close` 干净/空文档直接放行、脏态进入 `PendingConfirmation`（`:183-192`）；`resolve_close` 取消回退 `Dirty`、保存/丢弃关闭回到 `Empty`（`:205-220`）；`CloseDecision::{SaveAndClose, DiscardAndClose, Cancel}` 对应上游 Yes/No/Cancel（`ct_main_win_file.cc:331-363`）。 |
| 1a | 正确性：new/open/save/close 是否真实复用 ct-storage，无假处理器 | **PASS** | `app.rs:722-744` `load_document` 复用 `ct_storage::multifile::load_multifile` / `ctb::load_ctb` / `ctd::load_ctd`；`:748-761` `persist_document` 复用 `save_multifile` / `save_ctb` / `save_ctd`；后端函数均在位（`crates/ct-storage/src/ctb/write.rs:77`、`ctd/write.rs:128`、`multifile/write.rs:120` 等）。未触碰格式层/schema/fixtures。入口钩子：`new_document`（`app.rs:359-365`）、`open_document`（`:373-401`）、`save_document`（`:408-423`）、`request_close`（`:429-439`）、`resolve_close`（`:443-456`）。 |
| 1b | 正确性：脏文档再打开 / 无路径保存等边界 | **PASS（带观察项 O3）** | `open_document` 在 `save_needed()` 时先推警告消息并 `Err` 返回（`app.rs:374-382`），不静默丢弃旧文档；`save_document` 无文档/无持久路径分别返回明确 `Err`（`:409-414`），不臆造路径；关闭脏文档只进入待确认态、不造假对话框。边界文案标注 M11，未误导。观察项：`resolve_close(SaveAndClose)` 自身不执行保存（`lifecycle.rs:196-199` 注释明确调用方负责先存），当前 `ShellApp::resolve_close` 释放文档前未调 `save_document`；该缺口随 M11 弹窗/T8.6 命令接线收口。 |
| 2 | 真实界面：五区域结构是否真实 GPUI | **PASS** | `app.rs:637-715` render 纵向 vbox 顺序：菜单槽位 → 工具栏槽位 → 主体行（树列 + 编辑列）→ 状态栏，与上游 `_vboxMain` 打包顺序（`ct_main_win.cc:260-316`）一致。树列挂 T4.2 `TreeView` 实体（`:655-657`），编辑列挂 T4.3 `ReadonlyPane` 实体（`:662-665`）；状态栏沿用 T4.4 投影（`:669-695`）。基线 `9eff7c97` 的 `Self::placeholder(...)` 文案面板（菜单/工具栏/树/编辑四处占位文本）连同 `placeholder` 辅助方法（基线 `app.rs:431`）已整体移除；当前 render 无占位文案、无假数据。 |
| 2a | 真实界面：槽位空区域是否渲染 placeholder 文案/假数据 | **PASS** | 菜单/工具栏槽位为 `div().flex().flex_row().w_full()` 空容器（`app.rs:639-650`），无文本/子元素；`ViewSlots` 菜单/工具栏保持 `Slot::Reserved`（`app.rs:303-305`），树/编辑/状态栏随文档挂入置 `Attached`（`:293-302`）。无静态图片冒充控件。 |
| 2b | 截图：与报告/哈希一致、是否真实 | **PASS（带观察项 O4）** | 三帧截图均在主仓库 `out/ui-baseline/rustct/`（被 `.gitignore` 覆盖，不入库）：`file(1)` 确认三帧均 `1280 x 800`；`sha256sum` 实测与 `manifest.sha256`、报告 §7 一致（见 §5）。EN 帧可见真实树侧栏（节点 b/d/e 与选中高亮）、编辑区正文、底部真实状态栏；空启动帧状态栏文本 `No document loaded`，与 `app.rs:268-273` `statusbar_text()` 一致。`cmp` 证实 EN 与 zh 帧字节完全相同。观察项：zh 帧并非独立 locale 证据（外壳标签/i18n 归 T8.7）；EN 帧状态栏标记 `书签` 为 T4.4 既有硬编码中文，非本任务引入。 |
| 3 | 架构/写域：是否遵守 T8.1 写域 | **PASS** | `git diff --name-only 9eff7c97..ccd41985` 仅 8 个文件：`crates/ct-ui/src/{app,lib,lifecycle,shell_state,main}.rs`、`crates/ct-ui/tests/shell.rs`、`docs/rust/plan/handoff/T8.1.md`、`docs/rust/reports/T8.1.md`。未改其他 crate；`Cargo.toml`/`Cargo.lock` diff 行数为 0；`scripts/`、`status.json`、`known-diffs.md`、`decisions.md`、`blockers.md`、既有 Gate 报告、spec、fixtures 均未触碰（grep 复核无命中）。 |
| 3a | 架构/写域：槽位契约是否支撑 T8.2–T8.7，且未提前夹带其实现 | **PASS** | `shell_state.rs:47` 持有 `DocumentLifecycle`，`:97-104` 暴露 `lifecycle()`/`lifecycle_mut()`；`ViewSlots` 五槽位 `Slot::{Empty, Reserved, Attached}` 标记（`shell_state.rs:14-34`）。app.rs 新增符号扫描未见菜单树/工具栏按钮/快捷键绑定/主题/命令注册实现（仅生命周期钩子与槽位标记）；`commands.rs/keys.rs/theme.rs/statusbar.rs/tree/` 等只读引用文件均不在改动清单。 |
| 4 | 安全性/健壮性：unsafe / no_mangle / forbid | **PASS** | 改动文件内无 `unsafe`、无 `#[no_mangle]`；`main.rs:17`、`lib.rs:22`、`tests/shell.rs:7` `#![forbid(unsafe_code)]` 保留；`shell_state.rs`/`lifecycle.rs`/`app.rs` 未解除 crate 级 forbid（crate root `lib.rs:22` 生效）。 |
| 4a | 安全性/健壮性：生产路径 panic/unwrap/expect | **风险（非阻断，观察项 O2）** | 改动文件内无 `panic!`；`unwrap_or`/`unwrap_or_else`/`unwrap_or_default` 为安全兜底。两处 `.expect(...)` 位于 `app.rs:162`（`new` 构造器，基线 `9eff7c97` 既有模式平移）与 `app.rs:327`（`attach_document` 运行期打开路径，本任务新增）。二者入参 `initial` 来自 `document.tree.preorder().into_iter().next()`，`ReadonlyPane::new` 仅在节点 id 不存在时返回 `None`（`ct-editor/src/render/pane.rs:31-47`、`render/builder.rs:29`），当前不变量下不会触发；但任务卡禁止生产路径 `expect`，新增一处属偏离，报告 §11 已如实披露并登记遗留观察项。路径/错误处理：加载/保存均走 `Result<_, String>`，缺失文档不 panic；`select_node` 对缺失 id 记警告并保留旧快照（`app.rs:460-471`）。无凭据/路径密钥落代码。 |
| 5 | 测试证据：lib / shell / fmt / clippy / smoke 声明与 diff 是否相符 | **PASS（静态核对；运行结果 NOT RE-VERIFIED）** | 静态计数：`ct-ui/src/` 内 `#[test]` 共 122（基线 110 + `lifecycle.rs` 12），与报告「122 passed 含 12 lifecycle」一致；`tests/shell.rs` 共 8（基线 5 + 3 个生命周期用例），与报告「8 passed」一致；`shell.rs` diff 无删除行（纯增量，既有断言无回退）。其余集成套件计数与报告 §6 列举一致：`shell_wiring` 5、`statusbar_navigation` 11、`terminal_panel` 5、`tree_model` 8、`tree_perf` 1。fmt/clippy/smoke 本轮未复跑；报告 §6 自述全量 `cargo test -p ct-ui` 未在最终重构后复跑（见 O1）。 |
| 5a | 测试证据：全量 `cargo test -p ct-ui` 未复跑是否诚实、是否阻断 | **PASS（非阻断，条件见 O1）** | 报告 §6 如实记录未复跑范围、上一轮全量绿的套件与本轮改动不触及 display-free 模型的理由；任务卡 §验收命令 注明「开发期只跑目标 crate，全量 check.sh 由 A0 最终一次」，与既有 T7.1/P0 复核口径一致。本轮不构成伪造 PASS；但 M8 Gate 前 A0 必须补跑全量 `cargo test -p ct-ui --offline --locked` 并留日志。 |
| 6 | 六条完成标准在 T8.1 的适用性 | **PASS（边界成立）** | 标准 1（真实界面可见）：树/编辑区/状态栏为真实视图实体，菜单/工具栏为空保留区域而非占位面板；标准 2（端到端可操作）：T8.1 只交付编程钩子，菜单/工具栏/快捷键/对话框操作归 T8.2–T8.7/M11，报告 §10 逐项标 `blocked` 并指向上游任务；标准 3（资产一致）：本任务不消费菜单/工具栏/主题/i18n 资产，未在矩阵中记 `implemented`；标准 4（固定尺寸截图对照）：1280×800 三帧 + manifest 在位；标准 5（门禁不降级）：未放宽阈值/删断言/跳失败测试；标准 6（禁止 placeholder 进 Gate）：未把空槽位/逻辑钩子表述为界面完成。T8.1 可作为 T8.2–T8.7 并行挂入与后续 M8 Gate 的前置，前提是 O1 全量测试与 O2 观察项闭环。 |

## 3. 阻断项

无阻断项（BLOCKER = 0）。

## 4. 非阻断观察项（Non-blocking observations）

- **O1 — 全量 ct-ui 测试未在最终重构后复跑（须 A0 收口）。**
  现状：最终 `match → Option::map` 等价改写后仅复跑 `--lib` 与 `--test shell`；其余集成套件
  （含报告 §6 未枚举的 `find_dialog` 6、`i18n` 14、`import_export` 12、`multi_node` 23）
  沿用上一轮全量绿结果。
  建议：M8 Gate 前由 A0 执行
  `source scripts/m4-env.sh && cargo test -p ct-ui --offline --locked`，留退出码与日志；
  若任一 display-free 套件回归，按根因回到本任务分支处理。报告 §6 枚举清单建议补齐这四个套件名。

- **O2 — 生产路径新增一处 `expect`（`app.rs:327`）。**
  现状：`attach_document` 中 `ReadonlyPane::new(...).expect("initial node exists in document")`；
  不变量（`preorder()` 首节点必在树内）当前成立，`ReadonlyPane::new` 仅节点缺失时返回 `None`。
  任务卡「生产路径不得 panic/unwrap/expect」为硬约束，严格口径下这是一处偏离。
  建议（最小修复，可在 M9 编辑桥落地时一并做）：视 gpui `cx.new` API 约束，将构造路径改为
  `Option` 兜底（节点缺失时留空编辑列并记警告，与 `select_node` 既有容错口径一致），消除
  `expect`；`app.rs:162` 基线既有那处同批评估。若 Gate 策略要求合入前生产路径零 `expect`，
  则此项提升为阻断、由 B 分支先修复再交 C 复核。

- **O3 — `SaveAndClose` 钩子未自带保存动作。**
  现状：`lifecycle.rs:196-199` 注释要求调用方在 `SaveAndClose` 前先保存；`ShellApp::resolve_close`
  释放文档前未调 `save_document`。当前无可编辑视图与保存对话框（M11），路径不可达，不构成
  运行期缺陷；T8.6 接线命令/M11 弹窗收口时需闭环：Yes → 先 `save_document` 成功再释放，
  保存失败不得关闭。建议在 M11/T8.6 任务卡或 known-diffs 登记该钩子契约。

- **O4 — zh 截图与 EN 帧字节相同，非独立 locale 证据；状态栏标记为既有硬编码中文。**
  `cmp` 证实 `T8.1-main-1280x800-zh.png` 与 EN 帧一致；报告 §7 已说明外壳标签本轮不随 locale
  变化。i18n 接入归 T8.7；EN 帧底部 `书签` 标记来自 T4.4 既有 `statusbar_markers`
  （`app.rs:611-619`，基线 `9eff7c97` 已存在），非本任务引入，T8.7 统一走 i18n 目录。

- **O5 — 加载器双份实现（DRY）。**
  `main.rs:42-64`（启动期）与 `app.rs:722-744`（运行期 `open_document`）各有一份近同构的
  `load_document` 扩展判定。建议后续抽一个 display-free 共享辅助函数，避免扩展名/错误口径漂移；
  不影响本轮正确性，不阻断。

## 5. 证据清单

### 5.1 代码与文档（worktree `ccd41985`）

| 项 | 位置 |
| --- | --- |
| 生命周期四态 / 迁移 / 前缀 / 决策枚举 | `crates/ct-ui/src/lifecycle.rs:31-65, 86-229`；12 个 headless 单测 `:236-361` |
| ShellState 生命周期字段与访问器 | `crates/ct-ui/src/shell_state.rs:11, 47, 52-67, 97-104` |
| 主窗 render 五区域 / 槽位挂载 | `crates/ct-ui/src/app.rs:293-306, 637-715` |
| 文档挂载 / 释放 / 入口钩子 | `crates/ct-ui/src/app.rs:309-353, 359-401, 408-456` |
| 存储后端复用（加载/保存） | `crates/ct-ui/src/app.rs:722-761`；`crates/ct-ui/src/main.rs:42-64, 81-115` |
| 模块导出 | `crates/ct-ui/src/lib.rs:34`（`pub mod lifecycle`） |
| shell 级生命周期断言 | `crates/ct-ui/tests/shell.rs:107-115, 117-157, 159-169` |
| 任务卡 / 交接 / 实现报告 | `docs/rust/plan/tasks/T8.1.md`、`docs/rust/plan/handoff/T8.1.md`、`docs/rust/reports/T8.1.md` |

### 5.2 上游对照（只读快照 `out/oracle-src/`）

| 口径 | 位置 |
| --- | --- |
| 主窗 vbox 区域顺序（menubar → toolbar → paned(tree+editor) → statusbar） | `src/ct/ct_main_win.cc:260-316` |
| 标题脏前缀 `"*"` 与标题派生 | `src/ct/ct_main_win_file.cc:29-102` |
| 脏标记派生 `get_file_save_needed` | `src/ct/ct_main_win_file.cc:168-171` |
| 缓冲区 modified 置脏流程 | `src/ct/ct_main_win_file.cc:119-167` |
| 关闭询问 Yes/No/Cancel | `src/ct/ct_main_win_file.cc:331-363` |
| 保存 / 无路径守卫 / 另存为 | `src/ct/ct_main_win_file.cc:365-391, 392` |

### 5.3 截图与哈希（主仓库 `out/ui-baseline/rustct/`，不入库）

| 文件 | 尺寸 | SHA-256（实测 `sha256sum`） | manifest/报告核对 |
| --- | --- | --- | --- |
| `T8.1-main-1280x800-en.png` | 1280×800 | `234ded34a3b98d4998a4ec52b9264ac707310df2684574bc71c5c1fe293910ef` | 与 `manifest.sha256`、报告 §7 一致 |
| `T8.1-main-1280x800-zh.png` | 1280×800 | `234ded34a3b98d4998a4ec52b9264ac707310df2684574bc71c5c1fe293910ef` | 与 manifest、报告 §7 一致；`cmp` 与 EN 帧字节相同 |
| `T8.1-main-1280x800-empty.png` | 1280×800 | `cdd87b22f0f25a7b098edf378d466993644e887df7a839d06f99d37c0818af92` | 与 manifest、报告 §7 一致 |

### 5.4 本轮执行的核对命令

```bash
git -C <worktree> rev-parse HEAD            # ccd419858d329367fb9c559af17cc456cd305d15
git -C <worktree> diff --name-only 9eff7c97..ccd41985
git -C <worktree> diff --stat 9eff7c97..ccd41985
git -C <worktree> grep -nE 'unsafe|no_mangle|panic!' <改动文件>
grep -rc '#\[test\]' crates/ct-ui/src/ crates/ct-ui/tests/
sha256sum out/ui-baseline/rustct/*.png
file out/ui-baseline/rustct/*.png
cmp out/ui-baseline/rustct/T8.1-main-1280x800-en.png \
    out/ui-baseline/rustct/T8.1-main-1280x800-zh.png
git -C <worktree> status --short           # 空（worktree 干净，无未提交改动）
```

### 5.5 未复跑/未验证项（NOT RE-VERIFIED）

- `cargo test -p ct-ui --lib`、`--test shell`、全量 `cargo test -p ct-ui`、`cargo fmt --check`、
  `cargo clippy -D warnings`、`smoke.sh`：本轮未执行，结论基于静态代码/计数与报告自述；
  计数与报告声明一致（§2 维度 5）。
- 真实 GUI 视觉走查：本轮仅静态读取三帧截图与 render 代码；未在 Xvfb 下重新启动窗口对照。
- 上游 oracle 主窗并排像素级视觉比对：未执行；布局顺序与区域存在性已对照源码与截图核对。
