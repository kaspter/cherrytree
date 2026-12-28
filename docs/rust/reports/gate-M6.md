# Gate M6 记录（全量功能对齐与打包）— 自动判定 PASS（待 AH/北仑确认）

- 时间/触发：2026-12-28（UTC+8）；T6.1–T6.7 全部完成，单轮聚焦 C/AV 审查（全部 PASS with minors，无阻断项）与最终完整 AV 通过，已合入 `reimpl`。
- 自动判定：`bash scripts/gate.sh M6` → `PASS M6: 7 个任务均 done 且检查通过` / `GATE M6: PASS`（exit 0；最终 clean worktree 复核）。
- 放行状态：**已获 AH/北仑人工确认放行**；`status.json` `gates.M6 = passed / approved_by: AH`。发布动作：`reimpl` 以 `--no-ff` 合并入 `RustCT`，在合并提交创建 annotated tag `m6`，推送 `reimpl`、`RustCT`、`m6` 并 `git ls-remote` 复核一致。

## 1. 逐任务验收矩阵

| 任务 | 交付摘要 | 独立 C/AV 结论 | 关键提交 | 报告 |
| --- | --- | --- | --- | --- |
| T6.1 首选项对话框全部页面（3 AU） | 12 页/89 描述符纯逻辑层 `ct-ui::prefs`（value/registry/model/controller），覆盖 config-keys 对话框暴露键，默认容错、校验、delta/commit、RestartFlags、4 条依赖门；P-01..P-14 | **PASS with minors**，0 BLOCKER/MAJOR，C-1..C-10 MINOR | `c3ec6ed4`/`39646ef1`；merge `079cc168` | `reports/T6.1.md`；C `/tmp/ct-t61-c-review.md` |
| T6.2 导入导出对话框接入（2 AU） | `ct-ui::import_export` 控制器：12 导入格式 + 3 导出格式命令映射、三作用域、选项透传、错误矩阵；A0 接入内部 path 依赖 ct-import/ct-export；E-01..E-12 | **PASS with minors**，0 BLOCKER/MAJOR；KD-IMPEXP-01（TXT 节点作用域静默整树）登记跟进 | `6d5e16bd`/`81c6d104`；merge `72323dc9` | `reports/T6.2.md`；C `/tmp/ct-t62-c-review.md` |
| T6.3 命令面板与代码执行状态机（2 AU） | `ct-ui::{state_machine,command_palette}`：七类 WidgetState/NodeState、访问列表/indicator/换行/去重/上限/回写、S-01..S-13；注册表派生/归一化/六级评分/排序/事件与执行器边界、P-01..P-12 | **PASS with minors**，0 BLOCKER/MAJOR；KD-SM-01/02、KD-PAL-01 登记 | `7b522d7a`/`46d77715`；merge `58bc11cb` | `reports/T6.3.md`；C `/tmp/ct-t63-c-review.md` |
| T6.4 终端面板 VTE 等价能力（2 AU） | 按 D3 降级：`ct-ui::terminal_panel` 纯逻辑占位（配置快照/可见性/标题/提示/`NotSupported`），不接 PTY、不 spawn；决策记录 `spikes/terminal-panel.md`；5 用例 | **PASS with minors**，0 BLOCKER/MAJOR；KD-TERM-01 登记 | `ad232588`；merge `cc46ba13` | `spikes/terminal-panel.md`；`reports/T6.4.md`；C `/tmp/ct-t64-c-review.md` |
| T6.5 国际化（2 AU） | 离线否决不可得 gettext-rs，采用纯 Rust `.po` 解析器 + `include_str!` 内嵌 `zh_CN.po` 与英文回退；`ct-ui::i18n`（Locale/Catalog/I18n/tr/tr_fmt）；状态栏 localized 链路；I-01..I-13 | **PASS with minors**，0 BLOCKER；latent MAJOR `pending_fuzzy` 复位缺口登记 KD-I18N-03（zh_CN 当前 0 fuzzy，不影响发布） | `485d80ab`/`ed897a94`；merge `0ec09ccb` | `spikes/i18n-gettext.md`；`reports/T6.5.md`；C `/tmp/ct-t65-c-review.md` |
| T6.6 性能基准（3 AU） | 零三方依赖 `bench/`（`ct-bench`，已入 workspace）：四场景七用例，预热 1/N=11（smoke N=3），中位/RSS VmHWM，PASS/FAIL/N/A 判据；formal 报告与 9 自测 | **PASS with minors**，0 BLOCKER/MAJOR；KD-PERF-01/02：oracle 缺 GTK 运行库且无 headless CLI，基线/比率如实 N/A（未伪造 PASS/FAIL） | `4e0458ea`；merge `647080b3` | `reports/perf-report.md`；`reports/T6.6.md`；C `/tmp/ct-t66-c-review.md` |
| T6.7 Linux 打包（2 AU） | `packaging/` 手工 `.deb` 组包（dpkg-deb；ldd 实测 Depends；desktop/icon/copyright/postinst/README）；debug 二进制 deb 产物与 Xvfb 冒烟；干净容器阻塞如实记录 | **PASS with minors**，0 BLOCKER/MAJOR；KD-PKG-01（debug 降级、干净容器阻塞）、KD-PKG-02 登记 | `ede4c4e8`；merge `dd480bc5` | `reports/delivery.md`；`reports/T6.7.md`；C `/tmp/ct-t67-c-review.md` |

## 2. A 阶段规格冻结与共享接线

- 3 个长驻 worker 并行产出 7 份规格/任务卡/handoff 并合入：`prefs-dialog.md`、`import-export-dialogs.md`、`command-palette-state-machine.md`、`terminal-panel.md`、`i18n.md` + `i18n-gettext.md`、`performance-bench.md`、`linux-packaging.md`；分支 `agent/M6-spec-w1/w2/w3`，merge `ce847bf5`/`e12c53f4`/`f62d2cbf`。
- A0 共享接线 `16a05423`：`ct-ui` 新增首方内部 path 依赖 `ct-import`/`ct-export`；`bench/`（`ct-bench`）加入 root `[workspace.members]`；无新三方依赖、无 unsafe。
- 离线准入结论：`gettext-rs 0.9.0`、`vt100 0.18.1`、`portable-pty 0.9.0`、`criterion 0.8.2` 在 registry 源码/缓存/lock 均不可得，按规格走纯 Rust/零依赖/降级方案，未修改离线依赖边界。

## 3. 最终完整 AV 实测（`reimpl @ 6b7796c6`，共享 target、统一 `scripts/m4-env.sh`、离线 locked）

环境：`CARGO_TARGET_DIR=spikes/gpui_linux/target`，`RUSTFLAGS="-L /tmp/ct-ui-lib"`，`CARGO_BUILD_JOBS=1`，`CARGO_NET_OFFLINE=true`。

| # | 命令 | exit | 实测结果 |
| --- | --- | --- | --- |
| 1 | `bash scripts/check.sh`（最终独立 AV 一次完整必跑） | 0 | 依赖守卫 OK、unsafe 守卫 OK、fmt clean、clippy `-D warnings` exit 0、`cargo test --workspace` **964 passed / 0 failed / 0 ignored（65 test targets）**；日志 `/tmp/ct-m6-check.log` |
| 2 | `cargo test -p ct-export --lib --offline --locked`（最终 AV 修复定向复跑） | 0 | **69 passed / 0 failed**；oracle 字节比对在缺运行库环境按不可用跳过 |
| 3 | `cargo test -p ct-bench --offline --locked` / `--smoke` / `--all` | 0 | 9 passed；smoke 7 场景 exit 0；formal 7 场景 N=11，基线 N/A 如实记录（见 KD-PERF-01） |
| 4 | `bash scripts/gate.sh M6`（提交后 clean worktree） | 0 | `PASS M6: 7 个任务均 done 且检查通过`；`GATE M6: PASS` |

> 说明：
> - 首次最终 AV 在 `ct-export` 的 `oracle_byte_comparison_when_available` 失败：oracle 二进制存在但缺 13 个 GTK3/gtkmm 运行库（exit 127），测试仅检查可执行位即运行。A0 以最小测试修复 `6b7796c6` 在 `oracle_binary()` 用 `ldd` 预检运行库，缺库按不可用跳过（不放松产品导出断言；定向 69 passed），重跑完整 `check.sh` 全绿。
> - clippy/测试编译出现既有 manifest `unused dependency` 警告（`ct-cli` 的 ct-import/ct-search，ct-format/rusqlite/sha2 等），非 M6 引入、未触发 `-D warnings` 失败；未在本波次扩大清理范围。
> - `check.sh` 未执行 Xvfb GUI 走查（M6 以纯逻辑/控制器、bench、打包脚本为主；T6.7 已按 spec 用 `timeout`+进程组清理做 headless 启动冒烟并确认无残留）。

## 4. 关键缺陷与处理

- **T6.4/T6.2/T6.1/T6.5/T6.6/T6.7**：独立 C 审查均 **PASS with minors**，无 BLOCKER、无必须返工 MAJOR；所有 MINOR/OBS/KD 已登记 `known-diffs.md` §4.11，不返工（按北仑提速规则）。
- **T6.5 C latent MAJOR**：`parse_po` fuzzy 条目后普通条目误丢（`pending_fuzzy` 未复位）；内嵌 `zh_CN.po` 0 fuzzy，不阻塞发布；KD-I18N-03 要求 po 刷新/多 catalog 前修复并补回归。
- **T6.2 C MAJOR 观察项**：TXT 导出节点作用域静默整树回退（下层 `TxtExportOptions` 无 roots），KD-IMPEXP-01 登记；后续下层补能力或控制器显式拒绝。
- **T6.6 基线 N/A**：oracle 缺 GTK 运行库且无 headless 打开/保存/搜索路径；未伪造数值或 PASS；作为 Gate 人工确认点。
- **T6.7 打包降级**：release 编译窗口被并行任务占用，交付 deb 为 debug 未 strip（108.28 MiB）；沙箱无 docker/podman，`unshare -U -m chroot` EPERM，干净容器验收记录阻塞；作为 Gate 人工确认点。
- **A0 环境修复**：`/tmp` 清理后重建 `/tmp/ct-ui-lib` 两个 xkbcommon 链接；最终 AV 修复 oracle 可选测试预检 `6b7796c6`。

## 5. 已知差异复核（`docs/rust/spec/known-diffs.md` §4.11）

- 已登记：KD-PREF-01..06、KD-IMPEXP-01..02、KD-SM-01..02、KD-PAL-01、KD-TERM-01、KD-I18N-01..03、KD-PERF-01..02、KD-PKG-01..02、KD-ENV-03/04。
- 所有非阻断 MINOR/OBS/KD 均按规则登记不返工；无未登记差异阻断自动 Gate。

## 6. 自动 Gate 结果与结论

- `bash scripts/gate.sh M6`（最终提交后 clean worktree）：**PASS**，7 个任务 state=done、无 blocker、报告文件存在、last_check.exit=0；`blockers.md` 无 open blocker；`known-diffs.md`/`acceptance.md` 存在；无跟踪 `out/`、无 >1MB 入库文件（fixtures/spikes 白名单除外）。
- **结论：M6 Gate 自动判定通过；已获 AH/北仑人工确认放行，发布动作见 §7。**

## 7. AH/北仑人工确认与发布

- AH/北仑确认：接受 `docs/rust/spec/known-diffs.md` §4.11 全部 M6 非阻断差异；接受性能基线按 N/A 如实记录、D2 ×1.20 阈值不放宽，待 GTK 栈/干净容器就绪后补测；接受当前 debug 未 strip 打包清单，后续安排真实 Debian/release 重打包复验；批准 M6 Gate 放行与发布存档。
- `status.json`：`gates.M6 = passed / approved_by: AH`。
- 发布动作：`reimpl` 以 `--no-ff` 合并入 `RustCT`；在合并提交创建 annotated tag `m6`；推送 `reimpl`、`RustCT`、`m6` 并 `git ls-remote` 复核一致；工作树干净、无遗留 `ct-ui`/`Xvfb`/cargo 进程。
- 飞书在线计划文档同步最新 revision（链接见发布汇报）。
