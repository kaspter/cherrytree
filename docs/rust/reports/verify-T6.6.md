# T6.6 验证记录 — 性能基准 harness（B 实现）

- 结论：**B 实现完成；离线门禁结果见 §2**。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T6.6-impl`（基线 `reimpl @ 5fcbc126`，含 A0 接线 `16a05423`）；
  B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；共享 target
  `spikes/gpui_linux/target`，`CARGO_BUILD_JOBS=1`，`RUSTFLAGS=-L /tmp/ct-ui-lib`；
  cargo 经 `flock /tmp/ct-cargo.lock` 串行排队，`timeout 2400s`；复核日期 2026-12-28。
- 复核范围：`bench/**`；`docs/rust/spec/performance-bench.md`（OBS 回填）；
  `docs/rust/reports/perf-report.md`、`T6.6.md`、本文件；`docs/rust/plan/handoff/T6.6.md`。
  未改 ct-core/ct-format/ct-storage/ct-search/ct-editor/ct-ui/ct-testkit、fixtures、scripts、
  status.json、known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M bench/src/main.rs`；`?? bench/src/{fixtures,metrics,scenarios,
  synthetic}.rs`；报告/handoff 文档（见 §4）。`bench/Cargo.toml` 由 `16a05423` 预置，本批未改。
- `Cargo.toml`/`Cargo.lock` 未改；无新三方 crate；依赖仅 ct-core/ct-storage/ct-search/
  serde_json（既有 workspace 依赖）。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新增源文件扫描无 `unsafe`/
  `no_mangle`/FFI。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；出现的 `unwrap_or_else` 均为
  带回退闭包的取值（不 panic）；`std::process` 仅用 `ExitCode` 与 `process::id()`，未 spawn
  子进程、无后台进程、无网络访问。
- 未改被测 crate 实现；harness 只消费 core/storage/search 公开 API。
- 基准产物（临时 ctb/ctd）写到进程临时目录并在退出前清理，未入库；无大 fixture/产物提交。

## 2. 必跑验收（offline + locked，共享 target，flock 串行）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-bench --offline --locked` | 0 | 9 passed; 0 failed（metrics 6：median 奇偶/空集、比率有限/零基线、N/A 基线、缺 RSS FAIL、预算内 PASS/超预算 FAIL；synthetic 3：节点数、确定性指纹一致、遍历完整） |
| 2 | `cargo fmt --check -p ct-bench` | 0 | 干净（`cargo fmt -p ct-bench` 已落盘后复跑） |
| 3 | `cargo clippy -p ct-bench --all-targets --offline --locked -- -D warnings` | 0 | 无告警（修复 `SEED` 数字分组后复跑全绿） |
| 4 | `cargo run -p ct-bench -- --smoke` | 0 | 7 场景全部产出数值与 N/A 判定；200 节点 smoke：S2b 遍历中位 0.18 ms、S3 0.91 ms、S4a 2.76 ms、S4b 1.51 ms |
| 5 | `cargo run -p ct-bench -- --all` | 0 | formal N=11 / 10 000 节点；数值见 `perf-report.md` §4；进程退出前清理临时目录 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-bench。

## 3. 规格矩阵核对（spec §1/§3/§5）

| # | 规格点 | 落地 | 结果 |
| --- | --- | --- | --- |
| S1a | 打开 `.ctb` fixture | `open_ctb` → `load_ctb` | ok |
| S1b | 打开 `.ctd` fixture | `open_ctd` → `load_ctd` | ok |
| S2a | 万节点树构建（计时体含构建） | `tree_build` → `build_tree` | ok |
| S2b | 遍历（构建在计时体外） | `tree_traverse`：setup 建树，op 调 `traverse` | ok |
| S3 | 内容搜索（固定 query，默认 options） | `search` → `count_matches("cherrytree", …)` | ok |
| S4a | 保存 `.ctb` 到临时目录 | `save_ctb` → `storage_save_ctb` | ok |
| S4b | 保存 `.ctd` 到临时目录 | `save_ctd` → `storage_save_ctd` | ok |
| 采样 | 预热 1 次；N=11 / smoke 3；Document 每轮重建 | `measure`：warmup 后采样，每轮 setup 重建 | ok |
| 指标 | 中位/min/max/RSS VmHWM | `metrics.rs`；RSS 解析 `/proc/self/status` | ok |
| 判据 | PASS/FAIL/N/A；基线缺失即 N/A | `verdict()`：None 基线 → NotApplicable | ok |
| 依赖 | 零测量/绘图三方 crate；不引 criterion | 仅既有 workspace 依赖 | ok |

## 4. 写域清单（`git status` 对照）

- `bench/src/main.rs`（CLI、调度、人读表/JSON 输出）
- `bench/src/metrics.rs`、`bench/src/synthetic.rs`、`bench/src/scenarios.rs`、`bench/src/fixtures.rs`
- `docs/rust/spec/performance-bench.md`（§8 OBS 回填）
- `docs/rust/plan/handoff/T6.6.md`
- `docs/rust/reports/perf-report.md`、`docs/rust/reports/T6.6.md`、本文件

## 5. 边界与校验核对

- 基线未伪造：七项基线均 `None`；报告记录缺库清单、退出码 127、上游无 headless 路径证据。
- 比率：基线 N/A 时不计算；PASS 判据要求基线存在、样本达标、RSS 有读数。
- 合成树确定性：固定种子/分支；自测两次生成指纹一致；无墙钟随机、无 `rand` crate。
- 无跨样本污染：setup 每轮重建文档；未跨样本复用 Document 实例。
- 未实现：multifile/加密容器保存（D-T6.6-02）、GUI 渲染/帧率（OBS-02）、长跑内存、
  criterion 报告（OBS-01）、release profile 口径（OBS-03）。

## 6. 未决 / 待 A0 补跑

- [ ] workspace 全量 `cargo test --workspace` 与 `scripts/check.sh`（A0 合并前）。
- [ ] 具备 GTK3/gtkmm 运行栈或干净容器后，现场补测 oracle 基线并回填比率/PASS-FAIL（D-T6.6-01）。
- [ ] release profile 耗时/RSS 复测（OBS-03，随 T6.7 打包二进制）。
- [ ] criterion 升级评估（OBS-01，联网后 A0 批准）。
- [ ] 视图波次补 GUI 打开/渲染/帧率基准（OBS-02）。
