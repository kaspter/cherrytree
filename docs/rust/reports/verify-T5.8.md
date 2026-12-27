# T5.8 验证记录 — `ct-editor` 图片 / 锚点 / 嵌入文件 / LaTeX 对象编辑服务（B 实现）

- 结论：**B 实现完成，离线门禁全绿**（47 lib 单测，其中 13 个 object_edit；5 bridge 集成 +
  4 codebox 集成 + 6 object_edit 集成 + 5 T4.3 fixtures 冒烟；fmt/clippy 干净）。
  C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T5.8-impl`（基线 `reimpl @ cc372031`）；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27。
- 复核范围：`crates/ct-editor/src/object_edit.rs`、`src/lib.rs`、`tests/object_edit.rs`、
  本批 spec/任务卡/handoff/报告；未改 ct-core/ct-format/ct-storage/ct-testkit/ct-ui、
  bridge/**、render/**、fixtures、scripts、status.json、known-diffs、decisions、blockers、out/。

## 1. 写域与合规

- `git status --porcelain`：`M src/lib.rs`；`?? src/object_edit.rs`、`tests/object_edit.rs`、
  本批文档。
- `Cargo.toml`/`Cargo.lock` 未改；无新三方 crate；未引入图像变换库 / LaTeX 编译后端。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新模块扫描无 `unsafe`/`no_mangle`/
  `std::process`/`std::net`/`std::fs`。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`panic!`/`expect` 仅出现在
  `#[cfg(test)] mod tests` 断言匹配分支。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --offline --locked` | 0 | **47 lib + 5 bridge + 4 codebox + 6 object_edit + 5 fixtures, 0 failed** |
| 2 | `cargo fmt --check -p ct-editor` | 0 | clean |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | 无 warning/error |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前
> 统一执行；本任务仅跑目标 crate ct-editor；ct-ui 未改动，未跑 `-p ct-ui`。
> 并行 worker 共享 target，编译锁等待后重试通过；未杀他人进程、未起 GUI/孤儿进程。

## 3. 规格覆盖核对（spec §11 矩阵）

| # | 场景 | 核对 |
| --- | --- | --- |
| T5.8-1 | 插入 PNG，blob 往返，link 空 | ✅ `insert_png_round_trips_blob_with_empty_link` |
| T5.8-2 | 尺寸比例联动 / 越界拒绝 | ✅ `insert_png_rejects_empty_non_png_and_oversize` / `edit_image_rejects_oversize`；尺寸不落 core（KD-BR-06） |
| T5.8-3 | 链接编辑 / 取消链接 | ✅ `edit_image_normalizes_and_clears_link` |
| T5.8-4 | 非图片 / 损坏 blob 拒绝 | ✅ `insert_png_rejects_empty_non_png_and_oversize` |
| T5.8-5 | 锚点名称 + 三态往返 | ✅ `anchor_name_and_state_round_trip` |
| T5.8-6 | 锚点改名 / 状态切换 | ✅ 同上 |
| T5.8-7 | 嵌入文件清洗 / blob / time / 上限 | ✅ `embfile_sanitizes_name_round_trips_blob_and_time` / `embfile_allows_empty_blob_and_rejects_oversize` |
| T5.8-8 | 嵌入文件改名，blob/time 不变 | ✅ `embfile_sanitizes_name_round_trips_blob_and_time` |
| T5.8-9 | LaTeX 源码原样，不编译不 spawn | ✅ `latex_source_is_verbatim_and_replaced_in_place` |
| T5.8-10 | LaTeX 源码原位编辑 | ✅ 同上 |
| T5.8-11 | 四类删除；undo 边界 | ✅ `delete_and_cut_remove_object_without_text_reinsert` / `delete_reorders_targets_and_rejects_unknown`；整体还原归 T5.2 |
| T5.8-12 | 只读拒绝写、复制可用 | ✅ `read_only_refuses_mutations_but_allows_copy` / `read_only_service_refuses_every_mutation` |
| T5.8-13 | 桥往返可逆子集 | ✅ `bridge_roundtrip_keeps_reversible_subset` / `fixture_objects_are_readable_without_panic` |
| T5.8-14 | transient `Link` 不进 anchors | ✅ `service_never_creates_transient_link` |
| T5.8-15 | 空 blob 嵌入文件容错 | ✅ `embfile_allows_empty_blob_and_rejects_oversize` |
| T5.8-16 | 跨对象多选 v1 不支持 | ✅ 单 `ObjectTarget`；`delete_reorders_targets_and_rejects_unknown` |

## 4. 边界与校验核对

- PNG：8 字节魔数 + 非空；解码失败容错沿用只读渲染占位（KD-RO-02）。
- 图片尺寸：宽/高 ∈ [1.0, 10000.0]，且必须有限；NaN/Inf/越界返回 `InvalidSize`。
- 链接：空串清空；`LinkTarget::parse → to_raw` 归一化；Unknown 原样保留，不触发外部动作。
- 锚点名：trim 后非空；正则 `^h([1-6])-\d+$` 不强制（OBS-06）。
- 嵌入文件：10 MB 上限；空 blob 允许；文件名清洗为空返回 `InvalidFileName`；改名不动 blob/time。
- LaTeX：trim 后非空；源码原样存储；无编译命令/子进程/网络/墙钟读取。
- 删除：移出 anchors，不回插主缓冲文本（与代码框 `keep_text` 语义区分）。

## 5. 不可逆项 / 残留 KD

- **KD-BR-06（open）**：core `ImagePng` 无宽高字段，gpui-rich 图片载体尺寸不可逆；
  服务校验 `ImageSize` 但不落 core，桥往返后取反向默认值。
- **KD-BR-07（open）**：块内中段偏移 / 空文档 tail 通道；内联对象须挂到段落，
  集成往返用例携带一个文本段落。
- **KD-BR-09（open）**：部分对象 justification 桥层不可逆；插入默认 Left，不改既有 justification。
- OBS-01..06（图像变换、另存/打开、LaTeX 后端、多文件外部路径、锚点跳转、锚点名正则）
  未在本任务夹带。

## 6. 待 C / A0 复核要点

- 服务不持有 History/缓冲/GPUI 类型；变更直接作用于 `NodeContent`，与 T5.2/T5.1 的
  接入点（变更请求 → 事务 → 桥回写）在后续波次接线时核对。
- `ObjectCopy` 仅为 T5.9 交接载荷；二进制剪贴板序列化、图片/文件另存、嵌入文件
  真实打开均未实现。
- 桥往返断言只包含可逆子集；尺寸/justification 不得被伪造为相等。
- 并行 worker 共享 target；本任务未与其他 worktree 同时编译冲突。
