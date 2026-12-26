# T1.6 复核记录（本地验收 + 独立 AV 回填）

- 被验分支：`agent/T1.6`
- 复核日期：2026-12-27
- 本地验收（B1，worktree `/tmp/ct-t16`，`--offline --locked`）：

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage multifile_read --offline --locked` | 0 | **14 passed, 0 failed**（29 filtered） |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **43 passed, 0 failed**（ctb 8 + ctd 11 + crypt 10 + multifile 14，无回归） |
| 3 | `bash scripts/check.sh` | 0 | `[check] all checks passed`（依赖守卫 / unsafe 守卫 / fmt / clippy `-D warnings` / 全 workspace 测试） |

- 环境：`export PATH="$HOME/.cargo/bin:$PATH"`；cargo 1.101.0 / rustc 1.101.0；无新依赖、无 `unsafe`。

## 独立 AV（C2 回填）

- 结论：待复核（PASS / Blocker / Major / Minor）。
- 被验代码提交：`611176ca`（feat(T1.6)）。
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
