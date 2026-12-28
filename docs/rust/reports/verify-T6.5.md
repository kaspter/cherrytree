# T6.5 验证记录 — 国际化纯 Rust 目录与解析器（B 实现）

- 结论：**B 实现完成；离线门禁全部 exit 0**（i18n 测试 14 passed / 0 failed；
  fmt 干净；clippy `-D warnings` 干净）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T6.5-impl`（基线 `reimpl @ 5fcbc126`）；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；共享 target
  `spikes/gpui_linux/target`，`CARGO_BUILD_JOBS=1`，`RUSTFLAGS=-L /tmp/ct-ui-lib`；
  cargo 经 `flock /tmp/ct-cargo.lock` 串行排队，`timeout 2400s`；复核日期 2026-12-28。
- 复核范围：`crates/ct-ui/src/i18n.rs`、`src/statusbar.rs`、`src/lib.rs`、
  `tests/i18n.rs`、内嵌 `assets/po/zh_CN.po`（只读未改）；本批报告与 handoff。
  未改其他 crate、fixtures、scripts、`status.json`、`known-diffs.md`、decisions、
  blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M` `src/statusbar.rs`、`src/lib.rs`；`??` `src/i18n.rs`、
  `tests/i18n.rs`、两份报告、本 handoff。
- `Cargo.toml` / `Cargo.lock` 未改；无新三方 i18n crate（无 gettext-rs / libintl /
  fluent / rust-i18n）；`zh_CN.po` 译文未改写。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新增源码扫描无 `unsafe` /
  `no_mangle` / `std::process` / `std::net` / 系统 locale 目录读取。
- 生产路径无 `panic!` / `unwrap` / `expect` / `unreachable!`；仅使用 `unwrap_or`
  容错；`expect`/`unwrap` 仅出现在集成测试。
- 模块签名无 GPUI 类型；环境读取经 `EnvLookup` trait 注入，纯函数不触碰进程状态。

## 2. 必跑验收（offline + locked，共享 target，flock 串行）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --test i18n --offline --locked` | 0 | 14 passed; 0 failed; 0 ignored（0.01s，见 §3） |
| 2 | `cargo fmt --check -p ct-ui` | 0 | 干净（`cargo fmt -p ct-ui` 落盘后复跑） |
| 3 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 新增 i18n/statusbar 代码无告警；manifest 两条 `unused dependency` 告警为 T6.2 首方依赖尚未合入本分支所致（既有状态，非本批引入；A0 合并 T6.2 后消除） |

> 回归：另跑 `cargo test -p ct-ui --offline --locked`，ct-ui 全部既有测试套件
> （statusbar/navigation/bookmarks/readonly/tree_model/tree_perf 等）通过，exit 0；
> 状态栏标签重构未改变 `node_info_text` 既有英文行为。
> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前
> 统一执行；本任务仅跑目标 crate ct-ui。

## 3. 规格矩阵核对（spec §7 I-01..I-13）

| # | 场景 | 测试函数 | 结果 |
| --- | --- | --- | --- |
| I-01 | 英文身份回退：`En` 空目录，`tr("Insert Table")` 原文 | `i01_english_identity_fallback` | ok |
| I-02 | 中文查表：内嵌 catalog，`tr("Insert Table") == "插入表格"` | `i02_chinese_catalog_lookup` | ok |
| I-03 | 缺条目回退：不存在 msgid 返回原文 | `i03_missing_entry_falls_back_to_msgid` | ok |
| I-04 | 空 msgstr 回退：合成 po 空译文返回 msgid，目录不计入 | `i04_empty_msgstr_falls_back_to_msgid` | ok |
| I-05 | 续行拼接：msgid/msgstr 多行引号拼接等于预期 | `i05_continuation_lines_are_concatenated` | ok |
| I-06 | 转义还原：`\"`、`\\`、`\n`、`\t` 解析正确 | `i06_escapes_are_decoded` | ok |
| I-07 | fuzzy 跳过：`#, fuzzy` 条目不入库，`translate` 回退 msgid | `i07_fuzzy_entry_is_not_stored` | ok |
| I-08 | 注释忽略：`#.`/`#:`/`#,` 注释不影响条目解析 | `i08_comments_are_ignored` | ok |
| I-09 | locale 解析矩阵：覆盖优先级、别名、后缀、空串、`C`/`POSIX` | `i09_locale_resolution_matrix` | ok |
| I-10 | 位置格式化：`%s`/`%d` 按序替换 | `i10_positional_formatting_substitutes_in_order` | ok |
| I-11 | 参数不足留占位符；多余忽略；未知 `%` 序列原样 | `i11_short_and_surplus_args_are_safe` | ok |
| I-12 | 内嵌资源可解析：`Ok`、`locale == ZhCn`、目录非空、已知键命中 | `i12_embedded_resource_parses_and_hits_known_key` | ok |
| I-13 | 其他语言回退：`fr_FR` → `Other`，`tr` 返回 msgid | `i13_other_language_falls_back_to_msgid` | ok |
| 附加 | 状态栏标签链路：中文 `Word Count`→`字数`、`Date Created`→`创建日期`；英文回退原文 | `statusbar_label_chain_translates_under_chinese` | ok |

## 4. 边界与遗留

- 复数/msgctxt/索引占位符/.mo/热重载/其余语言/语言选择 UI 均按 OBS-01..06 推迟。
- 命令注册表静态标签批量翻译未接线（OBS-03）；`I18n` 实例持有/注入归接线层。
- 建议 A0 合并时登记 KD-I18N-01/02（spike §6）：纯 Rust 替代 gettext-rs，无
  plural/msgctxt/索引占位符；快照 33 个 po、v1 仅内置简体中文。
- 未 push、未 merge。
