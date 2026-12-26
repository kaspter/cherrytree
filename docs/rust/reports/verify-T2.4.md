# T2.4 验证报告 — roundtrip harness、生成器与 compare 加固

- 分支：`agent/T2.4`（基线 `d9fe0039`，A 规格 `docs/rust/spec/roundtrip.md` v1.0 @ `eda04d27`）
- 验证时间：2026-12-27；环境：Linux，`CARGO_NET_OFFLINE=true`，所有 cargo 命令 `--offline --locked`
- 结论：**本地 PASS（harness/生成器/加固/负向契约全绿；既有 compare 10 fixtures 无回归）；1 个真实产品缺陷 blocker（F-02 ctx offset 漂移）已 stop-the-line 登记，未绕过；待 C1/C2 独立复核**。

## 1. 规格对照（冻结契约 vs 实现）

| 规格条目 | 实现位置 | 结论 |
| --- | --- | --- |
| §1.1 CLI：`--all/--fixture/--format/--seed/--cases/--with-timestamps` | `ct-testkit/src/main.rs`、`roundtrip/mod.rs` | 一致；`--cases` 下限 100 / 上限 10_000，`--seed 0` 合法，非 u64 解析失败非零退出 |
| §1.2 退出码：全过 0；失败/顶层错误非 0；错误进 JSON | `main.rs`、`roundtrip/mod.rs` | 通过；property/fixture 失败与装配错误分别进 `failures`/`errors` |
| §1.3 既有 `compare` 行为/字段/计数不回归 | `compare.rs`/`compare_ctb.rs` 仅在加固范围内改动 | 通过：compare 与 `--with-timestamps` 均 10 exact 0 diff |
| §2.1 全量 JSON schema 字段顺序/类型 | `roundtrip/mod.rs::RoundtripSummary/PropertySummary/Coverage` | 一致；`schema_version=1`；coverage 字段顺序冻结 |
| §2.2 单 fixture 报告对象 | `FixtureReport` | 字段一致；`error`/`note` 缺省序列化为 `null`（§2.3 选定形态） |
| §2.3 stdout 只出 JSON、错误稳定可解析 | `main.rs` 信封 + `print_json` | 通过；stderr 可留诊断，stdout 仅 JSON |
| §3.1 两条回路投影语义比较、不字节比对、不自证 | `roundtrip/compare.rs`、`mod.rs` | 通过；复用 `project_document` + `diff_values`，未复用 truth walker 作基准 |
| §3.2 N1–N7 归一化 | `project_document`（既有）+ N5 过滤器 `roundtrip/compare.rs` | 通过；时间戳/storage_kind/共享克隆/blob/表示层/master_id/file_name 口径落地 |
| §3.3 豁免 KD-05/06/09/15/18 | 生成器不产不可表达语义；`SourCherry` 排除；blob 外置哈希 | 通过 |
| §3.4 不通过处置：记录 pointer/truth/loaded，不过滤/重写/强制 provenance | `PropertyFailure`/`FixtureReport.differences` | 通过；ctx blocker 差异完整保留（§4） |
| §4.1 9 纳入 + 1 排除矩阵 | `unify::discover_fixtures` + `EXCLUDED_FIXTURES` | 一致；排除项带 KD-15 note |
| §5.1 生成器不变量 1–7 | `generator.rs`；`generated_documents_hold_core_invariants` 单测 | 通过；正唯一 id、master 可达无环、offset 范围内、合法表、无 transient Link、无非法 C0、无 KD-05/06 |
| §5.2 G1–G11 覆盖 | `generator.rs` + 覆盖计数 | 通过；计数见 report §3 |
| §5.2.1 SplitMix64 `splitmix64-v1`、seed/case 派生、规模上界、无系统熵源 | `generator.rs`；`splitmix64_is_deterministic_and_well_spread` 单测 | 通过；同 seed/cases 复现一致，seed 0 与默认 seed 覆盖不同 |
| §5.2.2 coverage 聚合字段 | `Coverage`/`accumulate` | 通过；默认 seed 实测计数入报告 |
| §5.3 ct-storage 集成测试 + 测试侧 PRNG 规则 + `#![forbid(unsafe_code)]` | `tests/roundtrip.rs`、`tests/roundtrip_negatives.rs` | 通过；测试侧未引入随机 crate（负向/固定 fixture 用例不需 PRNG） |
| §6.1 F-01 显式探测、stop-the-line | `probe.rs` P1/P2/plain-text 对照 | 通过；缺陷仍在，未绕过（§5.1 报告） |
| §6.2 F-02 G11 跨来源×格式、越界拒绝、不强制 provenance | `probe.rs` P4/P8/跨来源漂移 | 通过；ctx blocker 登记（§4） |
| §7.1 H-01 错误结构化 JSON + 三类路径测试 | `compare.rs::compare_fixture_report` + 3 单测 | 通过 |
| §7.2 H-02 N1–N7 投影篡改检出 | `probe.rs` N1–N7 | 通过 |
| §7.2 N8 写侧负向契约 | `tests/roundtrip_negatives.rs` 7 用例 | 通过；命中 MissingMaster/SharedMasterCycle/InvalidAnchorOffset/InvalidTable/Unsupported/InvalidControlChar |
| §7.3 H-03 `is_light` 大小写不敏感 + justification 缺省归 left + 回归向量 | `compare_ctb.rs::table_is_light/truth_justification` + 2 单测 | 通过 |
| §8.3 无新依赖、Cargo.toml/Lock 零改动 | 见 §5 依赖证据 | 通过；无 proptest/rand/getrandom |
| §10.2 禁止路径零改动 | git status 核对 | 通过；未改产品读写逻辑/ct-core/ct-format/ct-export/ct-cli/fixtures/scripts/status/known-diffs |

## 2. 本地测试证据（真实输出摘录）

- `cargo test -p ct-storage roundtrip --offline --locked` → **exit 0**；fixture 回路 `4 passed`，负向契约 `7 passed`，0 failed/0 ignored。
- `cargo test -p ct-storage --offline --locked` → **exit 0**；既有 `186 passed` + 新 `4` + `7`，0 failed（既有读侧/ctb/ctd/crypt/multifile 写侧无回归）。
- `cargo test -p ct-testkit --offline --locked` → **exit 0**；`test result: ok. 39 passed; 0 failed; 0 ignored`（基线 17 + 新增 22）。
- `cargo run -p ct-testkit --offline --locked -- compare` → **exit 0**；`fixture_count=10, exact=true, difference_count=0`。
- `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps` → **exit 0**；10 fixtures `exact=true`，`difference_count=0`。
- `cargo run -p ct-testkit --offline --locked -- roundtrip --all` → **exit 1**（blocker 项，见 §4）；property `seed=20261227, cases=100, passed=100, failed=0, generator="splitmix64-v1"`；fixtures `passed=8, failed=1, excluded_count=1, errors=[]`。
- `cargo run -p ct-testkit --offline --locked -- roundtrip --fixture test_папка` → **exit 0**；`status=passed, exact=true, difference_count=0`。
- `bash scripts/check.sh` → **exit 0**；依赖守卫 / unsafe 守卫 / `cargo fmt --check` / `clippy -D warnings` / `cargo test --workspace` 全绿，末行 `[check] all checks passed`。

复现性抽查：`--seed 0 --cases 100` property 100 passed；覆盖计数与默认 seed 不同（nodes_total 350 vs 353）；默认 seed 两次运行覆盖计数一致。

## 3. 覆盖与探针证据

- 默认 seed 覆盖计数：`nodes_total=353, anchors_total=312, shared_count=47, images_png=29, images_anchor=47, images_latex=34, images_embfile=41, rich_text_span_count=127, tables=104, codeboxes=57, embedded_files=41, bookmarks=74, unicode_cases=72, empty_docs=14`。
- F-01 探针：P1 单 span 富文本丢字（`loaded != "hello plain world"`）；P2 含 `& < > "` 命中写侧 markup 错误；纯文本节点 ctb 往返无损（含 `<>&"`/中文/emoji）。
- F-02 探针：Ctb 来源 `[2,7]→[2,7]`；非 Ctb 越界 offset 被拒；Ctd 跨来源 `[2,7]→[2,8]` 漂移钉住。
- H-02：blob sha256/len、offset、is_light、bookmark、master_id、ctd 文本、错口令/坏字节各有检出断言；加密 ctz 往返树前序一致。

## 4. Blocker 登记（stop-the-line，A0 决策项）

**BLOCKER-B1（F-02，`test_документ.ctx`）**：`load_encrypted → save_encrypted → load_encrypted` 锚点 offset 二次加 `k` 未扣回，6 条差异：

| Pointer | 真值 | 读回 |
| --- | --- | --- |
| `/grids/0/offset` | 49 | 51 |
| `/grids/1/offset` | 51 | 54 |
| `/images/0/offset` | 39 | 40 |
| `/images/1/offset` | 61 | 65 |
| `/images/2/offset` | 79 | 84 |
| `/images/3/offset` | 98 | 104 |

- 输入：fixture `test_документ.ctx`，口令 `7zr`；seed/case 不适用（fixture 回路）。
- 期望：读回锚点归一化 offset 与源模型一致；实际：非 Ctb 来源写侧走 `R_k=O_k+k`，ctb reader 不扣回 `k`，ctx 容器盖 `storage_kind=Ctx` 触发跨来源路径。
- 处置：未删用例/未过滤差异/未改 provenance/未改产品代码；harness 如实输出 `status=failed` + 完整 `differences`，exit 非 0。
- 根治：读取器补齐 offset 归一化后撤销 F-01/F-02 两处过渡桥接（归后续读取器加固任务，不在本任务写域）。

## 5. 依赖与锁文件 diff（规格 §8.3 / §10.1）

```
git diff --name-only（跟踪文件）
  crates/ct-testkit/src/compare.rs
  crates/ct-testkit/src/compare_ctb.rs
  crates/ct-testkit/src/lib.rs
  crates/ct-testkit/src/main.rs
新增（未跟踪，写域内）
  crates/ct-testkit/src/roundtrip/{mod,generator,compare,probe}.rs
  crates/ct-storage/tests/roundtrip.rs
  crates/ct-storage/tests/roundtrip_negatives.rs
  docs/rust/plan/handoff/T2.4.md
  docs/rust/reports/T2.4.md
  docs/rust/reports/verify-T2.4.md
```

- `crates/ct-storage/Cargo.toml`、`crates/ct-testkit/Cargo.toml`、根 `Cargo.toml`、`Cargo.lock`：**零改动**（`git diff Cargo.lock` 为空）。
- 未引入 proptest/rand/getrandom/quickcheck 等随机或测试框架 crate；无 `unsafe`；无外部 7z/7za 子进程；临时目录由 `std::env::temp_dir()` 自管理（testkit lib 目标不可用 dev-dep `tempfile`；ct-storage 测试用既有 regular dep `tempfile`）。

## 6. 残余风险（交 C 复核）

1. OBS-3：无系统级 rename/sync/编码器故障注入。
2. OBS-4/6：表格片段不做良构解析，仅 row/cell 子串 + C0 扫描。
3. OBS-5：生成器规模上界 6 节点 / 2 锚点 / 4 层 / 32 标量，未压大文档。
4. MINOR-1：multifile 双份 ctd 渲染/校验原语，漂移风险待后续上提共享原语。
5. MINOR-2：multifile 槽位行首 4 空格前缀，语义比较以投影为准，不要求字节相等。
6. F-01/F-02 过渡桥接 latent 缺陷：本批仅固化探测与 blocker，根治依赖后续读取器加固。
7. 未实现 `--case <index>` 单例复跑；以 seed+cases 全量复跑定位。

## 7. 独立 C 复核结论（A0 回填）

- 待 C1/C2 隔离 worktree 复跑 §2 命令并核对 §1 对照表、§5 依赖证据、§4 blocker 最小复现；本批不合并 reimpl、不改 status/known-diffs/fixtures/Cargo.*。
