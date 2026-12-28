# T7.1 Verification Record — Release Audit and Archiving (B 阶段)

- 日期/环境：2026-12-28 16:57 (+08:00)；Linux 6.6.95.bck.4-rc6-amd64 x86_64；
  AMD EPYC 9Y24 96-Core；rustc 1.101.0 (4fe83d837 2026-12-22)；cargo 1.101.0
  (6b5fa4792 2026-12-16)；`CARGO_NET_OFFLINE=true`、`CARGO_BUILD_JOBS=1`、
  共享 target `spikes/gpui_linux/target`、`RUSTFLAGS="-L /tmp/ct-ui-lib"`（`scripts/m4-env.sh`）。
- 基线：B 汇编 `00c97d55`（已由 A0 合并 `a7a75605`）+ A0 根 LICENSE 提交 `9faf8683` +
  第 1 轮修订 `87227a45`（合并 `d2507efa`）；分支 `agent/T7.1-impl`。
- 口径：spec `docs/rust/spec/release-audit.md` §2.2；退出码与计数均来自本次命令输出，
  未执行的命令记 NOT VERIFIED；最终完整 `bash scripts/check.sh` 由 A0 合并后统一跑一次，
  本批未复跑 workspace 全量。
- 第 1 轮修订：按 C1 报告 `review-T7.1-C1.md`（0 BLOCKER / 0 MAJOR / 7 MINOR）与
  C2 报告 `review-T7.1-C2.md`（0 BLOCKER / 1 MAJOR 已修复 / 5 MINOR）就地更正文档口径，
  不返工产品代码；逐条 disposition 见 §6。
- 日志：`/tmp/ct71-compare.log`、`/tmp/ct71-roundtrip.log`、`/tmp/ct71-selftest.log`、
  `/tmp/ct71-import.log`、`/tmp/ct71-export.log`、`/tmp/ct71-bench-test.log`、
  `/tmp/ct71-bench-smoke.log`、`/tmp/ct71-smoke2.log`（首轮 `/tmp/ct71-smoke.log`
  外层 120s 冷编译超时 exit 124，见 §4 说明）。

## 1. Command record

| # | Command | exit | Result summary | Matrix row |
| --- | --- | --- | --- | --- |
| 1 | `cargo run -q -p ct-testkit --offline --locked -- compare` | 0 | 10 fixtures，`exact: true`，`difference_count: 0`（ctb/ctd/ctx/ctz/multifile 全覆盖） | L1-a |
| 2 | `cargo run -q -p ct-testkit --offline --locked -- roundtrip --all` | 0 | property 100 cases（seed 20261227，splitmix64-v1）100 passed / 0 failed；fixture 8 exact passed + 1 excluded（`SourCherry`，KD-15 header-only fallback，`exact: false`，`excluded_count: 1`），0 failed，errors `[]` | L1-b |
| 3 | `cargo run -q -p ct-cli --offline --locked -- selftest` | 0 | `all 8 checks passed`（version/help/txt_export/html_export/encrypted/conflicts/password_failure/reproducible）；既有 manifest `unused dependency` 警告（ct-import/ct-search，非本批引入） | L2-c |
| 4 | `cargo test -p ct-import --offline --locked` | 0 | 16 suites，**49 passed / 0 failed**（crate 内部测试通过；上游语义等价维度无 oracle 佐证，见 L2-b 判定） | L2-b（equivalent coverage） |
| 5 | `cargo test -p ct-export --offline --locked` | 0 | **69 passed / 0 failed**（含 PDF 14 例；可选 oracle 字节比对因缺运行库按不可用跳过，产品断言未放松；上游规范化 0-diff 仍 NOT VERIFIED，见 L2-d 判定） | L2-d（equivalent coverage） |
| 6 | `cargo test -p ct-bench --offline --locked` | 0 | **9 passed / 0 failed**（harness 自测；M6 未新增三方依赖，bench 复用既有 `serde_json`） | D2-a（自测通道） |
| 7 | `cargo run -q -p ct-bench --offline --locked -- --smoke` | 0 | 7 场景 smoke（200 节点，N=3）全部 verdict `N/A`：基线不可得（主仓库 oracle 二进制存在但缺 13 个 GTK3/gtkmm 运行库 exit 127；干净检出 `out/` 不存在，harness 按 B worktree 路径判定），无 ratio；中位/RSS 已记录 | D2-a（ratio NOT VERIFIED） |
| 8 | `CT_UI_SMOKE_SECONDS=10 timeout 240s bash crates/ct-ui/scripts/smoke.sh` | 0 | 冷链接实测约 164s（C2 复核），外层超时建议 ≥240s；编译完成后 Xvfb 启动 `ct-ui`，存活 10s 未早退，`process alive after 10s: OK`；结束后 `pgrep -x ct-ui` / `pgrep -x Xvfb` 无残留；应用日志/Xvfb 日志无崩溃记录 | L4-a |
| 9 | `cargo metadata --offline --format-version 1` | 0 | 767 packages（755 registry、12 workspace path、0 git）；见 §3 | §4 许可证审计 |
| 10 | `git ls-files out` / 大文件巡检 | 0 | `out/` 无跟踪文件；非白名单（fixtures/data_/spikes）无 >1 MB 入库文件 | §2.2 卫生 |

## 2. Acceptance matrix verdict

| Row | 判定 | 证据 | 说明 |
| --- | --- | --- | --- |
| L0-a 完整 `check.sh`（依赖/unsafe/fmt/clippy/workspace 测试） | **PASS (direct)**（A0 最终 AV，§7） | A0 最终 AV：`source scripts/m4-env.sh && bash scripts/check.sh` exit 0，依赖/unsafe 守卫 OK、fmt clean、clippy `-D warnings` 通过、`cargo test --workspace` **964 passed / 0 failed / 0 ignored（65 targets）**（日志 `/tmp/ct-m7-check.log`，`gate-M7.md` §3） | B 阶段不冒充已复跑；最终完整门禁由 A0 合并后统一执行一次并完成 |
| L0-b 无 unsafe / `#[no_mangle]` / 全 crate root `forbid(unsafe_code)` | **PASS (direct)** | A0 `check.sh` unsafe 守卫通过（§7）；workspace `unsafe_code = "forbid"`；C1 独立扫描无 `unsafe`/`no_mangle`（写域内无代码改动） | C1 独立复核守卫脚本与扫描结果 |
| L1-a compare 读入 dump 与独立真值 | **PASS (direct)** | 命令 1，exit 0，10 fixtures 0 diff | — |
| L1-b roundtrip 往返属性测试（≥100 例，0 失败） | **PASS (direct)** | 命令 2，exit 0，100 property cases 0 failed，fixture 0 failed | — |
| L1-c 与原版互读（`scripts/oracle/export_check.sh` 打开/导出比对） | **NOT VERIFIED** | `scripts/oracle/` 仅 `build.sh`、`cherrytree.sh`，`export_check.sh` 缺失；`ct-testkit` 无 `export-diff` 子命令；主仓库 `out/oracle-src/build/cherrytree` 存在，`ldd` 缺 13 个 GTK3/gtkmm 共享库（`libatkmm-1.6.so.1`、`libcairomm-1.0.so.1`、`libfmt.so.8`、`libgdkmm-3.0.so.1`、`libgiomm-2.4.so.1`、`libglibmm-2.4.so.1`、`libgspell-1.so.2`、`libgtkmm-3.0.so.1`、`libgtksourceview-4.so.0`、`libpangomm-1.4.so.1`、`libsigc-2.0.so.0`、`libuchardet.so.0`、`libxml++-2.6.so.2`），启动 exit 127；上游无 headless CLI 路径。干净检出 `out/` 不存在，C2 未能独立 `ldd`（沿用 B/KD-PERF-01 记录，m-3） | 环境项 KD-ENV-03/KD-PERF-01；后续：GTK 栈/干净容器就绪后现场重跑 `ldd`+启动确认，补 oracle 互读与导出 diff（AH/A0） |
| L2-a export-diff 与原版规范化 0 差异 | **NOT VERIFIED** | `ct-testkit` 无 `export-diff` 子命令；`scripts/oracle/export_check.sh` 不存在；oracle 缺运行库 | 等价覆盖：`ct-export` 69 passed（命令 5）；TXT/HTML 清单一致记录见 `gate-M3.md`；oracle 规范化 diff 待环境补齐 |
| L2-b 12 个导入器语义等价、无 panic | **PASS (equivalent coverage)**（crate 测试 direct 通过；上游语义等价未验证） | 命令 4，exit 0，49 passed / 0 failed；HTML/TXT/MD/Tomboy/Zim/KeepNote/Mempad/IndentedList/Treepad/Leo/RedNotebook/NoteCase。「内部测试通过」与「与上游语义等价」分属两个维度：后者无 oracle 佐证，随 L1-c 通道补齐 | 等价 KD-IM-01..10 见 `known-diffs.md` §4.4 |
| L2-c CLI 选项矩阵自检 | **PASS (direct)** | 命令 3，exit 0，8/8 passed | KD-CLI-01..04 §4.5 |
| L2-d 导出格式 TXT/HTML/PDF/对象 | **PASS (equivalent coverage)**（crate 测试 direct 通过；上游规范化 0-diff 未验证） | 命令 5，exit 0，69 passed / 0 failed；验收通道 `export-diff` 不存在，69 为替代证据；上游规范化 0-diff 仍 NOT VERIFIED（L2-a） | KD-TXT/HTML/PDF 条目 §4.2/4.3/4.7 |
| L3-a `replay --all` 操作回放 100% 一致 | **NOT VERIFIED** | `ct-testkit` 无 `replay` 子命令（`main.rs` 仅 `Compare`/`Roundtrip`）；无回放 harness | 等价覆盖：roundtrip 属性循环（L1-b）+ 存储/编辑器集成测试；补 replay 通道归后续波次（A0） |
| L4-a 头less shell 启动存活冒烟 | **PASS (direct)** | 命令 8，exit 0，存活 10s，零残留进程 | 首轮外层 120s 超时 exit 124 为冷编译占用，非应用早退；复跑 exit 0 |
| L4-b 只读渲染走查（视觉） | **ACCEPTED DEV**（M4 走查记录在案）；本会话视觉走查 **NOT VERIFIED** | M4 AH 批准走查：截图 `gate-M4.md` §3（sha256 `62ed0327…4855d6`，1280×900，树侧栏/正文/状态栏可见）；M5/M6 未记录新 GUI 走查 | 预发布需在可用 X 会话补一次视觉走查（AH）；KD-RO-01..12/KD-ED-10 |
| L4-c 可编辑交互冒烟 | **NOT VERIFIED** | M5 编辑器逻辑由单测/集成测试覆盖；GPUI 实体挂载/事件订阅/多选分页走查未做（KD-ED-10） | 等价覆盖：ct-editor/ct-ui 集成测试；预发布交互走查归 AH 环境 |
| D2-a 性能 Rust 中位 ≤ 基线 ×1.20（S1–S4） | **NOT VERIFIED（ratio）**；harness 自测 **PASS (direct)** | 命令 6/7：9 自测 passed；smoke 7 场景基线 N/A、无 ratio；oracle 二进制在主仓库存在但缺 GTK 运行库且无 headless 路径（KD-PERF-01/02）。M6 未新增三方依赖，bench 复用既有 `serde_json` | 阈值 D2 ×1.20 未放宽；GTK 栈/干净容器就绪后现场补测基线与比率（AH） |
| S-a 30 分钟连续长跑无崩溃/无内存增长 | **NOT VERIFIED** | `smoke.sh` 存活时长钳制 1–60s（`CT_UI_SMOKE_SECONDS` 上限 60）；仓库无 30 分钟长跑脚本；性能报告仅单次 RSS VmHWM（`perf-report.md` §5） | 后续：可用会话或专用长跑 harness（A0/AH） |

## 3. License and compliance audit

### 3.1 依赖枚举（`cargo metadata --offline --format-version 1`，767 packages）

- 工作区首方成员 12：`ct-bench, ct-cli, ct-core, ct-editor, ct-export, ct-format, ct-import,
  ct-search, ct-storage, ct-testkit, ct-ui, xtask`；其余 755 为 registry 来源；**0 git 来源、
  0 补丁源**；无未登记三方依赖。
- 直接三方依赖 16 个（版本/license 来自包清单 metadata，GPL-3.0-or-later 兼容分类）：

| Crate | Version | License | Used by | Compat |
| --- | --- | --- | --- | --- |
| base64 | 0.23.1 | MIT OR Apache-2.0 | ct-editor, ct-export, ct-format, ct-import, ct-storage, ct-testkit | 兼容（宽松） |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | ct-core | 兼容（宽松） |
| clap | 4.6.10 | MIT OR Apache-2.0 | ct-cli, ct-testkit | 兼容（宽松） |
| gpui-kit | 0.10.0 | Apache-2.0 | ct-ui | 兼容（宽松） |
| gpui-rich | 0.1.0-pre.3 | Apache-2.0 OR MIT | ct-editor | 兼容（宽松） |
| png | 0.18.1 | MIT OR Apache-2.0 | ct-editor | 兼容（宽松） |
| printpdf | 0.14.0 | MIT AND BSD-3-Clause | ct-export | 兼容（宽松） |
| quick-xml | 0.43.0 | MIT | ct-export, ct-format, ct-import, ct-storage, ct-testkit, ct-ui | 兼容（宽松） |
| rusqlite | 0.44.0 | MIT | ct-import, ct-storage, ct-testkit | 兼容（宽松） |
| serde | 1.0.230 | MIT OR Apache-2.0 | ct-testkit | 兼容（宽松） |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | ct-testkit, ct-bench | 兼容（宽松） |
| sevenz-rust2 | 0.30.0 | Apache-2.0 | ct-storage | 兼容（宽松） |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | ct-export, ct-import, ct-storage, ct-testkit | 兼容（宽松） |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | ct-cli, ct-export, ct-import, ct-search, ct-storage, ct-testkit | 兼容（宽松） |
| thiserror | 2.0.24 | MIT OR Apache-2.0 | ct-cli, ct-core, ct-export, ct-format, ct-import, ct-search, ct-storage, ct-ui | 兼容（宽松） |
| tracing | 0.1.45 | MIT | ct-editor | 兼容（宽松） |

- 未采用的 workspace 基线条目：`tracing-subscriber 0.3.24`、`chrono 0.4.46`（workspace
  manifest 声明但无成员使用），不计入直接依赖。

### 3.2 传递闭包分类（755 个 registry 包，C2 §2.3 独立复核）

- 宽松/其他兼容：748；按 Linux 实际链接路径判定的标记包 7：

| Crate | Version | License 表达式 | 反向链 / target 门控 | Linux 发货路径判定 |
| --- | --- | --- | --- | --- |
| cbindgen | 0.28.0 | MPL-2.0 | `gpui-pre-apple` build-dep，`cfg(any(target_os="macos", target_os="ios"))` | **不在 Linux 构建图**（目标门控关闭），无 Linux 链接义务 |
| dwrote | 0.11.5 | MPL-2.0 | `zed-font-kit`，`cfg(target_family="windows")` | **不在 Linux 图**（Windows 门控关闭） |
| option-ext | 0.2.0 | MPL-2.0 | `dirs-sys → dirs → zed-font-kit`，无条件依赖 | **在 Linux 运行时图**；MPL-2.0 文件级弱 copyleft，与 GPL-3.0-or-later 可组合；保留 MPL 源码声明与文件级源码可得义务 |
| r-efi | 5.3.0 / 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | `getrandom`，`cfg(all(target_os="uefi", backend="efi_rng"))` | **不在 Linux 图**（UEFI 门控关闭）；即使入图可取 MIT/Apache 选项，LGPL 选项勿选用 |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 | `serde_urlencoded`（运行时）；`zmij` dev-dep | 在 Linux 运行时图；`BSL-1.0` = Boost Software License 1.0（OSI 认可宽松许可），两选项均宽松、GPL-3.0 兼容（m-1 纠错） |
| self_cell | 1.3.0 | Apache-2.0 OR GPL-2.0-only | `cosmic-text`（运行时，gpui 文本栈）；`rusqlite` dev-dep | 在 Linux 运行时图；**按 Apache-2.0 选项发货**；GPL-2.0-only 选项与 GPL-3.0-or-later 单向不兼容，不得选用 |

- 许可证元数据：755 个传递包 license 字段均有值（0 缺口，metadata 独立复核）；direct 16 个
  无缺失。无 AGPL/SSPL、无第三方 GPL-3.0-only/GPL-2.0-only 无条件入图；12 个 `GPL-3.0-or-later`
  包即首方 workspace 成员自身。C2 §2.3 发货路径结论随 `review-T7.1-C2.md` 归档。

### 3.3 M6 依赖边界复核

- M6 新增首方 workspace 成员 `ct-bench` 与 `ct-ui → ct-import/ct-export` 内部 path 依赖；
  **未引入新三方 crate**。`ct-bench` 复用既有 workspace 直接依赖 `serde_json`（非 M6 新引入；
  C1 MINOR 3 措辞纠错）。`gate-M6.md` §2 与本批 metadata 一致。
- 上游 CherryTree C++ 仅作规格/oracle 引用；文档引用片段标注文件与行号（D5），无逐行翻译入库。

### 3.4 根许可证一致性

- 根 `LICENSE` 已由 A0 提交 `9faf8683` 补齐：GPL-3.0 全文（674 行，35,147 B），与工作区
  `package.license = GPL-3.0-or-later` 一致；C2 M-1（根许可证缺失）已闭环。
- `packaging/deb/copyright` 登记上游版权人 `2009-2025 Giuseppe Penone`、`Evgenii Gurianov`，
  License GPL-3.0-or-later；**缺 Rust 重实现作者署名行**（C2 m-2）：minor，不阻断
  GPL-3.0-or-later 兼容，留 AH 在打包迭代中确认/补登（KD-PKG-02 同批跟进）。

## 4. 记录说明

- 首轮 smoke（`/tmp/ct71-smoke.log`）外层 `timeout 120s` 在冷编译+链接阶段被中止，exit 124；
  应用未启动、无残留；复跑（`smoke2.log`）外层 240s exit 0。冷链接实测约 164s（C2 复核），
  smoke 外层超时建议 ≥240s（m-5），避免把冷编译超时误记为应用早退。L4-a 判定以复跑记录为准。
- `ct-cli` 两条 `unused dependency` 警告为既有 manifest 项（ct-import/ct-search path 依赖），
  非 T7.1 引入，未在本批清理（写域禁止改 Cargo.toml）。
- 本批未跑 `cargo test --workspace` / `bash scripts/check.sh`；L0-a 引用 M6 AV 基线，
  最终完整门禁由 A0 合并后执行。

## 5. OBS 回填（spec §8）

- OBS-01：根 `LICENSE` 已由 A0 `9faf8683` 补齐（GPL-3.0 全文，674 行）；deb copyright 缺
  Rust 作者署名行转 AH 确认（§3.4，minor）。
- OBS-02：直接依赖 license 字段无缺失；传递闭包 755 个 license 字段均有值，0 元数据缺口（C2 独立复核）。
- OBS-03：7 个标记包见 §3.2 Linux 发货路径判定；无 AGPL/SSPL；cbindgen/dwrote/r-efi 不在 Linux
  图，option-ext 按 MPL-2.0 文件级义务，ryu 按 Boost-1.0/Apache 选项，self_cell 按 Apache-2.0 选项。
- OBS-04：`export-diff`、`replay` 子命令缺口已确认（§2 L2-a/L3-a NOT VERIFIED）。

## 6. C1/C2 发现 disposition（第 1 轮修订）

| 编号 | 发现 | 级别 | Disposition |
| --- | --- | --- | --- |
| C1-1 | L2-d 判级偏宽：验收通道 `export-diff` 不存在，69 为替代证据 | MINOR | **已修正**：L2-d 改判 `PASS (equivalent coverage)`，拆分「crate 测试 direct」与「上游规范化 0-diff NOT VERIFIED」 |
| C1-2 | L2-b 判级轻微偏宽：49 无 oracle 佐证 | MINOR | **已修正**：L2-b 改判 `PASS (equivalent coverage)`，区分内部测试通过与上游等价未证 |
| C1-3 | bench「零三方依赖」表述不准（复用既有 serde_json） | MINOR | **已修正**：§3.3/§2 D2-a 改为「未新增三方依赖，bench 复用既有 serde_json」 |
| C1-4 | roundtrip fixture 计数误读为 9/9 exact | MINOR | **已修正**：命令记录/§2 改为 8 exact passed + 1 excluded（SourCherry, KD-15），0 failed |
| C1-5 | oracle 状态口径不一致（harness 路径判定 vs 二进制存在） | MINOR | **已修正**：§2 L1-c/命令 7 统一为「主仓库二进制存在但缺 13 库 exit 127；干净检出 out/ 不存在」 |
| C1-6 | 未采用 workspace 依赖未列全（tracing-subscriber） | MINOR | **已修正**：§3.1 未采用清单补齐 `tracing-subscriber 0.3.24` |
| C1-7 | 全量 license 闭包未由 C1 独立复核 | MINOR | **已闭环**：C2 §2.1 独立跑 `cargo metadata`，767 包、0 license 缺口、0 git/补丁源 |
| C2 M-1 | 根许可证文件缺失 | MAJOR | **已修复**：A0 `9faf8683` 添加根 GPL-3.0 `LICENSE`（674 行） |
| C2 m-1 | ryu `BSL-1.0` 误记为非 OSI | MINOR | **已修正**：§3.2 更正为 Boost Software License 1.0（OSI 认可宽松），两选项均宽松 |
| C2 m-2 | deb copyright 缺 Rust 作者署名行 | MINOR | **转 AH**：minor，不阻断 GPL-3.0-or-later 兼容；打包迭代补登（KD-PKG-02） |
| C2 m-3 | oracle 缺库 exit 127 未在 C2 干净检出独立复现 | MINOR | **已注明**：§2 L1-c 标注沿用 B/KD-PERF-01 记录；环境补齐后现场重跑 `ldd`+启动确认 |
| C2 m-4 | roundtrip 非 exact 夹具备注 | MINOR | **已修正**：同 C1-4，§2/命令 2 注明 1 个已登记夹具不可往返 |
| C2 m-5 | smoke 外层超时口径（冷链接 ~164s） | MINOR | **已修正**：§4/命令 8 注明外层 ≥240s，120s 超时属构建耗时非应用失败 |


## 7. A0 final AV addendum（2026-12-28，合并后统一执行一次）

- 命令：`source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh && bash scripts/check.sh`；日志 `/tmp/ct-m7-check.log`。
- 结果：**exit 0**；依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --check` 通过、`cargo clippy -D warnings` 通过、`cargo test --workspace` **964 passed / 0 failed / 0 ignored（65 test targets）**。
- 说明：未 `source scripts/m4-env.sh` 的裸跑因缺 `-lxkbcommon`/`-lxkbcommon-x11` 链接参数失败（环境前置，非产品缺陷，KD-ENV-01）；按统一 env 复跑全绿。C1/C2 终复核结论：C1 PASS（7 MINOR 闭环，残留 R1 基线引用与 R2 deb 署名转 AH）；C2 PASS（M-1 根 LICENSE 已修复，m-1..m-5 闭环或转 AH）。T7.1 状态 done，`gates.M7` 保持 pending/approved_by=null，待 AH 签字。
