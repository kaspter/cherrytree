# T7.1 Verification Record — Release Audit and Archiving (B 阶段)

- 日期/环境：2026-12-28 16:57 (+08:00)；Linux 6.6.95.bck.4-rc6-amd64 x86_64；
  AMD EPYC 9Y24 96-Core；rustc 1.101.0 (4fe83d837 2026-12-22)；cargo 1.101.0
  (6b5fa4792 2026-12-16)；`CARGO_NET_OFFLINE=true`、`CARGO_BUILD_JOBS=1`、
  共享 target `spikes/gpui_linux/target`、`RUSTFLAGS="-L /tmp/ct-ui-lib"`（`scripts/m4-env.sh`）。
- 基线：`reimpl @ 7b5540c3`；分支 `agent/T7.1-impl`。
- 口径：spec `docs/rust/spec/release-audit.md` §2.2；退出码与计数均来自本次命令输出，
  未执行的命令记 NOT VERIFIED；最终完整 `bash scripts/check.sh` 由 A0 合并后统一跑一次，
  本批未复跑 workspace 全量。
- 日志：`/tmp/ct71-compare.log`、`/tmp/ct71-roundtrip.log`、`/tmp/ct71-selftest.log`、
  `/tmp/ct71-import.log`、`/tmp/ct71-export.log`、`/tmp/ct71-bench-test.log`、
  `/tmp/ct71-bench-smoke.log`、`/tmp/ct71-smoke2.log`（首轮 `/tmp/ct71-smoke.log`
  外层 120s 冷编译超时 exit 124，见 §4 说明）。

## 1. Command record

| # | Command | exit | Result summary | Matrix row |
| --- | --- | --- | --- | --- |
| 1 | `cargo run -q -p ct-testkit --offline --locked -- compare` | 0 | 10 fixtures，`exact: true`，`difference_count: 0`（ctb/ctd/ctx/ctz/multifile 全覆盖） | L1-a |
| 2 | `cargo run -q -p ct-testkit --offline --locked -- roundtrip --all` | 0 | property 100 cases（seed 20261227，splitmix64-v1）100 passed / 0 failed；fixture 9 passed / 0 failed，`exact: true`，errors `[]` | L1-b |
| 3 | `cargo run -q -p ct-cli --offline --locked -- selftest` | 0 | `all 8 checks passed`（version/help/txt_export/html_export/encrypted/conflicts/password_failure/reproducible）；既有 manifest `unused dependency` 警告（ct-import/ct-search，非本批引入） | L2-c |
| 4 | `cargo test -p ct-import --offline --locked` | 0 | 16 suites，**49 passed / 0 failed** | L2-b |
| 5 | `cargo test -p ct-export --offline --locked` | 0 | **69 passed / 0 failed**（含 PDF 14 例；可选 oracle 字节比对因缺运行库按不可用跳过，产品断言未放松） | L2-d |
| 6 | `cargo test -p ct-bench --offline --locked` | 0 | **9 passed / 0 failed**（harness 自测） | D2-a（自测通道） |
| 7 | `cargo run -q -p ct-bench --offline --locked -- --smoke` | 0 | 7 场景 smoke（200 节点，N=3）全部 verdict `N/A`：基线缺失（oracle 二进制不在本 worktree），无 ratio；中位/RSS 已记录 | D2-a（ratio NOT VERIFIED） |
| 8 | `CT_UI_SMOKE_SECONDS=10 timeout 240s bash crates/ct-ui/scripts/smoke.sh` | 0 | 编译完成后 Xvfb 启动 `ct-ui`，存活 10s 未早退，`process alive after 10s: OK`；结束后 `pgrep -x ct-ui` / `pgrep -x Xvfb` 无残留；应用日志/Xvfb 日志无崩溃记录 | L4-a |
| 9 | `cargo metadata --offline --format-version 1` | 0 | 767 packages（755 registry、12 workspace path、0 git）；见 §3 | §4 许可证审计 |
| 10 | `git ls-files out` / 大文件巡检 | 0 | `out/` 无跟踪文件；非白名单（fixtures/data_/spikes）无 >1 MB 入库文件 | §2.2 卫生 |

## 2. Acceptance matrix verdict

| Row | 判定 | 证据 | 说明 |
| --- | --- | --- | --- |
| L0-a 完整 `check.sh`（依赖/unsafe/fmt/clippy/workspace 测试） | **PASS (equivalent coverage)**，A0 final AV pending | M6 最终 AV：`check.sh` 964 passed / 0 failed / 0 ignored（65 targets），exit 0（`gate-M6.md` §3，日志 `/tmp/ct-m6-check.log` 本会话未保留）；本批未复跑全量 | 最终完整门禁由 A0 合并后统一执行一次，本批不冒充已复跑 |
| L0-b 无 unsafe / `#[no_mangle]` / 全 crate root `forbid(unsafe_code)` | **PASS (equivalent coverage)** | `check.sh` unsafe 守卫；workspace `unsafe_code = "forbid"`；本批源码扫描无 `unsafe`/`no_mangle`（写域内无代码改动） | C1 独立复核守卫脚本与扫描结果 |
| L1-a compare 读入 dump 与独立真值 | **PASS (direct)** | 命令 1，exit 0，10 fixtures 0 diff | — |
| L1-b roundtrip 往返属性测试（≥100 例，0 失败） | **PASS (direct)** | 命令 2，exit 0，100 property cases 0 failed，fixture 0 failed | — |
| L1-c 与原版互读（`scripts/oracle/export_check.sh` 打开/导出比对） | **NOT VERIFIED** | `scripts/oracle/` 仅 `build.sh`、`cherrytree.sh`，`export_check.sh` 缺失；`ct-testkit` 无 `export-diff` 子命令；oracle 二进制 `out/oracle-src/build/cherrytree` `ldd` 缺 13 个 GTK3/gtkmm 共享库（`libatkmm-1.6.so.1`、`libcairomm-1.0.so.1`、`libfmt.so.8`、`libgdkmm-3.0.so.1`、`libgiomm-2.4.so.1`、`libglibmm-2.4.so.1`、`libgspell-1.so.2`、`libgtkmm-3.0.so.1`、`libgtksourceview-4.so.0`、`libpangomm-1.4.so.1`、`libsigc-2.0.so.0`、`libuchardet.so.0`、`libxml++-2.6.so.2`），启动 exit 127；上游无 headless CLI 路径 | 环境项 KD-ENV-03/KD-PERF-01；后续：GTK 栈/干净容器就绪后补 oracle 互读与导出 diff（AH/A0） |
| L2-a export-diff 与原版规范化 0 差异 | **NOT VERIFIED** | `ct-testkit` 无 `export-diff` 子命令；`scripts/oracle/export_check.sh` 不存在；oracle 缺运行库 | 等价覆盖：`ct-export` 69 passed（命令 5）；TXT/HTML 清单一致记录见 `gate-M3.md`；oracle 规范化 diff 待环境补齐 |
| L2-b 12 个导入器语义等价、无 panic | **PASS (direct, crate-test 通道)** | 命令 4，exit 0，49 passed / 0 failed；HTML/TXT/MD/Tomboy/Zim/KeepNote/Mempad/IndentedList/Treepad/Leo/RedNotebook/NoteCase | 等价 KD-IM-01..10 见 `known-diffs.md` §4.4 |
| L2-c CLI 选项矩阵自检 | **PASS (direct)** | 命令 3，exit 0，8/8 passed | KD-CLI-01..04 §4.5 |
| L2-d 导出格式 TXT/HTML/PDF/对象 | **PASS (direct, crate-test 通道)** | 命令 5，exit 0，69 passed / 0 failed | KD-TXT/HTML/PDF 条目 §4.2/4.3/4.7 |
| L3-a `replay --all` 操作回放 100% 一致 | **NOT VERIFIED** | `ct-testkit` 无 `replay` 子命令（`main.rs` 仅 `Compare`/`Roundtrip`）；无回放 harness | 等价覆盖：roundtrip 属性循环（L1-b）+ 存储/编辑器集成测试；补 replay 通道归后续波次（A0） |
| L4-a 头less shell 启动存活冒烟 | **PASS (direct)** | 命令 8，exit 0，存活 10s，零残留进程 | 首轮外层 120s 超时 exit 124 为冷编译占用，非应用早退；复跑 exit 0 |
| L4-b 只读渲染走查（视觉） | **ACCEPTED DEV**（M4 走查记录在案）；本会话视觉走查 **NOT VERIFIED** | M4 AH 批准走查：截图 `gate-M4.md` §3（sha256 `62ed0327…4855d6`，1280×900，树侧栏/正文/状态栏可见）；M5/M6 未记录新 GUI 走查 | 预发布需在可用 X 会话补一次视觉走查（AH）；KD-RO-01..12/KD-ED-10 |
| L4-c 可编辑交互冒烟 | **NOT VERIFIED** | M5 编辑器逻辑由单测/集成测试覆盖；GPUI 实体挂载/事件订阅/多选分页走查未做（KD-ED-10） | 等价覆盖：ct-editor/ct-ui 集成测试；预发布交互走查归 AH 环境 |
| D2-a 性能 Rust 中位 ≤ 基线 ×1.20（S1–S4） | **NOT VERIFIED（ratio）**；harness 自测 **PASS (direct)** | 命令 6/7：9 自测 passed；smoke 7 场景基线 N/A、无 ratio；oracle 缺 GTK 运行库且无 headless 路径（KD-PERF-01/02） | 阈值 D2 ×1.20 未放宽；GTK 栈/干净容器就绪后现场补测基线与比率（AH） |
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

- 未采用的基线条目（`[workspace.metadata.ct-dependency-baseline]`）：`chrono 0.4.46` 等，
  不计入依赖。

### 3.2 传递闭包分类（755 个 registry 包）

- 宽松/其他兼容：726；需复核选项的标记包 7：

| Crate | Version | License | 备注 |
| --- | --- | --- | --- |
| cbindgen | 0.28.0 | MPL-2.0 | 弱 copyleft（文件级）；反向链 `gpui-pre-apple`（macOS 目标，Linux 构建目标门控待 C2 复核） |
| dwrote | 0.11.5 | MPL-2.0 | 弱 copyleft；链 `zed-font-kit`（gpui 栈） |
| option-ext | 0.2.0 | MPL-2.0 | 弱 copyleft；链 `dirs-sys` |
| r-efi | 5.3.0 / 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | 三许可，MIT/Apache 选项可用；LGPL 选项勿选用 |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 | Apache 选项可用；BSL 非 OSI 开放，勿选用 |
| self_cell | 1.3.0 | Apache-2.0 OR GPL-2.0-only | Apache 选项可用；GPL-2.0-only 与 GPL-3.0-or-later 单向不兼容，勿选用 |

- 许可证元数据：755 个传递包 license 字段均有值（metadata 无缺失标注）；direct 16 个无缺失。
  无 AGPL/SSPL 包；MPL/LGPL/GPL/BSL 均为「选项许可」或弱 copyleft，建议 C2 在最终打包前
  确认实际链接路径按宽松选项发货。

### 3.3 M6 依赖边界复核

- M6 仅新增首方 workspace 成员 `ct-bench`（零三方依赖）与 `ct-ui → ct-import/ct-export`
  内部 path 依赖；**未引入新三方 crate**（`gate-M6.md` §2 与本批 metadata 一致）。
- 上游 CherryTree C++ 仅作规格/oracle 引用；文档引用片段标注文件与行号（D5），无逐行翻译入库。

### 3.4 根许可证一致性

- 仓库根 **无 `LICENSE`/`COPYING` 文件**（本批实测 `ls LICENSE* COPYING*` 无命中）；
  `packaging/deb/copyright` 登记上游版权人 `2009-2025 Giuseppe Penone`、`Evgenii Gurianov`，
  License GPL-3.0-or-later。工作区 `package.license = GPL-3.0-or-later`。
- 建议补救（A0/AH 决策，不在本批改代码）：根目录补 GPL-3.0 全文或 `COPYING` 链接，并核对
  版权人登记与上游一致。

## 4. 记录说明

- 首轮 smoke（`/tmp/ct71-smoke.log`）外层 `timeout 120s` 在冷编译阶段被中止，exit 124；
  应用未启动、无残留；复跑（`smoke2.log`）exit 0。L4-a 判定以复跑记录为准。
- `ct-cli` 两条 `unused dependency` 警告为既有 manifest 项（ct-import/ct-search path 依赖），
  非 T7.1 引入，未在本批清理（写域禁止改 Cargo.toml）。
- 本批未跑 `cargo test --workspace` / `bash scripts/check.sh`；L0-a 引用 M6 AV 基线，
  最终完整门禁由 A0 合并后执行。

## 5. OBS 回填（spec §8）

- OBS-01：根 `LICENSE`/`COPYING` **缺失**；deb copyright 版权人/许可已核对，根许可证文件待补（§3.4）。
- OBS-02：直接依赖 license 字段无缺失；传递闭包 755 个 license 字段均有值，无元数据缺口记录。
- OBS-03：7 个标记包见 §3.2；无 AGPL/SSPL；MPL-2.0 ×3、LGPL/GPL/BSL 选项各 1–2，需 C2 确认
  发货按宽松选项。
- OBS-04：`export-diff`、`replay` 子命令缺口已确认（§2 L2-a/L3-a NOT VERIFIED）。
