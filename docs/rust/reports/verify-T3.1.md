# T3.1 验证记录 — `ct-search` 查找/替换（C 审查整改后本地自验）

- 结论：**本地 PASS**（单测 + 全量门禁全绿）；C 独立审查结论 PASS with minors，MAJOR-1 与 MINOR-1/3/4/5/6 已整改，MINOR-2 按 A0 决定接受回退；最终合并以 A0 复核为准。
- 被验分支：`agent/T3.1`（基线 `reimpl @ 80472769`；B 收口 + 整改 commit 见 `git log`）
- 复核方式：当前工作树，`export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true`，全部 cargo `--offline --locked`；日期 2026-12-27
- 复核范围：`crates/ct-search/src/**`、`crates/ct-search/tests/**`；未改 ct-core / ct-format / ct-storage / ct-testkit / fixtures / scripts / `status.json` / `known-diffs.md` / Cargo.toml / Cargo.lock。

## 1. 写域与合规

- `git status --porcelain` 仅 `crates/ct-search/**` 与本任务文档；`Cargo.toml` / `Cargo.lock` 零改动。
- 生产依赖：`ct-core`、`thiserror`（既有）；未新增三方依赖；dev 依赖 `ct-storage`、`tempfile`（既有）。
- `unsafe`：crate 根 `#![forbid(unsafe_code)]`；unsafe 守卫扫描全仓无 `unsafe` / `no_mangle`。
- 库内无文件 IO / 时钟 / 进程 / 网络；错误类型 `thiserror` 派生，`Send + Sync + 'static'`；非法输入走错误返回，无 `unwrap/expect/panic` 处理非法输入（`expect` 仅出现在测试构造节点）。

## 2. 必跑验收

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-search --offline --locked` | 0 | 库内 59 passed, 0 failed；集成 3 passed, 0 failed |
| 2 | `cargo test --workspace --offline --locked` | 0 | 368 passed, 0 failed |
| 3 | `bash scripts/check.sh` | 0 | 依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --all --check` OK、`cargo clippy --workspace --all-targets -- -D warnings` OK、`cargo test --workspace` OK、`[check] all checks passed` |

## 3. 行为向量覆盖（spec §6）

| 分组 | 向量 | 覆盖位置 | 证据等级 |
| --- | --- | --- | --- |
| 字段/开关 | S-01 ~ S-06 | `tests::s01_..=s06_` | [T] 单测 |
| 大小写/边界 | S-07 ~ S-15 | `tests::s07_..=s15_` | [T] 单测；S-14 emoji 边界口径 [R]（KD-S4） |
| 空 query/特殊/无命中 | S-16 ~ S-20 | `tests::s16_..=s20_` | [T] 单测 |
| 富文本/多字节/重叠 | S-21 ~ S-27 | `tests::s21_..=s27_` | [T] 单测；跨 span 样式 [R]（KD-S3） |
| 锚定对象 | S-28 ~ S-34 | `tests::s28_..=s34_` | [T] 单测 |
| 范围/排除/只读/共享 | S-35 ~ S-41 | `tests::s35_..=s41_` | [T] 单测；共享节点位域/只读/写回解析 master（整改 S-51 ~ S-54） |
| 替换结果/回算 | S-42 ~ S-50 | `tests::s42_..=s50_` | [T] 单测 |
| C 整改补充 | S-51 ~ S-58 | `tests::s51_..=s58_` | [T] 单测；master 排除/只读/回写、content 门控、越界守卫、错误字段、计数一致性 |
| 真实文档 | ctb/ctd fixtures | `tests/fixtures.rs` | [T] 集成 |

重点复核点：S-21 跨 span 命中落在首 span；S-22 替换串沿用首 span 粗体；S-24 多字节标量偏移 `[2,5)`；S-43 变长替换锚点 +1 平移；S-44 变短替换锚点收敛到 `char_len()`；S-39 只读节点命中但跳过；S-40 共享节点按 master 命中且 `node_id` 保留；S-51 master 被排除时别名不命中；S-52 master 只读时别名替换跳过；S-53/S-54 name/正文替换回写 master；S-55 `match_content=false` 不扫锚点/链接；S-56 ImagePng 不可替换错误字段为 `ImagePngLinkTarget`；S-57 越界 span 坐标返回 `MatchNotFound`。

## 4. 错误分支核对（spec §2.6）

| 变体 | 覆盖 |
| --- | --- |
| `EmptyQuery` | S-16；集成空 query 用例 |
| `InvalidScopeRoot` | S-41 |
| `MatchNotFound` | 幽灵节点用例；`replace_all` 内失效匹配内部跳过 |
| `RegexUnsupported` / `DeferredOption` | 冻结 API 保留变体；v1 入口无对应选项，当前不产生（待 T5.11 接入时启用） |
| `ReplaceUnsupported` | Tags / Table / EmbeddedFile / AnchorName / File-Fold / Unknown 链接；`replace_in_link_targets=false` |
| `NodeReadOnly` | S-39 路径与 `replace_one` 只读用例 |
| `AnchorIndexOutOfRange` | 代码路径存在；越界锚点索引由 `anchors.get_mut` 守卫 |

## 5. 证据等级与已知差异登记建议

| 编号 | 条目 | 等级 | 处置建议 |
| --- | --- | --- | --- |
| KD-S1 | 正则 / 多词 AND-OR / 忽略变音符 / 时间过滤 / 方向选区 / 反向引用 v1 未实现 | [S] | 接受（M3 headless 边界），T5.11 按需补 |
| KD-S2 | 名称/标签独立字段匹配，跨分界空格模式不命中 | [R] | 接受 |
| KD-S3 | 跨 span 替换沿用首 span 样式，未做标签并集 | [R] | 接受，待 span 标签合并能力落地后对齐 |
| KD-S4 | 大小写折叠 / 词边界为 Rust 标准库近似，与 ICU/PCRE 存在边缘差异 | [R] | 接受，M6 全量对齐前补边界单测 |
| KD-S5 | 表格仅按原始 XML 查找；File/Fold 链接目标不替换 | [S][R] | 接受，依赖结构化表格访问器 |
| KD-S6 | 标签串 / 嵌入文件名 / 锚点名只查不替换（与上游一致） | [S] | 备查，非行为差异 |
| KD-S7 | ct-format 未预置：链接分类/序列化为本 crate 内联前缀近似，File/Fold 走内联 base64，未做 `to_raw()` roundtrip 校验 | [R] | A0 接受回退；后续批准 ct-format 依赖后替换并补 roundtrip 单测 |

## 6. 本地记录的偏离 / 限制

1. 未引入 `ct-format` 依赖（A0 未批准，KD-S7）：链接分类/序列化为本 crate 内联前缀近似；File/Fold 路径经内联 base64 解码后参与查找；未做 `LinkTarget::to_raw()` 全量 roundtrip 校验。
2. S-07 spec 向量原记 `[0,5)` 为长度笔误，实际 `"cherry"` 为 6 标量，单测与 spec 均已固化 `[0,6)`。
3. 共享节点位域/只读/写回已按上游证据解析到 master（master 悬空回退自身）；写回目标口径待 A0 复核确认。

## 7. 未决 / 后续

- A0 复核 KD-S1 ~ KD-S7 后写入 `docs/rust/spec/known-diffs.md`；裁定共享节点替换回写 master 口径。
- 复核通过后再决定是否合并 reimpl。
