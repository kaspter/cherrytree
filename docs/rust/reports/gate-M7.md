# Gate M7 记录（发布审计与归档）— 自动判定 PASS / 已获 AH/北仑放行

- 时间/触发：2026-12-28 18:15（UTC+8）；T7.1 A 规格冻结（`198e835c`）、B 审计汇编（`00c97d55`）、
  C1/C2 独立联合审计与第 1 轮修订（`87227a45`，合并 `d2507efa`）、A0 根 `LICENSE` 补齐
  （`9faf8683`）与最终完整 AV 均完成。
- 自动判定：`bash scripts/gate.sh M7` → `PASS M7: 1 个任务均 done 且检查通过` / `GATE M7: PASS`
  （exit 0；最终 clean worktree 复核）。
- 放行状态：**已获 AH/北仑 2026-12-28 人工确认放行**；`status.json` `gates.M7 = passed / approved_by: AH`。
  发布动作：`reimpl` 以 `--no-ff` 合并入 `RustCT`，在合并提交创建 annotated tag `m7`，推送 `RustCT`、`reimpl`、tag `m7` 并 `git ls-remote` 复核一致；工作树干净、无遗留 `ct-ui`/`Xvfb`/cargo 进程。
- 规格/证据：`docs/rust/spec/release-audit.md` v1.0、`docs/rust/plan/tasks/T7.1.md`、
  `docs/rust/reports/release-audit.md`、`verify-T7.1.md`、`T7.1.md`、
  `review-T7.1-C1.md`、`review-T7.1-C2.md`、`docs/rust/plan/handoff/T7.1.md`。

## 1. 任务与提交

| 任务 | 交付摘要 | 独立复核 | 关键提交 | 报告 |
| --- | --- | --- | --- | --- |
| T7.1 A 规格冻结（2 AU） | 冻结审计协议、四档判定、验收矩阵、许可证口径、发布说明与归档边界；`release-audit.md` v1.0（276 行）、任务卡/handoff | — | `198e835c`；merge `094d13fc` | `spec/release-audit.md`；`plan/tasks/T7.1.md`；`handoff/T7.1-A.md` |
| T7.1 B 发布审计（2 AU） | 汇编 `release-audit.md`、`verify-T7.1.md`、`T7.1.md`、`handoff/T7.1.md`；实际执行验收命令与许可证审计；回填 OBS-01..04 | C1 PASS（0 BLOCKER / 0 MAJOR / 7 MINOR 全部闭环；残留 R1 基线引用、R2 deb 署名转 AH）；C2 PASS（0 BLOCKER；M-1 根 LICENSE 由 `9faf8683` 修复；m-1..m-5 闭环或转 AH） | `00c97d55`；merge `a7a75605`；修订 `87227a45`；merge `d2507efa`；A0 LICENSE `9faf8683` | `reports/release-audit.md`、`verify-T7.1.md`、`T7.1.md`、`review-T7.1-C1.md`、`review-T7.1-C2.md` |

- C1 报告 `review-T7.1-C1.md`：核对判定证据无编造/放水、写域仅 docs、12 crate 无 `unsafe`/
  `no_mangle`、门禁未绕过。7 MINOR（L2-d/L2-b 判级、bench 措辞、roundtrip 8+1、oracle 口径、
  tracing-subscriber、metadata 闭包）已在 `verify-T7.1.md` §6 逐条闭环；终复核对第 1 轮修订 PASS。
- C2 报告 `review-T7.1-C2.md`：独立干净检出 `/tmp/ct-T71-c2`（`a7a75605`）复跑 compare/roundtrip/
  selftest/ct-import 49/ct-export 69/ct-bench 9/smoke 10s，与 B 报告一致。发现 M-1 根
  `LICENSE`/`COPYING` 缺失（MAJOR，GA 前必须补救），A0 以 `9faf8683` 添加 GPL-3.0 全文
  （674 行 / 35,147 B）；终复核确认 M-1 可关闭，PASS。m-2 `packaging/deb/copyright` 缺 Rust
  作者署名行（minor）留 AH 打包迭代补登。

## 2. 验收矩阵汇总（`acceptance.md` 逐行，详证见 `verify-T7.1.md`）

| 层级 | 行 | 判定 | 证据摘要 |
| --- | --- | --- | --- |
| L0 | 完整 `check.sh` | **PASS (direct)** | A0 最终 AV exit 0，964 passed / 0 failed / 0 ignored（65 targets） |
| L0 | unsafe/依赖守卫 | **PASS (direct)** | 守卫 OK；12 crate 零 `unsafe`/`no_mangle`，root `forbid(unsafe_code)` |
| L1 | compare 10 fixtures | **PASS (direct)** | exit 0，全部 exact，0 diff |
| L1 | roundtrip --all | **PASS (direct)** | exit 0，100 property cases 0 failed；8 exact + 1 excluded（SourCherry, KD-15） |
| L1 | oracle 互读 | **NOT VERIFIED** | 无 `export_check.sh`/`export-diff`；主仓库 oracle 缺 13 个 GTK3/gtkmm 库 exit 127；干净检出无 `out/` |
| L2 | export-diff 规范化 0 差异 | **NOT VERIFIED** | `ct-testkit` 无 `export-diff`；oracle 环境不可用 |
| L2 | 12 导入器 | **PASS (equivalent coverage)** | ct-import 49 passed / 0 failed；上游语义等价未验证 |
| L2 | CLI selftest | **PASS (direct)** | 8/8 checks passed |
| L2 | TXT/HTML/PDF 导出 | **PASS (equivalent coverage)** | ct-export 69 passed / 0 failed；上游规范化 0-diff 未验证 |
| L3 | replay --all | **NOT VERIFIED** | 无 replay 子命令/harness |
| L4 | 头less 启动冒烟 | **PASS (direct)** | 存活 10s，零残留 ct-ui/Xvfb |
| L4 | 只读渲染视觉走查 | **ACCEPTED DEV**（本会话视觉走查 NOT VERIFIED） | M4 截图/走查在案（AH 批准） |
| L4 | 可编辑交互冒烟 | **NOT VERIFIED** | GPUI 交互装配走查未做（KD-ED-10） |
| D2 | 性能基线 ×1.20 | **NOT VERIFIED（ratio）** | bench 自测 9 passed；smoke 7 场景 N/A；阈值未放宽 |
| 稳定 | 30 分钟长跑 | **NOT VERIFIED** | smoke 钳制 1–60s；无长跑 harness |

## 3. 最终完整 AV 实测（`reimpl @ d2507efa` + `9faf8683`，共享 target、统一 `scripts/m4-env.sh`）

环境：`source scripts/m4-env.sh`（`CARGO_TARGET_DIR=spikes/gpui_linux/target`，
`RUSTFLAGS="-L /tmp/ct-ui-lib"`，`CARGO_BUILD_JOBS=1`，`CARGO_NET_OFFLINE=true`）。

| # | 命令 | exit | 实测结果 |
| --- | --- | --- | --- |
| 1 | `source scripts/m4-env.sh && bash scripts/check.sh`（最终独立 AV，一次完整必跑） | 0 | 依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --check` 通过、`cargo clippy -D warnings` 通过、`cargo test --workspace` **964 passed / 0 failed / 0 ignored（65 test targets）**；日志 `/tmp/ct-m7-check.log` |
| 2 | `bash scripts/gate.sh M7`（提交后 clean worktree） | 0 | `PASS M7: 1 个任务均 done 且检查通过`；`GATE M7: PASS` |

> 说明：未 `source scripts/m4-env.sh` 的裸跑曾因缺 `-lxkbcommon`/`-lxkbcommon-x11` 链接参数失败
> （KD-ENV-01 环境前置，非产品缺陷）；按统一 env 重跑全绿。首次测试编译/链接在共享 target 上
> 较慢（ct-ui 大测试二进制串行链接），最终 65 targets 计数与 M6 基线一致。

## 4. 许可证与合规结论

- 依赖拓扑：767 包 = 12 首方 path 成员 + 755 registry；0 git 来源、0 补丁源、0 license 元数据缺口、
  0 AGPL/SSPL；相对 M6 无新增三方依赖（仅首方 `ct-bench` 早于 M6 加入、`ct-ui` 内部 path 依赖）。
- 直接三方依赖 16 个全部宽松许可（MIT/Apache/BSD/Boost 兼容 GPL-3.0-or-later）。
- 传递闭包 7 个标记包按 Linux 实际链接路径判定：cbindgen（macOS/iOS 门控）、dwrote（Windows 门控）、
  r-efi 5.3.0/7.2.0（UEFI 门控）不在 Linux 图；option-ext（MPL-2.0，文件级弱 copyleft，可组合）；
  ryu 按 Boost-1.0/Apache-2.0 选项；self_cell 按 Apache-2.0 选项发货（GPL-2.0-only 选项不得选用）。
- 根 `LICENSE` 已补 GPL-3.0 全文；`packaging/deb/copyright` 缺 Rust 作者署名行（minor）转 AH；
  不阻断 GPL-3.0-or-later 兼容。

## 5. AH/北仑签字确认项（`release-audit.md` §7.2，2026-12-28 已全部确认）

1. **性能基线**：接受四场景 oracle 基线/比率 N/A 如实记录，D2 ×1.20 阈值不放宽；待 GTK 栈/干净
   容器就绪后补测（KD-PERF-01/02）。
2. **打包清单**：接受当前 debug 未 strip 降级 `.deb`（`out/cherrytree_0.1.0_amd64.deb`，108.28 MiB，
   sha256 `4d4d75410ee9046d7120161abd98260b0ae532be9fe62dcd8adf95ba68957c73`）；安排真实
   Debian/Ubuntu 环境 `dpkg -i` 安装与 release 重打包复验（KD-PKG-01/02）。
3. **环境阻塞的 NOT VERIFIED 行**：oracle 互读/export-diff、replay、可编辑交互走查、30 分钟长跑、
   D2 性能比率；接受现有 crate 测试/等价覆盖作为 v1 证据，或列入后续补测计划。
4. **许可证标记包**：确认 7 个 MPL/LGPL/GPL/Boost 选项包按 C2 §2.3 Linux 发货路径结论链接
   （宽松选项；不选 GPL-2.0-only/LGPL 选项）。
5. **deb copyright 署名**：`packaging/deb/copyright` 补登 Rust 重实现作者署名行（minor，打包迭代）。
6. **发布动作授权**：`reimpl → RustCT` `--no-ff` 合并、创建 annotated tag `m7`、推送
   `RustCT`/`reimpl`/tag `m7` 并 `ls-remote` 复核（签字后由 A0 执行）。

## 6. 自动 Gate 结果与结论

- `bash scripts/gate.sh M7`（最终提交后 clean worktree）：**PASS**；T7.1 state=done、无 blocker、
  报告文件存在、`last_check.exit=0`；`blockers.md` 无 open blocker；`known-diffs.md`/`acceptance.md`
  存在；无跟踪 `out/`、无 >1MB 入库文件（fixtures/spikes 白名单除外）。
- **结论：M7 Gate 自动判定通过，并已获 AH/北仑 2026-12-28 签字放行；`gates.M7 = passed / approved_by: AH`。发布动作见 §7。**

## 7. AH/北仑放行与发布记录

- **AH/北仑确认（2026-12-28）**：
  1. 接受性能基线四场景 N/A、D2 ×1.20 阈值不放宽，KD-PERF-01/02 待 GTK 栈/干净容器就绪后补测；
  2. 接受当前 debug 未 strip 打包清单，KD-PKG-01/02 安排真实 Debian/Ubuntu `dpkg -i` 与 release 重打包复验；
  3. 接受环境阻塞的 NOT VERIFIED 行以现有等价覆盖作为 v1 证据，并列入后续补测计划；
  4. 确认 7 个标记包按 C2 Linux 发货路径结论使用宽松选项链接；
  5. 确认 `packaging/deb/copyright` 在打包迭代补登 Rust 重实现作者署名行；
  6. 批准 M7 Gate 放行与发布存档，授权 `reimpl → RustCT` `--no-ff` 合并、创建 annotated tag `m7`、推送 `RustCT`/`reimpl`/tag `m7` 并 `ls-remote` 复核。
- `status.json`：`gates.M7 = passed / approved_by: AH`；T7.1 `done`，最终完整 AV exit 0（964 passed / 0 failed / 0 ignored，65 targets）。
- 发布动作：`reimpl` 以 `--no-ff` 合并入 `RustCT`；在合并提交创建 annotated tag `m7`；推送 `RustCT`、`reimpl`、tag `m7` 并 `git ls-remote` 复核一致；工作树干净、无遗留 `ct-ui`/`Xvfb`/cargo 进程。审批提交、合并提交、tag 对象/指向 SHA 与远端复核记录见飞书在线计划文档 §39 及发布汇报。
- 飞书在线计划文档同步最新 revision（链接见发布汇报）。
## 8. GitHub Actions Linux release 自动化交付（2026-12-28，post-M7）

- 交付：新增 `.github/workflows/release-linux.yml`，支持 annotated `m*` tag push 与 `workflow_dispatch`；在 `ubuntu-22.04`（glibc 2.35）构建 release `ct-ui`，Xvfb 15s 冒烟，调用 `packaging/build-deb.sh`（`CT_STRIP=1`）生成 `.deb`，同时产出 stripped `.tar.gz` 与 `SHA256SUMS`；仅使用 `github.token`（`permissions: contents: write`），`actions/checkout` 固定到提交 SHA 且 `persist-credentials: false`，不创建/移动 tag、不泄露凭据；不改业务代码与 `packaging/build-deb.sh`。
- 真实运行：[run `52282232150`](https://github.com/kaspter/cherrytree/actions/runs/52282232150) **success**（10m21s，head `7ebc68f91a67bcc709992e3c024a5d7cce8e0f9e`）；触发 annotated tag `m7-release`（对象 `11a1192817658d885405dc6f63ba945cc875f80c`）；Release：<https://github.com/kaspter/cherrytree/releases/tag/m7-release>（id `500751589`）。
- 资产（Release API digest 与本地下载 `sha256sum -c` 一致）：`cherrytree_0.1.0_amd64.deb` 12,244,232 B / `a1d2b798378a4d80ef3852bfd06e8f5d1df02e386c090ced11ecfe6a264a8d76`；`cherrytree-0.1.0-linux-x86_64.tar.gz` 16,517,626 B / `2142c92d7d06035972a91ae65b8196924bf342b07cbba4ecfb28a7db5410da25`；`SHA256SUMS` 196 B / `fa7bc5a49a58c79f1531439472c594c53e4e06778bfbd011ed1b80b5c37e0e2e`。deb/tar 内二进制 43,835,624 B、`stripped`，最高动态符号 `GLIBC_2.35`。
- 说明与透明度：首次试跑 `52280262092` 在 `ubuntu-latest`（Ubuntu 26.04）同样成功，但产物依赖 `GLIBC_2.43`，兼容面过窄；随后提交 `7b787469` 固定 `ubuntu-22.04` 与 pinned checkout，合并到 `RustCT` 得 `7ebc68f9`，删除旧 Release 并重建 annotated tag `m7-release` 指向 `7ebc68f9`，最终 run `52282232150` 覆盖发布。既有 tag `m7` 全程未移动。仓库默认分支为 `master`，工作流不在默认分支导致 `workflow_dispatch` 未注册（`gh workflow run --ref RustCT` 报找不到、API 404），因此采用新 tag 触发；待后续默认分支/规范确认后可直接使用 `workflow_dispatch`。
- 文档与状态：`status.json` 新增 T7.2（done，report=`docs/rust/reports/github-actions-release.md`，handoff=`docs/rust/plan/handoff/T7.2.md`）；`packaging/README.md`、`docs/rust/reports/github-actions-release.md`、`release-audit.md` §9、`known-diffs.md` §4.12 同步。后续待办：真实 Debian/Ubuntu 干净环境 `dpkg -i` 复验（KD-PKG-01/02）、`packaging/deb/copyright` 作者署名行、`m7-release` tag/Release 归属确认。

## 9. Post-M7 收尾：干净 Ubuntu 22.04 安装复验与 Release 重打包（2026-12-28）

- 真实缺陷与修复：首次 `verify-release.yml`（run `52316510478`）在干净 ubuntu-22.04 执行 `sudo dpkg -i` 失败——`package architecture (any) does not match system (amd64)`；根因是 `packaging/deb/control.tmpl` 写死 `Architecture: any`。已修复为 `Architecture: @ARCH@` 并由 `build-deb.sh` 校验（提交 `0d974b6e`）；`packaging/deb/copyright` 补登 `2026 kaspter <488555+kaspter@users.noreply.github.com> (Rust reimplementation)`（提交 `889b5138`）；release notes 重发布刷新（`44f6a1a8`）；卸载判定适配 `dpkg -r` 后包直接不再注册（`c48f4c2f`）。
- Release 重打包：`workflow_dispatch`（ref `RustCT`，`release_tag=m7-release`）run [`52317584045`](https://github.com/kaspter/cherrytree/actions/runs/52317584045) 构建/发布 job success（10m36s，source commit `8e9aaadd`）；`m7-release` tag 未移动（`11a11928… → 7ebc68f9…`），`m7` 未移动（`bc3e417f… → 528ea4df…`）。当前资产：deb 12,244,544 B / `4a371cb99c08e7ba0ec91b56f099e42cc44f7fc9d35a896470c5731b59e70827`；tar.gz 16,517,660 B / `b906d0a42ba36d3843dfc76411ba276db895dd6cac0ad44de1c3308476ac2bba`；SHA256SUMS 196 B / `43ffbec0bc9e45dd11330e9d1ae2e8aca3a25870a57066ebb63a915fdaa04c1f`；deb `Architecture: amd64`，二进制 43,835,624 B stripped，最高 `GLIBC_2.35`，copyright 含 Rust 署名。
- 干净 Ubuntu 22.04 安装复验：run [`52320301989`](https://github.com/kaspter/cherrytree/actions/runs/52320301989) **success**（53s，job ID `161813057270`）：下载 Release 资产并 `sha256sum -c` 通过 → 安装 Xvfb/Mesa 与声明 Depends → `sudo dpkg -i` 成功 → `dpkg -s cherrytree` 显示 `install ok installed` / `Version: 0.1.0` / `Architecture: amd64`，`dpkg -L` 校验 → Xvfb `timeout 15s /usr/bin/cherrytree` exit `124`（存活 15s）→ `sudo dpkg -r cherrytree` 后 `dpkg -s` 无注册且 `/usr/bin/cherrytree` 移除。完整日志归档 `docs/rust/reports/ci-install-verify-m7-release.log`（24,086 bytes）。
- `workflow_dispatch` 默认分支问题：已将 `.github/workflows/release-linux.yml` 与 `verify-release.yml` 同步到默认分支 `master`（提交 `c9946ea9`、`3382ab41`，仅工作流文件，不改 C++ 代码、不动 `RustCT`/`m7`/`m7-release`）；同步后 `workflow_dispatch` 注册并实际派发成功（REST workflow ID `471672429` / `471430518`）。`release-linux.yml` 增加 `verify-deb-install` 复用 job，后续发布自动执行安装复验。
- 状态与结论：`status.json` 新增 T7.3 `done`；**KD-PKG-01/02 安装/卸载验收在干净 ubuntu-22.04 CI 闭环**；`packaging/deb/copyright` 署名项完成；`bash scripts/gate.sh M7` clean worktree 复核 PASS；业务代码未改。证据见 `docs/rust/reports/github-actions-release.md` §6、`ci-install-verify-m7-release.log`、`release-audit.md` §10、`known-diffs.md` §4.12。
