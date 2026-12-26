# T1.6 复核记录（本地验收 + 独立 AV 回填）

- 被验分支：`agent/T1.6`
- 复核日期：2026-12-27
- 本地验收（B1，worktree `/tmp/ct-t16`，`--offline --locked`）：

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage multifile_read --offline --locked` | 0 | **21 passed, 0 failed**（30 filtered；另有 1 个解析器单元测试不匹配过滤词） |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **51 passed, 0 failed**（ctb 8 + ctd 11 + crypt 10 + multifile 22，无回归） |
| 3 | `bash scripts/check.sh` | 0 | `[check] all checks passed`（依赖守卫 / unsafe 守卫 / fmt / clippy `-D warnings` / 全 workspace 测试） |

- 环境：`export PATH="$HOME/.cargo/bin:$PATH"`；cargo 1.101.0 / rustc 1.101.0；无新依赖、无 `unsafe`。

## C1 复核 delta（2026-12-27）

C1 首轮结论 PASS WITH MINORS（无 Blocker），本轮按 F1/F2/F3/F4/F7 收敛：

- F1：兜底分类——仅 `Xml`/`InvalidRoot`/`InvalidUtf8` 等 XML 解析层失败才 header-only 重解析；`InvalidBase64`/`InvalidAnchorOffset` 等语义投影错误直接上抛。新增垃圾 base64、offset 越界两个“不兜底”测试；`SourCherry` 仍兜底成功。
- F2：新增逃逸节点目录 `UnsafeNodeDir`、非普通文件（目录）blob 候选 `UnsafeBlob` 两个 tempdir 测试。
- F3：`parse_i64_opt` 严格十进制，拒绝尾随非数字/小数/超范围，不部分消费、不 clamp；补单元测试与两个 CSV 用例。
- F4：全树已见 id 集合检出跨目录重复（目录 id / XML unique_id），返回 `DuplicateNodeId`；补跨目录重复测试。
- F7：生产路径 `expect` 改为 `ok_or` 错误返回。

本轮本地验收：上表三项全部 exit 0；clippy `-D warnings` 无告警。

## 独立 AV（C2 回填）

- 结论：待复核（PASS / Blocker / Major / Minor）。
- 被验代码提交：`611176ca`（feat(T1.6)）；C1 delta 修复 `f27eaacb`（fix(T1.6)）。
- 复核方式建议：独立 detached worktree + 全新 `CARGO_TARGET_DIR` + `CARGO_NET_OFFLINE=true`，复跑上表三项；对照任务卡冻结接口与错误矩阵抽查：
  1. 写域合规：仅 `ct-storage/src/multifile/**`、`ct-storage/src/lib.rs` 一行、本批文档；未改 ct-core/ct-format/ct-testkit/fixtures/`Cargo.toml`/`Cargo.lock`/门禁。
  2. 接口冻结：`load_multifile(path)` → `Result<MultifileLoadResult, MultifileError>`；`MultifileLoadResult.document`；`storage_kind == Some(MultiFile)`；错误类型 `Error + Send + Sync + 'static`。
  3. 语义：`test_папка` 10 节点与树顺序、共享 10↔5 data/content 相等、书签 [1,2]、blob 字节/offset；`SourCherry` 兜底 readonly + `PARSING ERROR`。
  4. 安全边界：符号链接节点目录/Blob、canonical 越界、非法 sha256、缺失 blob、缺 master、共享环、重复 id 均报错；生产路径只读不写。
  5. 复用边界：`ctd/**` 未改；ctd 解析的 eager missing-master 不得在 multifile 路径提前触发。

## Findings

- Blocker：待 C2。
- Major：待 C2。
- Minor：待 C2。
