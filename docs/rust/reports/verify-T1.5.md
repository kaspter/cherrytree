# T1.5 独立复核（C2，干净 worktree 离线验证）

- 结论：**PASS**（无 Blocker / Major / Minor 代码问题）
- 被验分支：`agent/T1.5`
- 被验代码提交：`c68e8dc7`（`feat(T1.5): implement read-only encrypted container loader`）
- 基线提交：`99983a92`（`chore(T1.5): mark T1.5 in progress`，仅任务卡与 `status.json`）
- 复核方式：独立 detached worktree `/tmp/ct-av-t15` @ `c68e8dc7`，全新 `CARGO_TARGET_DIR=/tmp/ct-av-t15-target`，`CARGO_NET_OFFLINE=true`，测试命令 `--offline --locked`
- 复核日期：2026-12-27

## 1. 写域与合规

`git status --short --branch`：`## HEAD (no branch)`（工作树干净）；HEAD = `c68e8dc7`。

改动范围（相对 `99983a92`）：

```
Cargo.toml
Cargo.lock
crates/ct-storage/Cargo.toml
crates/ct-storage/src/lib.rs
crates/ct-storage/src/crypt/mod.rs
crates/ct-storage/src/crypt/read.rs
docs/rust/spikes/sevenz-aes.md
docs/rust/spec/crypt-container.md
```

- 写域判定：**合规**。仅 `ct-storage/src/crypt/**`、`ct-storage` 清单/`lib.rs`、根 `Cargo.toml`/`Cargo.lock`（依赖提升）与 spike/spec；未改 fixtures、`ctb`/`ctd` 实现、`ct-testkit`、`ct-core`、门禁脚本或其他 crate。
- 依赖：`ct-storage` 直接依赖仅新增 `sevenz-rust2 = "=0.30.0"`（`default-features = false, features = ["aes256"]`）与 `tempfile = "=3.27.0"`（均来自 baseline）；`cargo tree -p ct-storage` 确认 `sevenz-rust2` 仅带 `aes 0.9.4`/`cbc 0.2.1`/`lzma-rust2 0.27.0`/`sha2 0.11.3`，未启用 `compress`/`bzip2`/`ppmd`；`sha2` 与工作区既有 `0.11.3` 统一，无重复 major。
- 未采用项 `sevenz-rust 0.6.1` 与已提升的 `sevenz-rust2`/`tempfile` 已从根 `Cargo.toml` metadata baseline 移除；`cargo fmt --check` 通过。
- `unsafe`：workspace `unsafe_code = "forbid"` 与 `ct-storage/src/lib.rs` `#![forbid(unsafe_code)]` 生效；`scripts/check.sh` unsafe 守卫通过，无 unsafe 代码。
- 生产代码仅使用 `sevenz_rust2::ArchiveReader`、`Password`、`tempfile::NamedTempFile`，无外部进程/`7za` 调用、无归档条目名落盘；`.ctx` 仅匿名临时文件承载 SQLite 读取。

## 2. 必跑验收（干净 worktree，全新 target，offline+locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage crypt_read --offline --locked` | 0 | **10 passed, 0 failed**（19 filtered） |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **29 passed, 0 failed**（ctb 8 + ctd 11 + crypt 10）；无回归 |
| 3 | `CARGO_NET_OFFLINE=true bash scripts/check.sh` | 0 | `[check] all checks passed`：依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --all --check` OK、`cargo clippy --workspace --all-targets -- -D warnings` OK、`cargo test --workspace` 全绿 |

`ct-storage` 全量输出关键行：`test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.42s`。
`check.sh` 尾行：`[check] all checks passed`（workspace 含 ct-core 35、ct-format 27、ct-storage 29、ct-testkit 9 等既有测试全部通过）。

## 3. 规格/实现对照抽查

| 检查项 | 规格（crypt-container.md v1.0） | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 外层扩展名与容器类型 | `.ctx`/`.ctz`，ASCII 大小写不敏感；非法在打开前拒绝 | `container_kind_for_path`、`extract_encrypted` 入口 | 单测 `crypt_read_container_kind_is_case_insensitive`、`crypt_read_rejects_unsupported_extension_before_io` PASS |
| 单一普通文件条目 | `files.len()==1`、非目录、`has_stream()` | `validate_single_entry` | 三份 fixture 均单条目；代码路径返回 `UnexpectedEntryCount`/`InvalidEntry`；无多条目 fixture 可构造，逻辑静态复核通过 |
| 内层扩展名匹配 | `.ctx`→`ctb`、`.ctz`→`ctd` | `validate_single_entry` | `crypt_read_rejects_inner_extension_mismatch`（ctz 归档改名 .ctx）PASS |
| 大小上限 | 声明大小与 `take(limit+1)` 双重限制；512 MiB | `MAX_EXTRACTED_BYTES` + `extract_encrypted` | 单位复核：`512*1024*1024 = 536870912` 字节，`take` 上限 +1；超限路径返回 `SizeLimitExceeded`。未构造 512MiB 大归档（资源限制），代码路径审阅通过 |
| 解码内存上限 | 512 MiB，显式传给 `new_with_memory_limit` | `MAX_DECODER_MEMORY_KIB` + `ArchiveReader::new_with_memory_limit` | 参数为 `512*1024` KiB；默认无限上限被覆盖 |
| 错误密码 | 合并且不产出 `ExtractedCrypt` | `for_each_entries` → `map_sevenz_error` | 三份 fixture `wrongpassword` 均 `BadPasswordOrCorrupt` PASS |
| 空密码 | 返回 `PasswordRequired` | `map_sevenz_error` | `crypt_read_empty_password_requires_password` PASS |
| 非 7z | `NotArchive` | `BadSignature` 映射 | `crypt_read_rejects_non_archive_bytes`（64 个 0 字节）断言 `NotArchive` PASS |
| 内层加载 | ctz `parse_ctd_bytes`；ctx 匿名临时文件 + `load_ctb`；存储种类 Ctx/Ctz | `load_encrypted` | 见 §4，三项通过的文档级比对 |
| 临时文件 | `NamedTempFile`，不落归档条目名，离开作用域删除 | `load_encrypted` | 代码审阅通过；测试运行后无残留（`tempfile` crate 语义） |

## 4. 独立真值与产物核对（spike 交叉库 + Python sqlite3/XML）

- **交叉库一致性**：同一 `out/t15-spike` 进程分别使用 `sevenz-rust 0.6.1`（`compress`+`aes256`）与 `sevenz-rust2 0.30.0`（仅 `aes256`）解包三份 fixture，条目名、解出字节长度与 SHA-256 全部相同（见 `docs/rust/spikes/sevenz-aes.md` §4.2）。
- **`test_документ.ctz`**：解出 `test_документ.ctd` 10544 B，SHA-256 `e5375123946f86df14462ff3b18e27ae65ac2692582c9c5aa7695eed3b42b1ec`，与明文 `crates/ct-testkit/fixtures/test_документ.ctd` 逐字节一致；`load_encrypted` 文档与 `ctd::load_ctd` 明文文档在覆盖 `storage_kind=Ctz` 后完全相等（单测 `crypt_read_ctz_matches_plaintext_ctd_document` 覆盖）。
- **`test_документ.ctx`**：解出 `test_документ.ctb` 40960 B，SHA-256 `a409cff38371b79cbf3852822b6ae1d26f5174495ff82e6aef891214e10bcd21`。独立 Python `sqlite3` 逐表逐单元对比明文 `test_документ.ctb`：
  - `node` 9 行相等、`bookmark` 2 行相等、`codebox` 1 行相等、`grid` 2 行相等、`image` 4 行相等；
  - `children` 10 行中仅 8 行的 `master_id` 为 `NULL`（密文解出）vs `0`（明文），其余行/列相同；
  - 模型映射将 `NULL`/`0` 均归一为非共享节点，因此 `Document` 级完全相等（单测 `crypt_read_ctx_matches_plaintext_ctb_document` 覆盖）。
- **`7zr.ctz`**：解出 `7zr.ctd` 290 B，SHA-256 `0dfe76f49fe284c9ac3d53fc41cc15abfb92c55d09d2367c3ba450d807a4756a`；独立查看 XML 为 `<?xml version="1.0" ?><cherrytree>…<node … name="NodeName" …><rich_text>NodeContent</rich_text></node></cherrytree>`，与上游 `tests/tests_tmp_n_p7zip.cpp` 的 `NodeName`/`NodeContent` 断言一致；`load_encrypted` 模型断言同（单测覆盖）。

## 5. Findings

- Blocker：无。
- Major：无。
- Minor：无。
- 说明（非缺陷，已记录在规格 §8.1）：Rust 扩展名匹配大小写不敏感；归档要求恰好一个普通文件条目（比上游 `7za e` 后目录检查更严格，符合 CherryTree 自身产出）；错误密码与损坏合并为 `BadPasswordOrCorrupt`；不区分 7z 返回码 2/3 仅映射非 7z 签名为 `NotArchive`。

## 6. 复现步骤

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd /home/user/Doubao/chats/38461984709403650/cherrytree
rm -rf /tmp/ct-av-t15 /tmp/ct-av-t15-target
git worktree add --detach /tmp/ct-av-t15 c68e8dc7
cd /tmp/ct-av-t15
git status --short --branch
export CARGO_TARGET_DIR=/tmp/ct-av-t15-target CARGO_NET_OFFLINE=true

cargo test -p ct-storage crypt_read --offline --locked
cargo test -p ct-storage --offline --locked
bash scripts/check.sh
cargo tree -p ct-storage --offline
```

复核完成后已执行 `git worktree remove /tmp/ct-av-t15` 并删除 `/tmp/ct-av-t15-target`，主工作树未被改动。

## 7. 复核产物

- 本报告：`docs/rust/reports/verify-T1.5.md`（由 A0 随任务报告/handoff 提交）。
- 未修改被验代码；无残留 worktree/target。