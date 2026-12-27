# T5.3 验证记录 — `ct-editor` 文本输入 / 选区 / IME（B 实现）

- 结论：**B 实现完成**；离线门禁实测结果见 §2（测试/fmt/clippy 以队列空闲后的复跑为准）。
- 被验分支：`agent/T5.3-impl`（基线 `reimpl @ 2053b4ed`）；B 实现 commit hash 见 `git log`。
- 复核方式：工作树 `/tmp/ct-T53-impl`，`--offline --locked`，`CARGO_NET_OFFLINE=true`，
  `CARGO_BUILD_JOBS=1`；复核日期 2026-12-28。
- 复核范围：`crates/ct-editor/src/selection.rs`、`src/offsets.rs`、`src/text_input.rs`、
  `src/ime.rs`、`src/lib.rs`、`tests/text_input.rs`、`spec/text-input-ime.md`、
  `handoff/T5.3.md`、`reports/T5.3.md`；未改 ct-core/ct-format/ct-storage/ct-import/ct-export/
  ct-search/ct-testkit/ct-ui、bridge/render/txn/char_format/table_edit/codebox_edit/object_edit/
  clipboard、fixtures、scripts、status.json、known-diffs、out/。

## 1. 写域与合规

- 提交拆分：feat 提交含 `src/selection.rs`、`src/offsets.rs`、`src/text_input.rs`、
  `src/ime.rs`、`src/lib.rs`、`tests/text_input.rs`；docs 提交含 spec 回填、spike、
  handoff、两份报告。
- `Cargo.toml`/`Cargo.lock` 未改；无新三方/IME crate。
- `unsafe`：crate root `#![forbid(unsafe_code)]` 保留；新模块扫描无 `unsafe`/
  `no_mangle`/`std::process`/`std::net`/`std::fs`/墙钟读取。
- 生产路径无 `panic!`/`unwrap`/`expect`/`unreachable!`；`unwrap` 仅出现在测试内。
- `char_format.rs` 仅三处 clippy 机械修复（1 个 collapsible-if、2 个 bool 断言），
  无语义/行为/API 改动。
- gpui 类型未回渗 core/format；模块不直连 GPUI；后端 trait 隔离系统协议。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-editor --offline --locked` | 0 | **159 passed / 0 failed**：lib 74；bridge 5、char_format 21、codebox 4、object 6、render 5、table 23、text_input 7、txn 14。T5.3 新增 lib 11（offsets 4 / selection 3 / text_input 4）+ 集成 7。 |
| 2 | `cargo fmt --check -p ct-editor` | 0 | 干净。 |
| 3 | `cargo clippy -p ct-editor --all-targets --offline --locked -- -D warnings` | 0 | 干净，无 warning。 |

> workspace 全量 `cargo test --workspace` / `scripts/check.sh` 按任务边界由 A0 合并前统一执行；
> 本任务仅跑目标 crate ct-editor。

## 3. 矩阵覆盖核对（spec §7.1）

| # | 场景 | 集成用例 | 状态 |
| --- | --- | --- | --- |
| T5.3-1 | 选区构造：caret / 折叠 / 区间 / 跨块混排 | `t53_1_selection_construction` | ✅ |
| T5.3-2 | 点位/区间包围盒换算；空区间不 panic | `t53_2_bounds_placeholder` | ✅ 占位返回 None |
| T5.3-3 | UTF-16 ↔ scalar 往返，非 BMP | `t53_3_offset_conversion_round_trip` | ✅ |
| T5.3-4 | 只读策略拒绝路径；选区可建 | `t53_4_read_only_gate` | ✅ |
| T5.3-5 | 选区非空输入替换 | `t53_5_selection_replacement` | ✅ |
| T5.3-6 | preedit 状态隔离；打断丢弃；commit 一次入栈 | `t53_6_preedit_isolation` | ✅ |
| — | 退格/删除与跨块合并 | `delete_around_caret_and_merge` | ✅ |

单元测试（`selection.rs` / `offsets.rs` / `text_input.rs`）：选区解析、ASCII/非 BMP/
补充汉字换算钳制、caret 插入、换行拆段、选区覆盖、退格合并。

## 4. 分层与语义核对

- **选区**：anchor/focus 分离；折叠与跨块混排标记；`resolve_pos` 越界返回 None。
- **换算**：scalar 口径留在 core；UTF-16/byte 换算在适配层；surrogate 半值回贴。
- **门禁**：Viewer 拒绝写入但保留选择；StaticPreview 关闭选择；Programmatic 未豁免。
- **事务**：服务不持事务栈；空变更 `changed == false`；分组提示由 T5.2 记录侧消费。
- **IME**：preedit 与 Document/History 分离；cancel/切换丢弃；降级不 panic、不阻塞启动。

## 5. 与 T5.1 / T5.2 / T5.9 对齐

- T5.1：`TextInputHost` 为桥层/pane 适配器边界；真实可编辑 pane 装配待桥定稿。
- T5.2：不直连 `TxnController`；粘贴/preedit commit 为 `Atomic`；输入/删除为
  `Typing`/`Deleting`；空变更不入栈。
- T5.9：本层仅纯文本粘贴；富文本/图片/URI 交接 T5.9。

## 6. 待 C / A0 复核项

- **队列空闲后补跑**：`cargo test -p ct-editor --offline --locked`（记录全量计数）、
  `cargo fmt --check -p ct-editor`、`cargo clippy -p ct-editor --all-targets --offline --locked
  -- -D warnings`。
- OBS-1..4 见主报告 §8；真机 XIM 冒烟结果回填 `spikes/linux-ime-input.md` §3.2。
- 候选 KD：v1 文本手术把受影响块重建为纯文本 span，擦除区样式在纯逻辑目标上丢失；
  富文档样式保留归 T5.1/pane 适配器。
