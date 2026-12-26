# T1.7 验证记录（本地 B2 门禁 + 独立 C2/AV 复核）

- 结论：**PASS with minors**（本地无 Blocker / Major / Minor 代码问题；独立 C2/AV 复核 §5 结论 PASS with minors，无 BLOCKER、无 MAJOR，可合并）
- 被验分支：`agent/T1.7`（rebase 到 `reimpl` @ `0f7d2140`）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true` 等价环境；复核日期 2026-12-27
- 复核范围：`crates/ct-testkit/**`、`crates/ct-testkit/Cargo.toml`、`Cargo.lock`；未改 `ct-core`/`ct-format`/`ct-storage`/fixtures/门禁脚本

## 1. 写域与合规

`git status --short` 改动限于 `crates/ct-testkit/**`、测试清单与锁文件、本任务报告/handoff/verify 及 canonical-dump §7/§8.1 口径修订。

- 生产依赖：仅新增 workspace 本地 `ct-format = { path = "../ct-format" }`；`tempfile = { workspace = true }` 为 `[dev-dependencies]`，不进生产链路。
- `unsafe`：workspace `unsafe_code = "forbid"` 与 crate root `#![forbid(unsafe_code)]` 生效；unsafe 守卫通过，无 `unsafe`/`no_mangle`。
- 未引入 baseline 外三方生产依赖；`cargo fmt --all --check` 与 `cargo clippy --workspace --all-targets -- -D warnings` 通过。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-testkit --offline --locked` | 0 | **17 passed, 0 failed, 0 ignored** |
| 2 | `cargo run -p ct-testkit --offline --locked -- compare` | 0 | `schema_version=1`、`with_timestamps=false`、`fixture_count=10`、`exact=true`、`difference_count=0` |
| 3 | `cargo run -p ct-testkit --offline --locked -- compare --fixture test_папка` | 0 | `multifile`、`exact=true`、`difference_count=0` |
| 4 | `cargo run -p ct-testkit --offline --locked -- compare --fixture SourCherry` | 0 | `multifile`、`exact=true`、`difference_count=0` |
| 5 | `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps` | 0 | 10 个 fixture 全部 exact，`difference_count=0` |
| 6 | `bash scripts/check.sh` | 0 | `[check] all checks passed`：依赖守卫 OK、unsafe 守卫 OK、fmt OK、clippy `-D warnings` OK、`cargo test --workspace` 全绿 |

全量汇总 fixture 清单（字节序，全部 exact）：`7zr.ctz`、`MULTI_NODE_TEST_FIXTURE.ctd`、`SourCherry`、`mimetype_ctb.ctb`、`test_pdf_unicode_link.ctd`、`test_документ.ctb`、`test_документ.ctd`、`test_документ.ctx`、`test_документ.ctz`、`test_папка`。

## 3. 规格/实现对照抽查

| 检查项 | 规格（canonical-dump v1.0） | 实现位置 | 实测 |
| --- | --- | --- | --- |
| `.ctb` master_id NULL 保留 | §2.7/§4.5：NULL→`null`，缺列→0，0→0，>0→原值；NULL 与 0 不等价 | `compare_ctb::truth_master_id` | 单测 `children_master_id_null_is_preserved`：8 行 NULL→`null`，节点 5→`0`，节点 10→`5`；`mimetype_ctb.ctb` 5 行→`0` |
| `.ctx` 真值来源 | §7：`extract_encrypted(bytes)` 内层独立 SQLite，只解密不加载模型 | `compare_crypt::compare_ctx` | `test_документ.ctx` exact；真值读暂存内层字节 SQLite，加载侧 `load_ctb` 同一内层字节投影 |
| `.ctz` 真值 | §7：明文 `.ctd` XML truth；`7zr.ctz` 解密字节 XML truth | `compare_crypt::compare_ctz` | `test_документ.ctz`、`7zr.ctz` exact |
| 多文件目录 walker | §7：`subnodes.lst`/`bookmarks.lst`/`node.xml`/sha256 blob；共享节点 clone 排除；header-only 兜底 | `compare_multi::truth_multifile_document` | `test_папка` exact（共享节点 10 `master_id=5`，节点 5 的 codebox/grid/png/embfile/latex/anchor 锚点对齐）；`SourCherry` 兜底 exact |
| 兜底语义 | T1.6 冻结：头部属性保留、`readonly=1`、正文 `PARSING ERROR` | `compare_multi::fallback_node` + 单测 `sourcherry_header_fallback_semantics` | 节点 `name="ChatGPT"`、`txt="PARSING ERROR"`、`is_readonly=true` |
| 报告 schema | §9.1/§9.2：单 fixture 五字段 + 可选 `error`；汇总字段顺序固定 | `compare::CompareReport`、`unify::SummaryReport` | 全量 JSON 字段顺序与计数符合；错误条目 `difference_count=0`、`differences=[]` |
| 负向检出 | 任务卡步骤 6：多文件真值独立可检出篡改 + 一个 ctb 字段篡改 | `multifile_truth_tamper_is_detected`、`ctb_truth_field_tamper_is_detected` | 两测试 PASS，差异指针落在 `/name` |
| 时间戳归一化 | §5：默认 `<TS>`，`--with-timestamps` 保留原值 | `unify::timestamp_json` | `--with-timestamps` 全量 10 fixtures exact |

## 4. 独立真值与产物核对

- `.ctb` 真值连接为只读 `SQLITE_OPEN_READ_ONLY`，不经过 `ct-storage::ctb` 读取器；加载侧 `load_ctb` 的 `RawTables` 与真值走同一 `project_ctb_raw`，两侧 RawCell 口径一致。
- 多文件真值不调用 `ct_storage::multifile`：目录索引、书签、节点 XML、blob 哈希均由 walker 独立解析；篡改副本测试中真值读原始目录、加载侧读篡改副本，差异可复现。
- `.ctx` 内层 SQLite 暂存文件由 `ScratchGuard` 离开作用域删除；无归档条目名落盘。

## 5. 独立 C2/AV 复核（2026-12-27）

- 被验提交：`agent/T1.7` @ `cdf964b3`（基于 `reimpl` @ `0f7d2140`）；代码提交 `98195ec5`。
- 环境：干净 detached worktree `/tmp/ct-av-t17` @ `cdf964b3` + 全新 `CARGO_TARGET_DIR=/tmp/ct-av-t17-target`，`CARGO_NET_OFFLINE=true`，cargo/rustc 1.101.0，全部 `--offline --locked`。
- 验收复现（exit 均 0）：`cargo test -p ct-testkit --offline --locked` **17 passed / 0 failed**；`cargo run -p ct-testkit --offline --locked -- compare` **fixture_count=10, exact=true, difference_count=0**；`--with-timestamps` 全量 0 diff；10 个单 fixture 全 exit 0；`bash scripts/check.sh` `[check] all checks passed`。
- 独立验证：Python 直读 SQLite/XML 复核 `master_id` NULL 映射（8 行→`null`、node5→0、node10→5）、anchor 归一化向量（ctb node5 `28,38,47,48,57,74,92`；MULTI node2 `18,27,36`）、blob/bookmark；探针副本负向用例（master_id null、blob sha/len、offset、is_light、bookmark 缺失）全 PASS；真值独立性、写域、依赖、安全边界均通过。
- 结论：**PASS with minors（无 BLOCKER、无 MAJOR），可合并**。
- C2 findings（MINOR/OBS，不阻塞，记入后续跟踪）：M-1 单 fixture 加载错误未产出带 `error` 的 CompareReport JSON（stderr 裸串）；M-2 负向单测仅固化 `/name` 篡改，blob/offset/is_light/bookmark/clone/ctd/ctx/ctz 篡改未固化；M-3 ctb 真值 `is_light` 未识别 `"true"`、justification 空值未回退 `left`（当前 fixtures 未触发）；M-4 路径归一化 `<TMP>`/`<ABS>` 未实现（当前 fixtures 无绝对路径）；M-5 折叠 anchor 的 `link` 未输出 `"state:coll"`（无 fixture）；M-6 目录列表哈希/`CanonicalDump` 信封未接入 compare（spec §8.1/§12 已标未决）；M-7 旧 `list`/`hash` CLI 子命令移除（无内部调用方）；M-8 模型投影 `master_id None→0`（模型层不区分 NULL/0，无 diff）；O-1 status.json 由 A0 合并后置 done。
- 详情：`/tmp/ct-t17-c2-review.md`。
- 后续文档提交仅修正 `canonical-dump.md` §5.2/§5.3 SQLite 锚点排序表述（按原始 offset ASC 稳定排序，同 offset 再按 codebox→grid→image 优先级，与实现/实测一致）并回填本复核记录，未改代码/测试。

## 5.1 Findings

- Blocker：无。
- Major：无。
- Minor：见 C2 M-1～M-8（不阻塞合并）。
- 说明（非缺陷）：
  1. `source_sha256` 目录列表哈希（§8.2）属 `CanonicalDump` 信封口径，未回填 `CompareReport`（§8.1/§9.1 明确不强制）。
  2. 多文件外部 blob 真值按 64 hex 哈希在节点目录定位，与 T1.6 加载器同口径；锚点/LaTeX 忽略 `sha256sum`。
  3. 目录索引 id 用于定位节点目录；fixture 中目录名与 XML `unique_id` 一致，与 T1.6 行为一致。

## 6. 复现步骤

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd <repo>
git switch agent/T1.7
export CARGO_NET_OFFLINE=true

cargo test -p ct-testkit --offline --locked
cargo run -p ct-testkit --offline --locked -- compare
cargo run -p ct-testkit --offline --locked -- compare --fixture test_папка
cargo run -p ct-testkit --offline --locked -- compare --fixture SourCherry
cargo run -p ct-testkit --offline --locked -- compare --with-timestamps
bash scripts/check.sh
```

独立 C2 复核建议在干净 detached worktree + 全新 `CARGO_TARGET_DIR` 下重跑上述命令。

## 7. 复核产物

- 本记录：`docs/rust/reports/verify-T1.7.md`；任务报告 `docs/rust/reports/T1.7.md`；交接 `docs/rust/plan/handoff/T1.7.md`。
