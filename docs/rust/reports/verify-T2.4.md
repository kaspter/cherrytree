# T2.4 验证报告 — roundtrip harness、生成器与 compare 加固

- 分支：`agent/T2.4`（基线 `d9fe0039`；合并 reimpl `f9c05d77` 后经独立 C 审查，最终合并 reimpl `c6e2bf87`；A 规格 `docs/rust/spec/roundtrip.md` v1.0 @ `eda04d27`，A0 审查后补登 `property.failures` 字段）
- 验证时间：2026-12-27；环境：Linux，`CARGO_NET_OFFLINE=true`，所有 cargo 命令 `--offline --locked`
- 结论：**本地 PASS；独立 C 审查 PASS with minors，可合并（0 BLOCKER / 0 MAJOR），已合并 reimpl `c6e2bf87`。harness/生成器/加固/负向契约全绿；既有 compare 10 fixtures 无回归；`roundtrip --all` exit 0，9 passed / 1 excluded / 0 failed。F-01/F-02 临时 blocker 已由 A0 跨切面修复 `fix-ctb-norm` 关闭，历史证据留档于 §4。**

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
| §3.4 不通过处置：记录 pointer/truth/loaded，不过滤/重写/强制 provenance | `PropertyFailure`/`FixtureReport.differences` | 通过；历史 ctx 差异在修复前完整留档（§4），修复后 0 diff |
| §4.1 9 纳入 + 1 排除矩阵 | `unify::discover_fixtures` + `EXCLUDED_FIXTURES` | 一致；排除项带 KD-15 note |
| §5.1 生成器不变量 1–7 | `generator.rs`；`generated_documents_hold_core_invariants` 单测 | 通过；正唯一 id、master 可达无环、offset 范围内、合法表、无 transient Link、无非法 C0、无 KD-05/06 |
| §5.2 G1–G11 覆盖 | `generator.rs` + 覆盖计数 | 通过；计数见 report §3 |
| §5.2.1 SplitMix64 `splitmix64-v1`、seed/case 派生、规模上界、无系统熵源 | `generator.rs`；`splitmix64_is_deterministic_and_well_spread` 单测 | 通过；同 seed/cases 复现一致，seed 0 与默认 seed 覆盖不同 |
| §5.2.2 coverage 聚合字段 | `Coverage`/`accumulate` | 通过；默认 seed 实测计数入报告 |
| §5.3 ct-storage 集成测试 + 测试侧 PRNG 规则 + `#![forbid(unsafe_code)]` | `tests/roundtrip.rs`、`tests/roundtrip_negatives.rs` | 通过；测试侧未引入随机 crate（负向/固定 fixture 用例不需 PRNG） |
| §6.1 F-01 显式探测、stop-the-line | `probe.rs` P1/P2/plain-text 对照 | 通过；探针已翻转断言修复后往返（§3、§4） |
| §6.2 F-02 G11 跨来源×格式、越界拒绝、不强制 provenance | `probe.rs` P4/P8/跨来源归一化 | 通过；跨来源 offset 修复后 `[2,7]→[2,7]`，越界仍被拒 |
| §7.1 H-01 错误结构化 JSON + 三类路径测试 | `compare.rs::compare_fixture_report` + 3 单测 | 通过 |
| §7.2 H-02 N1–N7 投影篡改检出 | `probe.rs` N1–N7 | 通过 |
| §7.2 N8 写侧负向契约 | `tests/roundtrip_negatives.rs` 7 用例 | 通过；命中 MissingMaster/SharedMasterCycle/InvalidAnchorOffset/InvalidTable/Unsupported/InvalidControlChar |
| §7.3 H-03 `is_light` 大小写不敏感 + justification 缺省归 left + 回归向量 | `compare_ctb.rs::table_is_light/truth_justification` + 2 单测 | 通过 |
| §8.3 无新依赖、Cargo.toml/Lock 零改动 | 见 §5 依赖证据 | 通过；无 proptest/rand/getrandom |
| §10.2 禁止路径零改动 | git status 核对 | 通过；未改产品读写逻辑/ct-core/ct-format/ct-export/ct-cli/fixtures/scripts/status/known-diffs |

## 2. 本地测试证据（真实输出摘录）

- `cargo test -p ct-storage roundtrip --offline --locked` → **exit 0**；fixture 回路 `4 passed`，负向契约 `7 passed`，0 failed/0 ignored。
- `cargo test -p ct-storage --offline --locked` → **exit 0**；既有 `194 passed` + 新 `4` + `7` = **205 passed**，0 failed（既有读侧/ctb/ctd/crypt/multifile 写侧无回归）。
- `cargo test -p ct-testkit --offline --locked` → **exit 0**；`test result: ok. 39 passed; 0 failed; 0 ignored`（基线 17 + 新增 22）。
- `cargo run -p ct-testkit --offline --locked -- compare` → **exit 0**；`fixture_count=10, exact=true, difference_count=0`。
- `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps` → **exit 0**；10 fixtures `exact=true`，`difference_count=0`。
- `cargo run -p ct-testkit --offline --locked -- roundtrip --all` → **exit 0**；property `seed=20261227, cases=100, passed=100, failed=0, generator="splitmix64-v1"`；fixtures `passed=9, failed=0, excluded_count=1, exact=true, errors=[]`；`test_документ.ctx` exact、0 diff。
- `cargo run -p ct-testkit --offline --locked -- roundtrip --fixture test_папка` → **exit 0**；`status=passed, exact=true, difference_count=0`。
- `bash scripts/check.sh` → **exit 0**；依赖守卫 / unsafe 守卫 / `cargo fmt --check` / `clippy -D warnings` / `cargo test --workspace` 全绿，末行 `[check] all checks passed`。

复现性抽查：`--seed 0 --cases 100` property 100 passed；覆盖计数与默认 seed 不同（nodes_total 350 vs 353）；默认 seed 两次运行覆盖计数一致。

## 3. 覆盖与探针证据

- 默认 seed 覆盖计数：`nodes_total=353, anchors_total=312, shared_count=47, images_png=29, images_anchor=47, images_latex=34, images_embfile=41, rich_text_span_count=127, tables=104, codeboxes=57, embedded_files=41, bookmarks=74, unicode_cases=72, empty_docs=14`。
- F-01 探针（修复后断言）：P1 单 span 富文本回读 plain_text == `"hello plain world"`；P2 含 `& < > "` 保存 `Ok`、回读 `"a < b & \"c\""`；纯文本节点 ctb 往返无损（含 `<>&"`/中文/emoji）。
- F-02 探针（修复后断言）：Ctb 来源 `[2,7]→[2,7]`；非 Ctb 越界 offset 被拒；Ctd 跨来源 `[2,7]→[2,7]`，读侧归一化扣回锚点序号、无漂移。
- H-02：blob sha256/len、offset、is_light、bookmark、master_id、ctd 文本、错口令/坏字节各有检出断言；加密 ctz 往返树前序一致。

## 4. 历史 blocker（已由 A0 跨切面修复关闭）

**BLOCKER-B1（F-02，`test_документ.ctx`）— 已关闭**。修复前 `load_encrypted → save_encrypted → load_encrypted` 锚点 offset 二次加 `k` 未扣回，出现 6 条差异（现该 fixture 0 diff，仅留档）：

| Pointer | 真值 | 修复前读回 |
| --- | --- | --- |
| `/grids/0/offset` | 49 | 51 |
| `/grids/1/offset` | 51 | 54 |
| `/images/0/offset` | 39 | 40 |
| `/images/1/offset` | 61 | 65 |
| `/images/2/offset` | 79 | 84 |
| `/images/3/offset` | 98 | 104 |

- **历史机理**：非 Ctb 来源写侧走 `R_k=O_k+k`，旧 ctb reader 不扣回 `k`；ctx 容器盖 `storage_kind=Ctx` 触发跨来源路径，读回不扣回 → 锚点 offset 漂移。
- **关闭方式**：A0 跨切面任务 `agent/fix-ctb-norm`（代码 `e1f2c33f`、文档 `bbcad3b4`/`dade1328`，merge reimpl `f9c05d77`）：读侧 `parse_node_markup` 解析富文本、三表按 `(raw ASC, priority)` 合并、`O_k=R_k.saturating_sub(k)` 并校验 `O_k<=text_len`；写侧删除 `storage_kind==Ctb` 桥接与单 span 占位启发式。损坏 markup 落新 `StorageError::Markup`。
- **修复侧独立复核**：`fix-ctb-norm` 经独立 C 审查 **PASS with minors**（报告 `/tmp/ct-fix-ctb-c-review.md`，修复报告 `docs/rust/reports/fix-ctb-normalization.md`）；该结论归属修复任务，不等同于 T2.4 已通过 C 复核。
- **本分支处置**：未删用例/未过滤差异/未改 provenance/未改产品代码；仅把 3 个 F-01/F-02 探针从旧缺陷断言翻转为修复后断言，历史行为在 report §5.3 留档。
- **T2.4 复跑**：合并 `f9c05d77` 后 `roundtrip --all` exit 0，`test_документ.ctx` exact/0 diff。

## 5. 依赖与锁文件 diff（规格 §8.3 / §10.1）

```
git diff --name-only（相对 eda04d27，本分支跟踪文件）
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
- 合并自 reimpl 的 `ctb/read.rs`、`ctb/write.rs`、`fix-ctb-normalization.md`、`verify-T2.1.md` 属修复任务产物，非本分支新增改动。
- 未引入 proptest/rand/getrandom/quickcheck 等随机或测试框架 crate；无 `unsafe`；无外部 7z/7za 子进程；临时目录由 `std::env::temp_dir()` 自管理（testkit lib 目标不可用 dev-dep `tempfile`；ct-storage 测试用既有 regular dep `tempfile`）。

## 6. 残余风险（C 复核已登记，不阻断合并）

1. OBS-3：无系统级 rename/sync/编码器故障注入。
2. OBS-4/6：表格片段不做良构解析，仅 row/cell 子串 + C0 扫描。
3. OBS-5：生成器规模上界 6 节点 / 2 锚点 / 4 层 / 32 标量，未压大文档。
4. MINOR-1：multifile 双份 ctd 渲染/校验原语，漂移风险待后续上提共享原语。
5. MINOR-2：multifile 槽位行首 4 空格前缀，语义比较以投影为准，不要求字节相等。
6. ctb 富文本解析保真度边缘（损坏 markup 落 `StorageError::Markup`、富 span 样式/多块重建）由 fixtures/property 回路与 H-02 探针覆盖；新出现的真实缺陷按 stop-the-line 上报 A0。
7. 未实现 `--case <index>` 单例复跑；以 seed+cases 全量复跑定位。

## 7. 独立 C 复核结论（A0 回填）

- 审查对象：`agent/T2.4 @ 0eabe7ec`（最终合并 reimpl `c6e2bf87`）；隔离 detached worktree `/tmp/ct-av-t24` + 独立 target，`--offline --locked` 独立复跑；完整报告 `/tmp/ct-t24-c-review.md`（约 40 KB，含 schema 实测表、fixture 矩阵、coverage 实测、H 加固表、写域 diff 核查与复现命令）。
- **最终结论：PASS with minors，可合并（0 BLOCKER / 0 MAJOR / 9 MINOR / 7 OBS）**。
- 独立复跑（非引用 B 报告）：`cargo test -p ct-storage --offline --locked` → 205 passed（194 lib + 4 roundtrip + 7 negatives）；`cargo test -p ct-testkit --offline --locked` → 39 passed；`compare` 与 `--with-timestamps` → 10/10 exact、0 diff；`roundtrip --all`（seed 20261227/cases 100）→ exit 0，`passed=9, failed=0, excluded_count=1, exact=true, errors=[]`，property 100/100、`generator="splitmix64-v1"`，coverage 14 项与 §3 逐项一致；`roundtrip --fixture test_папка` → exit 0；`bash scripts/check.sh` → exit 0，workspace 306 passed。
- 独立探针：`--seed 0` 两次字节一致（nodes 350）；`--seed 42` 覆盖不同（nodes 336）；`--cases 200/1000` 分别 200/1000 通过（1000 例 nodes 3426，无 OOM）；`--cases 99/10001/0` 均 exit 1 并返回 JSON 错误；缺失路径/不支持扩展名/损坏 XML/格式不相容四类错误路径均输出结构化 JSON、exit 1；默认 seed 三次运行字节一致；N1/N3/N5 探针经临时探针核实非空泛（验毕已删）。
- 核查通过：写域仅 `ct-testkit/**`、`ct-storage/tests/roundtrip*.rs`、docs；三个 Cargo.toml 与 `Cargo.lock` 零改动；无 unsafe/子进程/baseline 外随机或测试框架 crate；fixtures/scripts/status/known-diffs/ct-core/ct-format 零改动；提交信息全英文；翻转提交 `137e2679..b01c069d` 仅 3 处断言翻转（未删用例、未放宽其他断言，P2 反补 reload 回读校验）；HEAD 的 ctb 产品代码与 fix `e1f2c33f` 逐字节等价；F-01/F-02 历史 blocker 归属 `fix-ctb-norm`（PASS with minors 见 `/tmp/ct-fix-ctb-c-review.md`），T2.4 未冒称通过 C。
- C MINOR 清单（不阻断合并；A0 登记，部分已在本提交后文档/注释清理）：
  - M1 `PropertySummary` 额外序列化 `property.failures` 字段，原 §2.1 冻结 schema/报告未登记 → **A0 已补登 `roundtrip.md` §2.1 示例与字段表**（`Vec<PropertyFailure>`，含 `case/seed/target/storage_kind/differences`），仅文档对齐，无代码行为变更。
  - M2 property 计数回路仅同来源同格式，G11 跨来源组合由 F-02 探针覆盖，矩阵窄于规格 → 后续下迭代补强。
  - M3 ctb/ctx 目标生成器保持纯文本，富 IR 经 ctb 的面靠 3 探针；旧注释“过渡态”已随 fix 过时 → 下迭代评估放开富文本生成。
  - M4 N1/N3/N5 early-return 守卫在锚点缺失时静默通过（当前 fixtures 非空泛）；后续改先断言锚点存在。
  - M5a/b/c：`--all` 与 `--fixture` 同传未互斥报错；非数字 seed/cases 走 clap stderr 裸串 exit 2；excluded 单例退出 1 → 后续硬化。
  - M6 `tests/roundtrip.rs:10-12` 过时注释仍称 F-02 open blocker → **A0 已更新为当前 harness 覆盖说明**（纯注释）。
  - M7 生成器仅前向共享引用、无悬空书签 → 后续下迭代补 G7/G8。
- C OBS（不阻断）：失败提取/repro 细节、性能、临时目录并发等按报告登记；残余风险 §6 七项与 C 复核一致。
- 合并与归属：审查通过后 A0 以 `--no-ff` 合并 `agent/T2.4` 至 reimpl（merge `c6e2bf87`）；A0 后置清理仅 docs（本回填、spec §2.1 补登、known-diffs/status/gate-M2）与测试注释 M6，未改代码行为，随后复跑门禁。
