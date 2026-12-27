# T3.6 验证记录 — `ct-cli` 选项对齐（B 实现 + C MINOR 闭环）

- 结论：**B 实现完成，C 独立审查 PASS with minors；M-1～M-4 已闭环，离线门禁全绿**（25 个 ct-cli 用例 + 全量 workspace 448 测试 + clippy 绿；oracle 成功导出路径清单/静态资源逐字节对齐；失败路径退出码按冻结口径由单测固化）。A0 合并由 organizer 后续安排。
- 被验分支：`agent/T3.6`（基线 `reimpl @ 9cba52e4`，A 规格提交 `b4fe75ff`；B 与 MINOR 闭环 commit hash 见 `git log`）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27。
- 复核范围：`crates/ct-cli/src/**`、`docs/rust/spec/cli.md`（§8.2 回填）、本批 handoff/报告；未改 ct-core/ct-format/ct-storage/ct-export/ct-search/ct-import/ct-testkit、fixtures、scripts、status.json、known-diffs、其他 crate。

## 1. 写域与合规

- `git status --porcelain`：`M crates/ct-cli/src/main.rs`、`?? crates/ct-cli/src/{args,error,dispatch,selftest}.rs`、本批文档；提交前以 `git diff --name-only` 复核白名单。
- 生产依赖：无新增；`Cargo.toml`/`Cargo.lock` 零改动（`git diff -- Cargo.lock Cargo.toml crates/ct-cli/Cargo.toml` 为空）。
- `unsafe`：`#![forbid(unsafe_code)]` 保留于 `main.rs`；unsafe 守卫扫描全仓无 `unsafe`/`no_mangle`。
- 未引入新三方依赖；未 Spawn 子进程、未触网络/墙钟；未读 `out/`、上游安装目录或 `/home` 外部资源；临时产物仅进系统临时目录。
- 未引用 `ct-import`/`ct-search` 任何函数；未接 T3.4 PDF、T3.5 导入器、节点复制、查找 CLI、GUI/会话选项。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-cli --offline --locked` | 0 | **25 passed, 0 failed, 0 ignored** |
| 2 | `cargo test --workspace --offline --locked` | 0 | **448 passed, 0 failed**（ct-cli 25 / ct-core 35 / ct-export 55 / ct-format 18+4+5 / ct-search 59+3 / ct-storage 194+4+7 / ct-testkit 39） |
| 3 | `cargo clippy --workspace --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error（ct-import/ct-search 为预置未用依赖，基线 manifest 警告） |
| 4 | `cargo fmt --all --check` | 1（基线 wart） | 唯一 diff：`crates/ct-export/src/lib.rs` EOF 缺换行，HEAD 既有、属其他 crate 写域，未改（见 §6 OBS-1；reimpl `0b78d2ec` 已修） |
| 5 | `bash scripts/check.sh` | 部分 | 依赖守卫 OK、unsafe 守卫 OK、clippy/测试绿；fmt 步被 OBS-1 阻塞 |
| 6 | `cargo run -p ct-cli -- selftest` | 0 | 八组离线向量全过 |
| 7 | 裸二进制 `selftest`（剥离 `CARGO_MANIFEST_DIR`） | 0 / 1 | 仓库根 cwd 兜底 exit 0；无关目录 exit 1（非 101 panic） |

`ct-cli` 用例清单（25 个）：

```
version_exits_zero
help_exits_zero
no_action_exits_two
unknown_option_exits_two
conflict_node_and_node_id_exits_two
conflict_node_id_with_export_exits_two
bad_node_id_exits_two
node_id_with_two_files_exits_two
txt_export_real_ctb_exits_zero
html_export_real_ctb_exits_zero
txt_export_real_ctd_exits_zero
txt_export_multifile_exits_zero
txt_export_ctx_with_password_exits_zero
html_export_ctz_with_password_exits_zero
missing_source_exits_one
unsupported_format_exits_two
missing_password_exits_one
wrong_password_exits_one
one_failing_file_exits_one_even_if_others_ok
non_overwrite_creates_suffixed_sibling_and_overwrite_replaces
node_id_parses_i64_boundaries
fixtures_resolves_without_manifest_env_without_panic
html_basename_rejects_root_path_without_fallback
symlink_to_directory_is_not_treated_as_multifile
selftest_vectors_pass_offline
```

## 3. 选项矩阵与校验核对（C1）

- §1 矩阵：10 个 v1 实现选项的长名/短名/类型与上游 `ct_app.cc:879-892` 一致；位置参数 `[FILES]...`；`--help/-h` clap 内置。
- 预留选项实测拒绝 exit 2：`--duplicate`、`--name`、`--export_to_pdf_dir`、`-p`、`--new_window`、`--secondary_session`。
- 强制规则：R3/R4/R5/R6 文案与 §5.2 上游原文一致；R6 拒绝空白/符号/`0`/非数字；R5 仅在 `--node-id` 出现时校验文档数。
- 退出码：0 版本/帮助/全部成功；1 加载/解密/落盘失败；2 冲突/缺参/非法值/不可识别格式/未知选项/无动作。
- 错误前缀：Runtime 一律 `CherryTree: <message>`；Usage 原文直出；不可识别格式 `CherryTree: unsupported document format: <path>`。

## 3.1 C 审查 MINOR 闭环核对

| 编号 | C 指出的问题 | 闭环事实 | 证据 |
| --- | --- | --- | --- |
| M-1 | 生产路径 `.expect`，裸二进制 selftest panic 101 | `fixtures_dir() -> Result<PathBuf, String>`；候选回退 manifest/可执行文件/cwd；缺失返回明确错误 | `resolve_fixtures_dir` 纯函数；裸二进制仓库根 exit 0、无关目录 exit 1 |
| M-2 | R6 类型 u64 与 spec i64 不符 | `parse_node_id` 改 `i64`；MAX/MAX+1/0/-1/+5/空白边界用例固化 | `node_id_parses_i64_boundaries` |
| M-3 | basename 静默兜底 `"document"` | `document_basename()`；None/空/含分隔符 → Runtime InvalidOptions | `html_basename_rejects_root_path_without_fallback` |
| M-4 | 目录判定跟随符号链接 | `symlink_metadata` 不跟随；符号链接落扩展名分支 | `symlink_to_directory_is_not_treated_as_multifile`（unix） |

## 4. 导出装配核对（C1）

- TXT：`TxtExportOptions` 固定 `include_node_name=true / subfolders=false / exclude_node_id=false / include_empty_parents=false`；`single_file/overwrite` 映射 CLI 开关；口令透传 `export_txt_dir`。
- HTML：`HtmlExportOptions` 固定 `roots=None / include_subnodes=true / include_node_name=true / index_in_page=true`；`document_basename` 取源路径 `file_name()`（含扩展名）；口令仅作用 `.ctx/.ctz`。
- 格式探测：目录→multifile；`.ctb`→ctb；`.ctd`→ctd；`.ctx/.ctz`→crypt；其余 `UnsupportedFormat`；不存在路径归 Runtime IO。
- 多文档 × 多导出器逐组合执行，单组合失败继续；退出码取最大（Usage 2 优先 Runtime 1）。

## 5. Oracle 对照（spec §7）

- 二进制：`CT_ORACLE_BIN=/home/user/Doubao/chats/38461984709403650/cherrytree/out/oracle-src/build/cherrytree`；产物 `/tmp/ct-t36-oracle/` ↔ `/tmp/ct-t36-rust/`；fixtures 只读。

| 场景 | oracle | Rust | 清单 | 字节/资源 |
| --- | --- | --- | --- | --- |
| TXT 目录 `test_документ.ctb` | exit 0 | exit 0 | 10 文件一致 | `diff -r` 字节一致 |
| HTML 目录 `test_документ.ctb` | exit 0 | exit 0 | 17 文件一致 | `styles4.css`/`script3.js`/`home.svg` 逐字节一致 |
| HTML 单文件 `test_документ.ctb` | exit 0 | exit 0 | 6 文件一致 | 清单一致 |
| HTML 目录 `test_документ.ctz`（`7zr`） | exit 0 | exit 0 | 17 文件一致 | 清单一致 |

- 沙箱未复核：TXT 单文件 oracle 挂起（timeout 124）；缺失源/口令失败 oracle 退出码不稳定。Rust 口径见 §3/§4，由单测固化。

## 6. 观察项与未决

- **OBS-1（基线 fmt wart，非本任务引入）**：`crates/ct-export/src/lib.rs` 末尾缺换行，`cargo fmt --check` 在 HEAD 基线即报 diff；属其他 crate 写域，本分支未改。A0 已在 reimpl `0b78d2ec` 修复，合并后该 diff 自然消除。
- **D-1**：导出失败退出码上游恒 0 vs v1 任一失败 → 1，待 M3 Gate/A0 裁决。
- **D-3**：版本号上游 `1.7.4` vs v1 workspace `0.1.0`，待 A0 确认展示策略。
- 聚焦动作/复制节点/PDF/导入器/查找 CLI 留后续任务；v1 未静默放行预留选项。

## 7. 复核建议（交 C1/C2）

- C1：逐条复核 §3 矩阵映射、§4 装配字段、错误前缀与退出码；核对 HTML basename 来源与口令作用域。
- C2：复核无 unsafe/no_mangle/新依赖/子进程；写域白名单；未引用 T3.4/T3.5 未合入 API；未在代码中放宽 §8 已登记差异。
