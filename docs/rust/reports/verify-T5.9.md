# T5.9 验证记录 — `ct-editor` 剪贴板服务（B 实现）

- 结论：**B 实现完成**；离线门禁实测结果见 §2（测试/fmt/clippy 以队列空闲后的复跑为准）。
- 被验分支：`agent/T5.9-impl`（基线 `reimpl @ 2053b4ed`，含 T5.1 bridge、T5.2 txn、T5.4
  char_format、T5.6 codebox、T5.7 table、T5.8 object）；B 实现 commit hash 见 `git log`。
- 复核方式：工作树 `/tmp/ct-T59-impl`，`--offline --locked`，`CARGO_NET_OFFLINE=true`，
  `CARGO_BUILD_JOBS=1`；复核日期 2026-12-28。
- 复核范围：`crates/ct-editor/src/clipboard.rs`、`src/clipboard_provider.rs`、
  `src/lib.rs`、`tests/clipboard_edit.rs`、`spec/clipboard-edit.md`、`handoff/T5.9.md`、
  `reports/T5.9.md`；未改 ct-core/ct-format/ct-storage/ct-import/ct-export/ct-search/
  ct-testkit/ct-ui、bridge/render/txn/char_format/table_edit/codebox_edit/object_edit、
  fixtures、scripts、status.json、known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- 提交拆分：feat 提交含 `src/clipboard.rs`、`src/clipboard_provider.rs`、`src/lib.rs`、
  `tests/clipboard_edit.rs`；docs 提交含 `spec/clipboard-edit.md`、`handoff/T5.9.md`、
  `reports/T5.9.md`、本文件。
- `bridge*.rs`/`render/**`/`txn.rs`/`table_edit.rs`/`codebox_edit.rs`/
  `object_edit.rs` 既有语义零改动；`char_format.rs` 本轮仅做零语义 clippy 归一（折叠/布尔断言），
  无格式行为/API/事务路径改动；`Cargo.toml`/`Cargo.lock` 未改；无新三方 crate。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；clipboard 源扫描无 `unsafe`/
  `no_mangle`/`std::process`/`std::net`/`std::fs`/墙钟读取。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`unwrap_or` 为边界回退；
  `unwrap` 仅出现在 `#[cfg(test)]` 单元测试与集成测试内。
- gpui 类型未回渗 core/format；模块不直连 GPUI；后端 trait 隔离系统协议。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --test clipboard_edit --offline --locked` | 0 | **25 passed / 0 failed**（C-01..C-20 + 跨 block 剪切 `c13b` + 变体/错误可达性用例）。 |
| 2 | `cargo test -p ct-editor --offline --locked` | 0 | **170 passed / 0 failed**：lib 67；bridge 5；char_format 21；clipboard_edit 25；codebox 4；object 6；render 5；table 23；txn 14。 |
| 3 | `cargo fmt --check -p ct-editor` | 0 | 干净。 |
| 4 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | 干净；0 error / 0 warning。`clipboard.rs` 4 项（collapsible_if ×2、field_reassign_with_default、byte_char_slices）已清零；测试 crate 6 项 field_reassign、`char_format.rs` 2 项 bool 断言 +1 项折叠为零语义机械归一。 |

### C/AV 二轮修复核对

- **BLOCKER E0432**：`TextScale`/`Weight` 已从 `ct_core` 引入，`LinkTarget` 保留在 `ct_format`；测试 crate 编译通过，25 例全部执行。
- **MAJOR 跨块擦除**：`erase_range` 改为跨 block/span 全局游标累加（口径对齐 T5.4 `char_format.rs`）；新增 `c13b_cut_cross_block_offsets`：`["ab","cd"]` 全局 `1..3` → 载荷 `bc`，剩余 `ad`。
- 连带修复：cut 复制侧新增 `slice_range` 快照选区；测试 host 改 `Rc<RefCell<...>>` 共享录制向量；纯 HTML 无信封头时 `unwrap_win32_html` 返回整段。
- 无公共 API 签名变更；`Cargo.toml`/`Cargo.lock` 未改。

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-editor。

## 3. 矩阵覆盖核对（spec §8）

| # | 场景 | 集成用例 | 状态 |
| --- | --- | --- | --- |
| C-01 | 纯文本复制 | `c01_plain_copy` | ✅ |
| C-02 | 富文本复制保留样式 | `c02_rich_copy_preserves_style` | ✅ |
| C-03 | 内部富文本往返 | `c03_rich_round_trip` | ✅ |
| C-04 | HTML 入栈走 importer | `c04_html_paste_uses_importer` | ✅ |
| C-05 | Win32 HTML Format 解包 | `c05_win32_html_envelope_unwrapped` | ✅ |
| C-06 | 纯文本按行落块 | `c06_plain_paste_lines` | ✅ |
| C-07 | 图片字节原样 | `c07_image_paste_verbatim` | ✅ |
| C-08 | 图片 MIME 集 / 降级 | `c08_image_mime_set` | ✅ |
| C-09 | URI Web 链接 | `c09_uri_web_link` | ✅ |
| C-10 | URI 本地目录 | `c10_uri_folder_link` | ✅ |
| C-11 | URI 图片文件（T5.8 交接） | `c11_uri_image_file_deferred` | ✅ 登记降级 |
| C-12 | URI 列表混合 / 注释跳过 | `c12_uri_list_mixed` | ✅ |
| C-13 | 剪切复制后擦除 | `c13_cut_erases_selection` | ✅ |
| C-13b | 跨块剪切全局偏移 | `c13b_cut_cross_block_offsets` | ✅ |
| C-14 | 只读节点粘贴拒绝 | `c14_read_only_paste_refused` | ✅ |
| C-15 | 只读节点复制允许 | `c15_read_only_copy_allowed` | ✅ |
| C-16 | 代码框/纯文本节点强制纯文本 | `c16_force_plain_text_degrades` | ✅ |
| C-17 | 空载荷不支持目标 | `c17_empty_payload_unsupported` | ✅ |
| C-18 | 表行/列交接（T5.7 边界） | `c18_table_handoff_plain_fallback` | ✅ 登记降级 |
| C-19 | DnD 复用粘贴链路 | `c19_dnd_reuses_paste_path` | ✅ 冒烟口径；真实 GUI DnD 不在 headless 范围 |
| C-20 | 节点链接集合收集 | `c20_node_links_collected` / `c20b_link_uris_deduplicated` | ✅ |

单元测试（`src/clipboard.rs`）：信封解包、纯文本分行、空载荷；
`src/clipboard_provider.rs`：占位后端 `BackendUnavailable`。

## 4. 分层与语义核对

- **往返**：markup 往返 `plain_text()` 与样式字段保留；HTML 经宿主 importer；纯文本按 `\n` 落块；
  图片字节未重编码；URI 分类与 `LinkTarget::parse/to_raw` 一致。
- **优先级**：rich → codebox → table → Win32 HTML → html → HDROP → URI-list → plain → image last；
  force_plain_text 强制纯文本；图片末位。
- **门禁**：只读拒绝粘贴/剪切、复制允许；解码失败降级纯文本；无模态阻断。
- **事务**：粘贴/剪切各一步；空变更去重；未与 T5.2 分组冲突；本层不直连 txn。
- **后端**：`ClipboardProvider` trait + `NullProvider` 占位；未引入 arboard；X11/Wayland 差异归后端。

## 5. 与 T5.1 / T5.2 / T5.3 / T5.8 对齐

- T5.1：服务层不构造 gpui-rich 文档；`ClipHost` 为桥层/pane 适配器边界；spec §11 A1–A4 回填 §13.3。
- T5.2：不直连 `TxnController`；`UnsupportedTarget`/`RejectedReadOnly`/空变更供去重；每个显式
  粘贴/剪切预期一个 `Atomic` 步并先 `break_coalescing()`；整段 HTML 重建槽位口径以 T5.2 定稿为准。
- T5.3：选区/插入点/光标未在本层实现；cut 区间以 scalar `DocRange` 表达。
- T5.8：图片 blob 落库/引用挂接、URI 图片文件本地读取交接 T5.8。

## 6. 待 C / A0 复核项

- 全量测试、fmt、clippy 均已在本轮 §2 实测记录（exit 0）。
- KD-CB-01/02/03/04/05 状态见主报告 §8；OBS-01..05 见 spec §13.5。
- 候选 KD：`FallbackHost` 目录/文件区分仅按扩展名；目录判定需 pane 适配器接文件系统状态；
  URI 图片文件当前以纯路径 span 保留，锚点构造待 T5.8。
