# T6.2 验证记录 — 导入导出控制器（B 实现）

- 结论：**B 实现完成；离线门禁全部 exit 0**（测试 12 passed / 0 failed；fmt 干净；
  clippy `-D warnings` 干净）。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T6.2-impl`（基线 `reimpl @ 5fcbc126`，A0 接线 `16a05423`）；
  B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；共享 target
  `spikes/gpui_linux/target`，`CARGO_BUILD_JOBS=1`，`RUSTFLAGS=-L /tmp/ct-ui-lib`；
  cargo 经 `flock /tmp/ct-cargo.lock` 串行排队，`timeout 2400s`；复核日期 2026-12-28。
- 复核范围：`crates/ct-ui/src/import_export.rs`、`src/error.rs`、`src/lib.rs`、
  `tests/import_export.rs`；本批报告与 handoff。未改 ct-core/ct-format/ct-storage/
  ct-search/ct-editor/ct-export/ct-import/ct-testkit、fixtures、scripts、status.json、
  known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M` `src/error.rs`、`src/lib.rs`；`??` `src/import_export.rs`、
  `tests/import_export.rs`、两份报告、本 handoff。
- `Cargo.toml` / `Cargo.lock` 未改；无新三方 crate；ct-ui 仅经 A0 已落的 `ct-import` /
  `ct-export` 首方 path 依赖引用公开 API。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新增源文件扫描无 `unsafe` /
  `no_mangle` / `std::process` / `std::net`。
- 生产路径无 `panic!` / `unwrap` / `expect` / `unreachable!`；`expect` / `unwrap`
  仅出现在集成测试辅助（写临时文件、建目录、取首子节点）。
- 控制器签名与测试中不出现 GPUI 类型；未发起进程/网络；未实现任何对话框/模态/
  编码选择/覆盖确认。

## 2. 必跑验收（offline + locked，共享 target，flock 串行）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-ui --test import_export --offline --locked` | 0 | 12 passed; 0 failed; 0 ignored（3.64s，见 §3 矩阵） |
| 2 | `cargo fmt --check -p ct-ui` | 0 | 干净（`cargo fmt -p ct-ui` 落盘后复跑） |
| 3 | `cargo clippy -p ct-ui --all-targets --offline --locked -- -D warnings` | 0 | 干净；首轮两处 `field_reassign_with_default`（E-12 TXT/HTML single_file 选项构造）已改为结构体更新初始化后复跑清零 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前
> 统一执行；本任务仅跑目标 crate ct-ui。GUI 对话框/视图接线不在本 B 交付，待后续
> 视图波次与最终 AV 补跑。

## 3. 规格矩阵核对（spec §6 E-01..E-12）

| # | 场景 | 测试函数 | 结果 |
| --- | --- | --- | --- |
| E-01 | 纯文本文件导入：成功；`node_count >= 1`；document 非空 | `e01_plain_text_file_imports` | ok |
| E-02 | Markdown 文件导入：`format == Markdown`；节点名取文件茎；正文含标题与粗体 | `e02_markdown_file_imports` | ok |
| E-03 | 目录导入（KeepNote fixture）：成功；`node_count == 5` | `e03_keepnote_directory_imports` | ok |
| E-04 | 未知扩展名（Auto 探测失败）→ `ImportControllerError::Import` | `e04_unknown_extension_maps_to_import_error` | ok |
| E-05 | 源路径不存在 → `ImportControllerError::Import`，消息携带路径 | `e05_missing_source_maps_to_import_error` | ok |
| E-06 | TXT 整树导出：`ExportOutcome::Txt`；报告 files 非空；`bytes_written > 0`；文件落盘且非空 | `e06_txt_whole_tree_export_writes_files` | ok |
| E-07 | HTML 整树导出：`ExportOutcome::Html`；files 非空；`res/` 静态资源存在 | `e07_html_whole_tree_export_writes_assets` | ok |
| E-08 | PDF 整树导出：`ExportOutcome::Pdf`；`size > 0`；`pages >= 1` | `e08_pdf_whole_tree_export_writes_document` | ok |
| E-09 | `CurrentNode` / `NodeAndSubnodes` 无选中 → `MissingSelection`（两作用域均断言） | `e09_node_scope_without_selection_is_missing_selection` | ok |
| E-10 | 不可写目标（`/proc` 下新建目录）→ `ExportControllerError::Export` | `e10_unwritable_target_maps_to_export_error` | ok |
| E-11 | 命令 id 全量映射：12 导入 + 3 导出命中 §3 表；`import_ct_file`/`import_ct_folder`/`export_ct`/未知 id → `None` | `e11_command_ids_map_per_spec_table` | ok |
| E-12 | 选项透传：TXT `single_file=true` 单文件产物（1 个 `.txt`）；HTML `single_file=true` 转发且产出 `.html` | `e12_single_file_option_propagates` | ok |

## 4. 边界与遗留

- TXT 节点作用域裁剪受下层 `TxtExportOptions` 字段限制（见报告 §4.3）；控制器已做
  选中校验，节点级 TXT 过滤待下层补能力后接线。
- 测试临时目录走 `std::env::temp_dir()`（报告 §4.4）；`tempfile` dev-dependency 未
  补入 ct-ui（Cargo 冻结）。
- OBS-01..06 沿用规格 §10，未在本交付实现。
