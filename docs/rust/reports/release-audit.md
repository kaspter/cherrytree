# Release Audit Report — RustCT v0.1.0 Linux GA candidate (T7.1)

- 审计日期：2026-12-28 (+08:00)；分支 `agent/T7.1-impl`；审计基线 B 汇编 `00c97d55`（A0 合并
  `a7a75605`）+ A0 根 LICENSE 提交 `9faf8683` + 第 1 轮修订 `87227a45`（合并 `d2507efa`）；最终 AV 见 `gate-M7.md`
- 规格：`docs/rust/spec/release-audit.md` v1.0；验证记录：`docs/rust/reports/verify-T7.1.md`
- 独立复核：C1 `docs/rust/reports/review-T7.1-C1.md`（PASS with 文档级修订，0 BLOCKER /
  0 MAJOR / 7 MINOR，全部闭环）；C2 `docs/rust/reports/review-T7.1-C2.md`（PASS with minors，
  0 BLOCKER；M-1 根 LICENSE 已由 `9faf8683` 修复；m-1..m-5 已闭环或转 AH）。
- 状态：**已获 AH/北仑 2026-12-28 签字放行；`status.json` `gates.M7 = passed / approved_by: AH`。**
  发布动作（`reimpl → RustCT` `--no-ff` 合并、annotated tag `m7`、推送与 `ls-remote` 复核）由 A0 按 §7.3 授权执行，发布提交链与远端复核结果见飞书在线计划文档 §39 及发布汇报。

## 1. Version and scope

| 项 | 值 |
| --- | --- |
| 版本 | workspace `version = 0.1.0`（`Cargo.toml` `[workspace.package]`） |
| GA 目标平台 | Linux x86_64（X11 首选；Wayland 结论见 `spikes/gpui-linux.md`，D2） |
| 范围外 | Windows、macOS、Android 本期不交付（D3）；上游 GTK3 CherryTree 仅作规格/oracle 参照 |
| 许可 | GPL-3.0-or-later（workspace package.license；根 `LICENSE` GPL-3.0 全文，A0 `9faf8683`；deb copyright 登记上游版权人，Rust 作者署名待 AH 补登） |
| 构建形态 | dev/unoptimized 调试符号构建产物（release 复用待补，KD-PERF-02/KD-PKG-01） |

## 2. Delivered capabilities（按里程碑）

| 里程碑 | 任务 | 交付摘要 | Gate 证据 |
| --- | --- | --- | --- |
| M0 | T0.1–T0.5 | 重实现计划/契约冻结、gpui 环境 spike、ct-testkit 基线与 fixture 快照链路 | `gate-M0.md`（AH 批准） |
| M1 | T1.1–T1.7 | 核心文档模型、`.ctb`/`.ctd`/`.ctx`/`.ctz`/多文件目录读写、加密容器读取 | `gate-M1.md`（AH 批准） |
| M2 | T2.1–T2.6 | 写路径/写模型、存储规范化、roundtrip 属性 harness、跨切 CTB 归一化修复 | `gate-M2.md`（AH 批准） |
| M3 | T3.1–T3.6 | 内容搜索、TXT/HTML/PDF 导出、12 个导入器、CLI 选项矩阵自检 | `gate-M3.md`（AH 批准） |
| M4 | T4.1–T4.4 | GPUI 外壳/命令表/快捷键/主题、树侧栏只读投影、core→render model 只读渲染、状态栏/书签/导航与外壳接线 | `gate-M4.md`（AH 批准，只读走查截图在案） |
| M5 | T5.1–T5.12 | 编辑器桥、事务撤销重做、文本输入/选区/IME 降级、字符/列表/代码框/表格/对象编辑、剪贴板占位、拼写开关占位、查找替换、多节点编辑 | `gate-M5.md`（AH 批准） |
| M6 | T6.1–T6.7 | 首选项纯逻辑 controller、导入/导出对话框、命令面板/状态机、终端面板占位、纯 Rust `.po` i18n、bench（复用既有 `serde_json`，未新增三方 crate）、`.deb` 手工组包 | `gate-M6.md`（AH 批准） |
| M7 | T7.1 | 发布审计、验收矩阵复核、许可证合规审计、发布说明与计划归档（本报告） | `gate-M7.md`（自动 PASS + AH 放行） |

## 3. Acceptance matrix summary

逐行命令、退出码与输出摘要见 `verify-T7.1.md` §1/§2。汇总：

| 层级 | 行 | 判定 |
| --- | --- | --- |
| L0 | 完整 `check.sh` | **PASS (direct)** — A0 最终 AV exit 0：964 passed / 0 failed / 0 ignored（65 targets），fmt/clippy/守卫全绿（`gate-M7.md` §3） |
| L0 | unsafe/守卫 | **PASS (direct)** — 依赖守卫与 unsafe 守卫通过，0 unsafe |
| L1 | compare 10 fixtures | **PASS (direct)**，exit 0，0 diff |
| L1 | roundtrip --all | **PASS (direct)**，exit 0，100 property cases；8 exact fixtures + 1 excluded（KD-15），0 failed |
| L1 | oracle 互读 | **NOT VERIFIED**（缺 `export_check.sh`/`export-diff`；主仓库 oracle 二进制缺 13 库 exit 127；干净检出 out/ 不存在） |
| L2 | export-diff 规范化 0 差异 | **NOT VERIFIED**（子命令/脚本缺失；oracle 环境不可用） |
| L2 | 12 导入器 | **PASS (equivalent coverage)**，crate 测试 49 passed / 0 failed；上游语义等价未验证 |
| L2 | CLI selftest | **PASS (direct)**，8/8 passed |
| L2 | 导出 TXT/HTML/PDF | **PASS (equivalent coverage)**，crate 测试 69 passed / 0 failed；上游规范化 0-diff 未验证 |
| L3 | replay --all | **NOT VERIFIED**（无 replay 子命令/harness） |
| L4 | 头less 启动冒烟 | **PASS (direct)**，存活 10s，零残留 |
| L4 | 只读渲染视觉走查 | **ACCEPTED DEV**（M4 截图在案）；本会话视觉走查 NOT VERIFIED |
| L4 | 可编辑交互冒烟 | **NOT VERIFIED**（GPUI 交互装配走查未做，KD-ED-10） |
| D2 | 性能基线 ×1.20 | **NOT VERIFIED（ratio）**；bench 自测 9 passed、smoke 7 场景 N/A |
| 稳定 | 30 分钟长跑 | **NOT VERIFIED**（smoke 上限 60s；无长跑 harness） |

## 4. M6 leftovers and open follow-ups

### 4.1 已登记 known-diff（非阻断，随后续波次/环境补齐）

- 性能基线：KD-PERF-01（oracle 缺 GTK 运行栈，四场景基线/比率 N/A，D2 阈值未放宽）、
  KD-PERF-02（dev profile；RSS 高水位；release 口径复测）。
- 打包：KD-PKG-01（debug 未 strip、干净容器阻塞）、KD-PKG-02（缺 changelog、soname→包名
  手工映射待真机复核、desktop Exec/图标/i18n 资源范围推迟）。
- 功能降级：KD-IMPEXP-01（TXT 节点作用域静默整树回退）、KD-TERM-01（终端面板占位，
  不接 PTY/spawn）、KD-I18N-03（`pending_fuzzy` 复位缺口，内嵌 zh_CN 0 fuzzy，发布不受影响，
  po 刷新/多 catalog 前须修复）、KD-IMPEXP-02、KD-SM-01/02、KD-PAL-01、KD-PREF-01..06、
  KD-I18N-01/02、KD-UI/RO/TREE/NAV/BR/TXN/CB/ED/CLI/TXT/HTML/IM/PDF 各条目。
- 环境项：KD-ENV-01/02/03（xkbcommon 链接 workaround、共享 target 串行锁、`ct-ui` 内部
  path 依赖与 `ct-bench` 成员化）。

### 4.2 本审计 NOT VERIFIED 阻塞事实与后续 owner

| 阻塞项 | 阻塞事实 | 后续 owner |
| --- | --- | --- |
| Oracle 互读 / export-diff | 无 `scripts/oracle/export_check.sh`；`ct-testkit` 无 `export-diff`；主仓库 `out/oracle-src/build/cherrytree` 存在但缺 13 个 GTK3/gtkmm 库 exit 127、无 headless CLI；干净检出 `out/` 不存在，C2 未能独立 `ldd`（沿用 B/KD-PERF-01 记录） | A0/AH：GTK 栈或干净容器就绪后现场重跑 `ldd`+启动确认，补 oracle 通道 |
| Replay 回放 | 无 `replay` 子命令与操作回放 harness | A0：后续波次决定是否补通道 |
| 可编辑交互走查 | GPUI 实体挂载/事件订阅/多选分页交互未做视觉走查（KD-ED-10） | AH 环境预发布走查 |
| 性能基线比率 | oracle 基线不可得，无 S1–S4 比率 | GTK 栈/容器就绪后现场补测（KD-PERF-01） |
| 30 分钟长跑 | 无长跑脚本；smoke 钳制 60s | 专用 harness / 可用会话长跑（A0/AH） |
| 干净容器安装 | 沙箱无 docker/podman，`unshare -U -m chroot` EPERM（KD-PKG-01） | AH 干净环境 `dpkg -i`/release 重打包复验 |

## 5. Known-diff index（指向 `known-diffs.md`，不复制全表）

- §4.1 `ct-search`：KD-S1–S7；§4.2 TXT：KD-TXT-01–05；§4.3 HTML：KD-HTML-01–07；
  §4.4 导入器：KD-IM-01–10；§4.5 CLI：KD-CLI-01–04；§4.7 PDF：KD-PDF-01–08。
- §4.9 M4 外壳/只读：KD-UI-01/02、KD-TREE-01、KD-RO-01..12、KD-RO-C、KD-NAV-01/02/03、KD-ENV-01。
- §4.10 M5 编辑器：KD-BR-01..10、KD-TXN-01、KD-CB-01..05、KD-ED-01..10、KD-ENV-02。
- §4.11 M6：KD-PREF-01..06、KD-IMPEXP-01/02、KD-SM-01/02、KD-PAL-01、KD-TERM-01、
  KD-I18N-01..03、KD-PERF-01/02、KD-PKG-01/02、KD-ENV-03。
- 各条目接受 Gate：M3/M4/M5/M6 人工确认记录见对应 `gate-M*.md` §放行状态。

## 6. Packaging caveats and artifact record

- 包内二进制：共享 target debug `ct-ui`（785,143,768 B / 748.77 MiB），未 strip。
- `.deb` 路径（**不入库**，`out/` 已 gitignore）：`out/cherrytree_0.1.0_amd64.deb`，
  113,535,426 B（108.28 MiB），SHA-256
  `4d4d75410ee9046d7120161abd98260b0ae532be9fe62dcd8adf95ba68957c73`（`delivery.md` §5）。
- Depends 由 `ldd` 实测 soname 映射，包名映射待真实 Debian/Ubuntu 主机复核（KD-PKG-02）。
- `packaging/deb/copyright` 仅登记上游 C++ 作者，缺 Rust 重实现作者署名行（C2 m-2，minor，
  不阻断 GPL-3.0-or-later 兼容）；打包迭代补登，留 AH 确认。
- 未提供 AppImage / snap / Flatpak；fakeroot 属主权限待真机环境复核。
- release 二进制可用后需重新组包、记录 strip 后体积/启动耗时，替换 debug 降级产物（KD-PKG-01）。

## 7. Automatic evidence vs AH sign-off items

### 7.1 自动证据已支持（本批实测 exit 0；C2 独立复跑一致）

- L1-a compare：10 fixtures exact / 0 diff；L1-b roundtrip：100 property cases，8 exact
  fixtures + 1 excluded（KD-15），0 failed。
- L2-c CLI selftest 8/8；L2-b ct-import 49 passed（crate 测试通道，等价覆盖）；L2-d ct-export
  69 passed（crate 测试通道，等价覆盖）。
- D2 harness 自测 9 passed；smoke 7 场景可运行（基线 N/A，无 ratio）。
- L4-a 头less 冒烟存活 10s，零残留；卫生：无跟踪 `out/`、无 >1 MB 非白名单文件、0 git/补丁源。
- L0-a 最终完整 AV（A0，`source scripts/m4-env.sh && bash scripts/check.sh`）：exit 0，fmt clean、clippy `-D warnings`、964 passed / 0 failed / 0 ignored（65 targets），见 `gate-M7.md` §3。
- 直接三方依赖 16 个全部宽松许可；传递闭包 7 个标记包 Linux 发货路径判定见 C2 §2.3（归档于
  `review-T7.1-C2.md`）：cbindgen/dwrote/r-efi 不在 Linux 图；option-ext MPL-2.0 文件级义务；
  ryu 按 Boost-1.0/Apache 选项；self_cell 按 Apache-2.0 选项。

### 7.2 已获 AH/北仑签字确认的放行项（2026-12-28）

1. **性能基线**：接受四场景 oracle 基线/比率 N/A 如实记录、D2 ×1.20 阈值不放宽；
   待 GTK 栈/干净容器就绪后补测（KD-PERF-01/02）。
2. **打包清单**：接受 debug 未 strip 降级产物；安排真实 Debian/Ubuntu 环境 `dpkg -i` 安装与
   release 重打包复验（KD-PKG-01/02）。
3. **环境阻塞的验收行**：oracle 互读/export-diff、replay、可编辑交互走查、30 分钟长跑
   均为 NOT VERIFIED；接受以现有 crate 测试/等价覆盖作为 v1 放行证据，或列入后续补测计划。
4. **许可证标记包**：确认 7 个标记包在实际 Linux 发货路径按 C2 §2.3 结论取宽松选项链接
   （self_cell 不选 GPL-2.0-only；r-efi 不选 LGPL；ryu 两选项均宽松）。
5. **deb copyright 署名**：补登 Rust 重实现作者行（C2 m-2，minor）；根 `LICENSE` 已由
   A0 `9faf8683` 补齐，M-1 闭环。

### 7.3 AH/北仑放行确认（2026-12-28）

- AH/北仑确认：① 接受性能基线四场景 N/A、D2 ×1.20 阈值不放宽，KD-PERF-01/02 待 GTK 栈/干净容器就绪后补测；② 接受当前 debug 未 strip 打包清单，KD-PKG-01/02 安排真实 Debian/Ubuntu `dpkg -i` 与 release 重打包复验；③ 接受环境阻塞的 NOT VERIFIED 行以现有等价覆盖作为 v1 证据，并列入后续补测计划；④ 确认 7 个标记包按 C2 Linux 发货路径结论使用宽松选项链接；⑤ 确认 `packaging/deb/copyright` 在打包迭代补登 Rust 重实现作者署名行；⑥ 批准 M7 Gate 放行与发布存档，授权 `reimpl → RustCT` `--no-ff` 合并、创建 annotated tag `m7`、推送 `RustCT`/`reimpl`/tag `m7` 并 `ls-remote` 复核。
- `status.json`：`gates.M7 = passed / approved_by: AH`；T7.1 `done`；结论：M7 Gate 已放行，最终完整 AV 964 passed / 0 failed / 0 ignored（65 targets）与 C1/C2 独立复核均已归档。

## 8. Archive declaration

### 8.1 Milestone status（`status.json` + gate 报告）

| 里程碑 | 状态 | 批准人 | Gate 报告 |
| --- | --- | --- | --- |
| M0 | passed | AH | `docs/rust/reports/gate-M0.md` |
| M1 | passed | AH | `docs/rust/reports/gate-M1.md` |
| M2 | passed | AH | `docs/rust/reports/gate-M2.md` |
| M3 | passed | AH | `docs/rust/reports/gate-M3.md` |
| M4 | passed | AH | `docs/rust/reports/gate-M4.md` |
| M5 | passed | AH | `docs/rust/reports/gate-M5.md` |
| M6 | passed | AH | `docs/rust/reports/gate-M6.md` |
| M7 | passed | AH | `docs/rust/reports/gate-M7.md` |

### 8.2 Artifact index（入库文档/资产）

- 规格：`docs/rust/spec/`（core-model、storage、render、editor、import/export、cli、
  command-palette-state-machine、linux-packaging、performance-bench、release-audit 等）。
- 计划/状态：`docs/rust/plan/`（`status.json`、`decisions.md`、`blockers.md`、任务卡、handoff）。
- 任务报告：`docs/rust/reports/T*.md`、`verify-T*.md`、`gate-M*.md`、`perf-report.md`、
  `delivery.md`、本 `release-audit.md`；独立复核存档：`review-T7.1-C1.md`、`review-T7.1-C2.md`。
-  fixtures：`crates/ct-testkit/fixtures/`、`tests/data_*/**`（只读入库，D6）。
- 打包资产：`packaging/`（`build-deb.sh`、`deb/control.tmpl`、`postinst`、`copyright`、
  `desktop/`、`icons/`、`README.md`）；deb 产物在 `out/` 不入库。
- 未入库：`target/`、`out/`、截图、导出物、>1 MB 生成物（gate.sh 大文件守卫）。

### 8.3 Archive statement

本批完成 T7.1 审计汇编、C1/C2 独立复核闭环、A0 最终完整 AV 与 M7 Gate 自动判定，并于
2026-12-28 获 AH/北仑签字放行；M0–M7 自动 Gate 与 AH 批准记录可追溯。C1 7 MINOR 全部闭环；
C2 M-1 由 A0 `9faf8683` 修复，m-1/m-3/m-4/m-5 已在文档闭环，m-2 按 AH 确认随打包迭代补登
deb copyright 署名。M7 Gate 状态 `passed / approved_by: AH`；发布动作按 §7.3 授权由 A0 执行。

## 9. Post-M7 GitHub Actions Linux release 自动化（2026-12-28）

- 新增 `.github/workflows/release-linux.yml`（annotated `m*` tag push + `workflow_dispatch`；`ubuntu-22.04`/glibc 2.35；release build + Xvfb 冒烟 + `packaging/build-deb.sh` `CT_STRIP=1` + stripped `.tar.gz` + `SHA256SUMS` + GitHub Release 上传）；仅用 `github.token`（`contents: write`），checkout 固定 SHA 且 `persist-credentials: false`，不创建/移动 tag、不泄露凭据；不改业务代码与打包脚本。
- 真实运行：[run `52282232150`](https://github.com/kaspter/cherrytree/actions/runs/52282232150) **success**（10m21s，head `7ebc68f9`）；Release：<https://github.com/kaspter/cherrytree/releases/tag/m7-release>。资产：`cherrytree_0.1.0_amd64.deb` 12,244,232 B / `a1d2b798378a4d80ef3852bfd06e8f5d1df02e386c090ced11ecfe6a264a8d76`；`cherrytree-0.1.0-linux-x86_64.tar.gz` 16,517,626 B / `2142c92d7d06035972a91ae65b8196924bf342b07cbba4ecfb28a7db5410da25`；`SHA256SUMS` 196 B / `fa7bc5a49a58c79f1531439472c594c53e4e06778bfbd011ed1b80b5c37e0e2e`；本地下载校验 OK，二进制 stripped、最高 GLIBC_2.35。
- 透明度与约束：首次 `ubuntu-latest` 试跑 `52280262092` 因产物依赖 GLIBC_2.43 被固定 `ubuntu-22.04` 的构建替换；删除旧 Release 并重建 annotated tag `m7-release` 指向 `7ebc68f9`；既有 tag `m7`（`bc3e417f` → `528ea4df`）未移动。`workflow_dispatch` 因工作流不在默认分支 `master` 未注册，本轮用 tag push 触发；tag 命名/Release 归属与后续默认分支处理待 AH/北仑确认。
- 归档：`status.json` T7.2 done（report `docs/rust/reports/github-actions-release.md`，handoff `docs/rust/plan/handoff/T7.2.md`）；`gate-M7.md` §8、`known-diffs.md` §4.12、`packaging/README.md` 同步。后续：真实 Debian/Ubuntu 干净环境 `dpkg -i` 复验（KD-PKG-01/02）与 `packaging/deb/copyright` 作者署名行。

## 10. Post-M7 安装复验闭环与 Release 重打包（2026-12-28）

- **缺陷与修复**：CI 安装复验暴露 `.deb` control `Architecture: any`（`dpkg -i` 拒绝，system amd64）；`0d974b6e` 改为 `Architecture: @ARCH@` 由 `build-deb.sh` 渲染并校验 `amd64`；`packaging/deb/copyright` 补登 `2026 kaspter <488555+kaspter@users.noreply.github.com> (Rust reimplementation)`（`889b5138`）；`44f6a1a8` 令重发布刷新 Release notes；`c48f4c2f` 适配 `dpkg -r` 后 `dpkg -s` 直接无注册。
- **Release 重建**：run [`52317584045`](https://github.com/kaspter/cherrytree/actions/runs/52317584045)（workflow_dispatch，ref `RustCT`，`release_tag=m7-release`，source commit `8e9aaadd`）构建/发布 success；`m7-release` tag 未移动（`11a11928…→7ebc68f9…`），`m7` 未移动（`bc3e417f…→528ea4df…`）。当前资产：`cherrytree_0.1.0_amd64.deb` 12,244,544 B / `4a371cb99c08e7ba0ec91b56f099e42cc44f7fc9d35a896470c5731b59e70827`（Architecture amd64，stripped 43,835,624 B，BuildID `1ef51a7e…`，GLIBC 2.35）；`cherrytree-0.1.0-linux-x86_64.tar.gz` 16,517,660 B / `b906d0a42ba36d3843dfc76411ba276db895dd6cac0ad44de1c3308476ac2bba`；`SHA256SUMS` 196 B / `43ffbec0bc9e45dd11330e9d1ae2e8aca3a25870a57066ebb63a915fdaa04c1f`。
- **干净 Ubuntu 22.04 安装复验**：run [`52320301989`](https://github.com/kaspter/cherrytree/actions/runs/52320301989) success（53s）：下载 Release 资产 + `sha256sum -c` → apt 安装 Xvfb/Mesa 与声明 Depends → `sudo dpkg -i` → `dpkg -s`/`dpkg -L` → 15s Xvfb 启动存活（exit 124）→ `sudo dpkg -r` 后 `dpkg -s` 无注册、`/usr/bin/cherrytree` 移除；完整日志 `docs/rust/reports/ci-install-verify-m7-release.log`。结论：KD-PKG-01/02 安装/卸载验收在干净 CI 闭环；`copyright` 署名项完成；KD-PKG-02 其余打包扩展项仍留后续迭代。
- **workflow_dispatch 注册**：默认分支 `master` 仅新增/同步 `.github/workflows/` 文件（`c9946ea9`、`3382ab41`，不改 C++ 代码、不动既有 tag/branch）；`workflow_dispatch` 已注册并成功派发 `verify-release.yml` 与 `release-linux.yml`；`release-linux.yml` 新增 `verify-deb-install` 复用 job 供后续发布自动复验。`status.json` 新增 T7.3 `done`；`gate.sh M7` PASS。
