# Gate M4 记录（GPUI 外壳与只读浏览）— 自动判定 PASS

- 时间/触发：2026-12-27（UTC+8）；T4.1、T4.2、T4.3、T4.4 全部完成并通过独立 C/AV 审查，已合入 `reimpl`。
- 自动判定：`bash scripts/gate.sh M4` → `PASS M4: 4 个任务均 done 且检查通过` / `GATE M4: PASS`（exit 0）。
- 放行状态：**M4 Gate 自动判定通过**；`gates.M4` 保持 `pending / approved_by: null`，待 AH/北仑人工确认「只读渲染走查结论」后再合并 `reimpl → RustCT` 并打 annotated tag `m4`。本轮未改 `RustCT`、未打 tag。

## 1. 逐任务验收矩阵

| 任务 | 交付摘要 | 独立 C/AV 结论 | 关键提交 | 报告 |
| --- | --- | --- | --- | --- |
| T4.1 `ct-ui` 外壳 | 窗口/菜单命令表（153 条）/快捷键 83 条/12 套内嵌主题 XML/配置回退/ViewSlots；无 unsafe、无运行期 `/home`/`out/` 依赖 | 初审 CONDITIONAL PASS（MAJOR：命名色死分支）→ 修复 `ac986403` → 复审 **PASS with minors** | `55729591`/`221b9e6a`；合并 `644d32a6`；lock `63fd8a4e`；修复 `ac986403` | `reports/T4.1.md`；C 报告 `/tmp/ct-t41-c-review.md` |
| T4.2 树侧栏 | 只读 `Arc<Document>` 投影、可见行前序遍历、四概念选择（Ctrl/Shift/锚点）、四分支主图标+八组合辅助图标、DnD 语义与四类拒绝、`uniform_list` 虚拟列表、万节点 14 ms、372 个 SVG 资产 | **PASS with minors**；MAJOR（共享 master 选中去重缺失）已修复 `8e7dceec` 并补双序单测 | `f38bca6c`/`4a46fdb9`；合并 `8d2c06fd`；lock `57afdb4f`；去重 `8e7dceec` | `reports/T4.2.md`；C 报告 `/tmp/ct-t42-c-review.md` |
| T4.3 只读渲染 | core→纯 Rust render model→gpui-rich Document；粗斜下划线/色/标题/缩进/对齐、代码框等宽、重轻表格网格、PNG data URI+IHDR、Anchor/LaTeX/EmbFile 占位、链接事件上报、viewer 只读策略 | 初审条件通过（MAJOR：图片自身 link 被丢弃）→ 修复 `952a6053` → 复审 **PASS with minors** | `0cc64782`/`7efa2f38`；合并 `3166564a`；lock `3432d8b8`；修复 `952a6053` | `reports/T4.3.md`；C 报告 `/tmp/ct-t43-c-review.md` |
| T4.4 状态栏/书签/导航/只读 + 外壳接线 | 状态栏字段顺序/条件跳过/分隔符、只读/书签/ghost 同源标记、书签幂等与菜单、五类链接解析/分发、只读门控；`ShellApp` 真实挂载 TreeView+ReadonlyPane、`CT_UI_DOCUMENT` 加载 `.ctb/.ctd/目录`、选择联动状态栏/正文/只读标记、Link 回调分发；smoke 超时+进程组清理 | 单轮聚焦独立终审 **PASS with minors**，无 BLOCKER/MAJOR（`/tmp/ct-t44-c-review.md`） | `0f12b44a`/`02b4ea46`；合并 `202b5230`/lock `879aea01`；接线 `d153146f`/`1a06b755`/merge `da7c7f7d`/lock `9d554703`；smoke 加固 `e83d167d` | `reports/T4.4.md`、`reports/T4.4-integration.md`；C 报告 `/tmp/ct-t44-c-review.md` |

## 2. 最终完整 AV 实测（共享 target、统一 `scripts/m4-env.sh`、离线 locked）

环境：`CARGO_TARGET_DIR=spikes/gpui_linux/target`，`RUSTFLAGS="-L /tmp/ct-ui-lib"`，`CARGO_BUILD_JOBS=1`，`CARGO_NET_OFFLINE=true`。

| # | 命令 | exit | 实测结果 |
| --- | --- | --- | --- |
| 1 | `bash scripts/check.sh`（最终独立 AV 一次完整必跑） | 0 | 耗时 1625 s；依赖守卫 OK、unsafe 守卫 OK、fmt clean、clippy `-D warnings` clean、workspace 测试 **631 passed / 0 failed**；目标 crate 分项 ct-ui 100、ct-editor 19 |
| 2 | `CT_UI_X_DISPLAY=:94 CT_UI_SMOKE_SECONDS=3 CT_UI_SMOKE_SCREENSHOT=/tmp/ct-m4-av.png bash crates/ct-ui/scripts/smoke.sh crates/ct-testkit/fixtures/test_документ.ctd` | 0 | 存活 3 s、无 panic、应用日志空；截图 1280×900（sha256 `62ed0327…4855d6`）可见树侧栏初始选中高亮、正文 `ciao plain`/`йцукенгшщз`、状态栏节点信息与标记；`ps` 无 `ct-ui`/`Xvfb`/cargo 残留 |
| 3 | `bash scripts/gate.sh M4`（提交后 clean worktree） | 0 | `PASS M4: 4 个任务均 done 且检查通过`；`GATE M4: PASS` |

## 3. 关键缺陷与闭环

- **T4.1 命名色死分支（MAJOR）**：`Color::parse` 对非 `#` 前缀提前返回 `None` 导致 `named_color` 不可达；`ac986403` 改为 `#` 走 hex、否则命名色，补 `white`/`sky_blue` 断言并将集成断言改为 `assert_ne!`；复审确认闭环。
- **T4.2 共享 master 选中去重（MAJOR）**：`8e7dceec` 在 `model::data_holder` 折叠解析后的 master，`selected_nodes_dedup` 按可见行前序首条保留，`roots()` 同步去重，补双序单测；复审确认闭环。
- **T4.3 图片链接丢失（MAJOR）**：`object_link_style` 对非空 link 解析 `LinkTarget` 挂 href 与四类链接色，ImagePng 走该样式，补单测；复审确认闭环。
- **T4.4 外壳真实接线**：独立接线提交 `d153146f` 把 TreeView/ReadonlyPane 挂入 ShellApp、`CT_UI_DOCUMENT` 三类型加载、选择→正文/状态栏/标记联动、Link 分发与 `UiMessage`；`.h_full()` 修复树行零高度；Xvfb 截图验证真实可见。
- **进程/构建卫生**：新增 `scripts/m4-env.sh` 统一所有 worker 的 target/RUSTFLAGS/jobs/offline，避免指纹反复失效与全量重编；清理 ppid=1 的孤儿 `ct-ui` 与 `Xvfb :96`；`crates/ct-ui/scripts/smoke.sh` 强制 `timeout --kill-after` 与独立进程组 TERM/KILL + trap，支持 `CT_UI_DOCUMENT` 与截图，验证后零残留。

## 4. 已知差异复核（`docs/rust/spec/known-diffs.md` §4.9）

- 已登记：KD-UI-01/02（T4.1 minors：Other 分类/ActionContext/fallback/命名色子集等）；KD-TREE-01（树展开/拖拽/修饰键/缓存/tooltip/树线/明暗变体/图标回落等）；KD-RO-01..12 + KD-RO-C（代码框高亮/行号、LaTeX/嵌入文件占位、invisible、48 位色、表格近似、scroll_to_anchor 等）；KD-NAV-01..03（外部 opener 只记录 argv、anchor 滚动未接、书签/只读写盘留 M5、书签管理对话框/进度条/最近访问/from_wheel/词法/UTC 时间、实体级 headless 测试受 gpui-fast 离线缓存阻塞以 Xvfb 冒烟代偿、menu/toolbar 仍占位）；KD-ENV-01（xkbcommon-x11 开发链接缺失与镜像安装 dev 包）。
- 均非阻断 M4 Gate；按北仑提速规则登记不返工。AV 9 项 MINOR（一处不可达 `expect`、子视图闭包强引用可能成环、`roots()` 顺序基准、i18n 硬编码、shell_split 简化、文档口径等）已记录并随 known-diffs/后续任务跟进。

## 5. 自动 Gate 结果与结论

- `bash scripts/gate.sh M4`（最终提交后 clean worktree）：**PASS**，4 个任务 state=done、无 blocker、报告文件存在、last_check.exit=0；`blockers.md` 无 open blocker；`known-diffs.md`/`acceptance.md` 存在；无跟踪 `out/`、无 >1MB 入库文件（fixtures 白名单除外）。
- **结论：M4 Gate 自动判定通过。待 AH/北仑人工确认只读渲染走查后，由 A0 合并 `reimpl → RustCT`、打 annotated tag `m4` 并推送；在此之前不合并 `RustCT`、不打 tag。**

## 6. AH/北仑人工确认与发布

- AH/北仑确认：接受 `docs/rust/spec/known-diffs.md` §4.9 全部非阻断差异及 T4.4 外壳接线后的只读渲染走查结论，批准 M4 Gate 放行与发布存档。
- `status.json`：`gates.M4 = passed / approved_by: AH`。
- 发布动作：`reimpl` 合并入 `RustCT`（`--no-ff`），在合并提交创建 annotated tag `m4`；推送 `RustCT`、`m4`、`reimpl` 并 `git ls-remote` 复核一致。

