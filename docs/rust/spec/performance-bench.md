# T6.6 性能基准规格（M6 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 Rust 侧四个性能场景（大文档打开、万节点树构建/遍历、内容搜索、保存）的可复现输入、采样与指标口径、零三方依赖 harness、输出布局与 PASS/FAIL 判据；对照原版（oracle）基线。
> 阶段边界：本文件是 **A 阶段规格**；T5.12 文档桥、ct-storage 写出接口在落地中，场景入口以 `[T5.12-ALIGN]` / `[T1.2-ALIGN]` 标注。本任务不改产品代码、不新增三方依赖、不改 Cargo.lock。
> 关联规格：`acceptance.md`（性能层：不慢于基线 20%，D2）、`core-model.md`（Document/树 API）、`search.md`（搜索 API）、`ctb-schema.md` / `ctd-schema.md`（读写后端）。

## 1. 范围与边界

### 1.1 本任务覆盖

| 场景 |  Rust 侧入口（冻结口径，签名以落地为准） | 上游对照 |
| --- | --- | --- |
| S1 大文档打开 | `ct_storage::ctb::read::load_ctb(&path)` / `ctd::read::load_ctd`（`CtbLoadResult.document` / `CtdLoadResult.document`） | 原版打开同一 `.ctb` / `.ctd` |
| S2 万节点树构建与遍历 | `Document::create_node/append_child` 构建确定性合成树；`Document::preorder()` / `nodes()` / `children_of()` 遍历 | 原版加载同规模文档后的树遍历 |
| S3 内容搜索 | `ct_search::find_matches(document, query, &SearchOptions)` / `count_matches` | 原版全树查找同一 query |
| S4 保存 | `ct_storage::ctb::write::save_ctb(path, &document)` / `ctd::write::save_ctd`；多文件 `multifile::save_multifile` 可选 | 原版写出同格式文档 |

### 1.2 本任务不覆盖

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| GUI 渲染耗时、树滚动帧率、编辑器重排 | 后续视图波次 | v1 基准只测离线可复现的纯逻辑/存储路径；渲染耗时不在本 harness 度量 |
| 实时/长跑内存增长（30 分钟） | 稳定冒烟（acceptance.md 稳定层） | 本任务只采样单次运行 RSS 峰值，不做长跑 |
| 编译器优化/ profile 调优 | A0 决策 | v1 以当前 `dev` profile 口径测量；release 二进制复用策略见 T6.7 |
| criterion 在线基准报告 | 见 §4.2 降级 | 离线不可得，不作为 v1 阻塞项 |

### 1.3 证据等级

- [H] `REIMPLEMENTATION_PLAN.md:504`（T6.6 四场景与产出物）、`:526`（20% 阈值）；`acceptance.md` 性能层；D2。
- [S] `out/oracle-src/build/cherrytree`（原版可执行文件，10.4 MB，2026-12-26 构建）；`scripts/oracle/build.sh`（上游构建依赖清单）。
- [T] `crates/ct-storage/src/{ctb,ctd,multifile}/{read,write}.rs`；`crates/ct-search/src/matching.rs:590,602`；`crates/ct-core/src/document.rs:144,162,215,258`；`crates/ct-testkit/fixtures/`。

## 2. 基线口径（诚实口径，不伪造）

1. **M0 历史基线缺失**：仓库内没有存档的原版性能基线数据；不虚构历史数值。
2. **现场基线**：在同一台机器（同一 CPU/内核/内存）、同一 fixture 集、同一 query 下，现场运行原版 `out/oracle-src/build/cherrytree` 采集基线；GUI 路径无法 headless 测量的部分（如窗口打开）如实标注为“不可比”，不纳入比率计算。
3. **测量条件固定**：`CARGO_NET_OFFLINE=true`、`CARGO_BUILD_JOBS=1`、共享 target（`scripts/m4-env.sh`）；基准运行时与其他 cargo 构建串行排队（`flock /tmp/ct-cargo.lock`），避免编译竞争污染计时。
4. **阈值不变**：D2 性能预算 = Rust 中位耗时 ≤ 原版基线 × 1.20（放宽 20%）；该阈值为 AH 确认点，本任务不得自行放宽。基线缺失或不可测的场景，判据记 `N/A` 并说明原因，不记 PASS。
5. **Oracle 限制**：原版为 GTK GUI 应用；仅在其 CLI/headless 可复现的路径上对照；GUI 打开/交互耗时列入 OBS-02。

## 3. 场景与输入冻结

### 3.1 输入数据

| 输入 | 来源 | 规模/说明 |
| --- | --- | --- |
| 小样本 fixtures | `crates/ct-testkit/fixtures/` 内现有 `.ctb` / `.ctd` / `.ctx` / `.ctz` | 冒烟模式复用；清单与哈希沿用 testkit 口径 |
| 合成万节点树 | harness 内确定性生成器（固定种子，无随机墙钟） | 10 000 节点：固定树形（深度/分支因子冻结），节点名/正文由种子确定性派生；生成过程计入 S2 构建阶段，不计入遍历阶段 |
| 搜索 query | 固定词表（含命中词与未命中词） | S3 在合成树与 fixture 上各跑；options 取默认 `SearchOptions` |
| 保存路径 | harness 内临时目录（`std::fs::tempfile` 口径或固定临时路径，清理后不留残留） | S4 写临时路径，产物不入库 |

### 3.2 采样规则

- 每场景：预热 1 次（不入统计）；正式采样 `N` 次（默认 N=11，冒烟模式 N=3）；记录每次 wall-clock。
- 指标：**中位耗时**（ms，保留两位小数）；**RSS 峰值**（KiB，见 §4.3）；样本数、最小值、最大值一并入报告。
- 计时用 `std::time::Instant`；不使用 wall-clock 之外的时间源。
- 采样间不重置进程状态以外的全局缓存；Document 实例每轮重建，避免前序样本污染。

## 4. Harness 与依赖决策

### 4.1 决策：零三方依赖 harness（v1 基准）

- 离线核查：`criterion 0.8.2` 本机 registry 缓存缺失、`Cargo.lock` 无条目（`CARGO_NET_OFFLINE=true`），v1 不引入 criterion。
- Harness 纯标准库：`std::time::Instant` 计时、`std::fs` 读 fixture、`std::fs` 解析 `/proc/self/status` RSS、`serde_json`（既有 workspace 依赖，仅用于结果 JSON 输出）。
- 不引入 criterion、criterion-plot 或任何测量/绘图 crate；不新增 unsafe。

### 4.2 criterion 作为联网后事项（不阻塞降级验收）

- 待 A0 批准联网与许可证后，可在后续任务把 harness 升级为 criterion；v1 的中位/RSS 口径与报告字段不变。
- 联网前不得在 `Cargo.toml`/`Cargo.lock` 加入 criterion。

### 4.3 内存指标口径

- RSS 峰值：优先读 `/proc/self/status` 的 `VmHWM`（峰值驻留，KiB）；`getrusage` 需要 FFI（unsafe），v1 不采用。
- 多线程/分配器差异在报告备注；RSS 仅作趋势对照，不做跨版本绝对值判决。

### 4.4 输出布局

- Harness crate：`bench/`（独立目录，crate 名 `ct-bench`）；场景二进制/子命令：`open`、`tree`、`search`、`save`、`all`。
- 是否把 `bench/` 加入 root `[workspace.members]` 由 **A0 批准**；在批准前 harness 可作为离线可运行的独立二进制准备，不强行改 workspace 清单。
- 报告：`docs/rust/reports/perf-report.md`（每场景：输入、样本数、Rust 中位/RSS、oracle 基线中位/RSS、比率、PASS/FAIL/N/A、备注）。
- 机器与环境指纹：CPU 型号、内核、profile、cargo/rustc 版本、采样日期入报告头部。

## 5. 判据（PASS / FAIL / N/A）

| 判定 | 条件 |
| --- | --- |
| PASS | Rust 中位耗时 ≤ oracle 基线中位 × 1.20，且样本数达标、无 panic、RSS 有读数 |
| FAIL | Rust 中位耗时 > 基线 × 1.20；或样本达标但 RSS 缺失；报告须列数值与比率 |
| N/A | 基线不可得/不可比（GUI 路径、原版应用不可 headless）；如实记录阻塞原因，不记 PASS |

- 报告每项必须列出：Rust 中位（ms）、基线中位（ms）、比率（Rust/基线，保留两位小数）、RSS 峰值对比、结论。
- 不可测/不可比场景不得用其他场景数据代替；优化项另立任务，不在基准内夹带。

## 6. 测试与验收命令（预期 exit 0）

> 所有 cargo 前先 `source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh`；单条 cargo 经 `flock /tmp/ct-cargo.lock timeout 2400s` 串行排队；不设私有 `CARGO_TARGET_DIR`；开发期只跑目标包测试，全量 `check.sh` 由 A0 统一。

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
# 冒烟模式（小 N、小 fixture，避免 2400s 锁超时）：harness 退出 0 即过
flock /tmp/ct-cargo.lock timeout 2400s cargo run -p ct-bench -- --smoke
# 完整采样（正式记录入 perf-report.md；完整 N=11）
flock /tmp/ct-cargo.lock timeout 2400s cargo run -p ct-bench -- --all
# harness 自测（纯逻辑：输入生成、采样统计、比率计算）
flock /tmp/ct-cargo.lock timeout 2400s cargo test -p ct-bench --offline --locked
flock /tmp/ct-cargo.lock timeout 2400s cargo fmt --check -p ct-bench
flock /tmp/ct-cargo.lock timeout 2400s cargo clippy -p ct-bench --all-targets --offline --locked -- -D warnings
```

- 判据：冒烟模式 exit 0；自测覆盖合成树生成、采样中位/RSS 解析、比率与 PASS/FAIL 判定；无 unsafe、无 panic/unwrap/expect（测试除外）；未新增三方依赖；产物不入库。

## 7. 写域与禁止项

- 允许：`bench/**`（harness crate、场景子命令、自测）；`docs/rust/spec/performance-bench.md`（B 可回填 OBS）；`docs/rust/plan/handoff/T6.6-A.md`、`docs/rust/reports/perf-report.md`、`docs/rust/reports/T6.6.md`、`docs/rust/reports/verify-T6.6.md`。
- 禁止：改 `crates/ct-core/**`、`ct-storage/**`、`ct-search/**`、`ct-editor/**`、`ct-ui/**`、`ct-testkit/**` 既有实现（基准只能消费其公开 API）；改 `Cargo.toml`/`Cargo.lock`；新增三方 crate；改 fixtures/scripts/status/known-diffs/decisions/blockers；在 harness 中 spawn GUI 或留后台进程；把基准产物/大文件入库。

## 8. 对齐假设与 OBS

- `[T5.12-ALIGN]`：Document 实例在基准中的构造与桥接以落地 API 为准；S1/S4 经由 storage 公开函数，不依赖编辑器视图。
- `[T1.2-ALIGN]`：写出后端当前以 `.ctb`/`.ctd` 为先；多文件/加密容器场景视后端落地进度标 N/A。
- OBS-01：criterion 升级（联网后 A0 批准）；绘图与回归阈值告警。
- OBS-02：GUI 打开/渲染/滚动帧率基准，待视图波次补测。
- OBS-03：release profile 下的耗时与 RSS 口径（当前 dev profile）；T6.7 打包复用 release 二进制后回填。
- OBS-04：合成树规模/分支参数在 perf-report 头部冻结，避免后续改动污染横向对比。
- D-T6.6-01：oracle 是否存在可 headless 运行的 CLI 打开/保存路径需在 B 阶段实测；不可得则该场景记 N/A。
- D-T6.6-02：多文件/加密容器保存场景视后端落地进度标 N/A。

### 8.1 B 阶段回填（2026-12-28，T6.6-B）

- **D-T6.6-01 已实测**：本机原版二进制缺 13 个 GTK3/gtkmm 共享库（启动退出码 127），
  且上游 `ct_main.cc:167-181` 仅 `-S`/`--secondary_session` 选项、`r_app->run` 进 GTK
  主循环，无 headless 离线路径；四场景基线均 N/A，证据见 `docs/rust/reports/perf-report.md` §3。
- **OBS-04 冻结值**：合成树 LCG 种子 `20 261 228`、分支因子 5；formal 10 000 节点、
  smoke 200 节点；S1 fixtures 为 `test_документ.ctb` / `MULTI_NODE_TEST_FIXTURE.ctd`；
  S3 命中 query `cherrytree`（默认 `SearchOptions`）。
- **OBS-03**：当前 harness 口径为 `dev` profile（unoptimized + debuginfo）；release 耗时/RSS
  待 T6.7 打包 release 二进制后复测。
- **D-T6.6-02**：multifile/加密容器保存本批未度量，维持 N/A。
