# A0 修复报告：ctb reader markup 解析 / 锚点 offset 归一化，writer 过渡桥接撤销

- 结论：**PASS**。T2.4 登记的 stop-the-line blocker **F-01（单 span 富文本丢字 / 含 `& < > "` 报 Markup）** 与 **F-02（跨来源 `.ctx` 锚点 offset 二次加 k）** 在本分支修复；fix 分支自身全量验收 0 failed、exit 0；临时 T2.4 worktree 上 `roundtrip --all` exit 0、property 100/100、fixture 9 passed + 1 excluded、`errors=[]`。
- 被修分支：`agent/fix-ctb-norm`（基线 `d9fe0039`，代码提交 `e1f2c33f`）。
- 复核方式：隔离 worktree `/tmp/ct-fix-ctb`，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27。
- 写域：仅 `crates/ct-storage/src/ctb/read.rs`、`crates/ct-storage/src/ctb/write.rs`（含各自测试）；未改 ctd / crypt / multifile / ct-core / ct-format / ct-testkit / fixtures / scripts / status / known-diffs / Cargo.*。

## 1. 背景与根因

T1.2 过渡实现把 `.ctb` 读取器留作占位（`canonical-dump.md` §5/§6 尚未落地），T2.1 写入器为迁就它加了两处临时桥接；T2.4 直接构造 Document / 跨格式往返时把占位缺陷暴露为 blocker：

- **F-01（根因 A：reader 未解析富文本 markup；writer 占位启发式）**
  - `ctb/read.rs::build_content` 把 `node.txt` 整体当一个 unstyled plain span，富文本块/样式/实体全部丢失。
  - `ctb/write.rs::node_text` 识别“单 plain span”形态后，先 `parse_node_markup(plain_text)` 再渲染；真实 IR 富文本节点恰好单 plain span 时被误判为占位（探针 P1 丢字）；span 文本含 `& < > "` 时 XML 解析直接失败（探针 P2 报 `Markup`）。
- **F-02（根因 B：reader 未做 offset 归一化；writer provenance 桥接豁免逆变换与校验）**
  - reader 把 SQLite `offset` 原样作为 `char_offset`，未按 §5.3 扣除此前锚点占位字符。
  - writer `legacy_ctb_projection = (storage_kind == Some(StorageKind::Ctb))` 时跳过 `R_k = O_k + k` 逆变换与 `O <= char_len` 长度校验；`.ctx` 容器内部走 ctb 加载，文档标记为 `Ctx`，保存时仍被逆变换加回 k，而 reader 不再扣除，导致二次漂移。T2.4 实测 `.ctx` fixture：grids `49→51`、`51→54`；images `39→40`、`61→65`、`79→84`、`98→104`。

## 2. 规格口径（未发明新口径）

口径严格对齐 `canonical-dump.md` §5、§6 与 `core-model.md`：

1. **富文本节点**：`node.syntax == RICH_TEXT_SYNTAX` 时调用 `ct_format::parse_node_markup(node.txt)`，取其 `blocks/spans`（anchors 由 reader 另行装配）；解析失败映射为 `StorageError::Markup`，不 panic、不吞错。纯文本节点 `NodeContent::from_plain_text(txt)`。
2. **锚点归一并合并排序**（§5.2/§5.3）：
   - 三表取该 `node_id` 全部行；负 raw offset 仍拒绝，报 `InvalidAnchorOffset { node_id, offset: raw, text_len }`。
   - 合并键：`(raw_offset, priority)`，priority `codebox=0 / grid=1 / image=2`；稳定排序，同 priority 保持表内行序。
   - 对第 k 个（0-based）：`O_k = R_k.saturating_sub(k)`；装配前校验 `O_k <= text_chars`，超界报 `InvalidAnchorOffset { node_id, offset: O_k, text_len: text_chars }`。
   - 装配完成后 anchors 按 `char_offset` 稳定排序。
3. **writer 逆变换（§5.1）**：一律 `R_k = O_k + k`，一律做 `O_k <= content.char_len()` 校验；溢出映射 `InvalidDocument`，不 panic。不再按 `storage_kind` 区分来源。
4. 未修改 `RawTables` / 原始行数据；`CtbLoadResult.raw` 保持原样。

## 3. 变更文件与实现要点

### 3.1 `crates/ct-storage/src/ctb/read.rs`

- `StorageError` 新增 `Markup(#[from] ct_format::FormatError)` 变体（Display：`ctb markup error: {0}`）；已 search 确认无外部 exhaustive match，crypt 侧仅 `Ctb(#[from] StorageError)` 透明传播，公开 API 未破坏。
- 锚点解码拆为 `RawAnchor { raw, priority, object }`，对象先以 placeholder offset 0 构造；归一化在三表合并后一次性完成（替换原 `checked_offset` 逐行校验）。
- `build_content`：按 syntax 解析 markup 或纯文本；合并三表 → 负 offset 预检 → `(raw, priority)` 稳定排序 → 逐点 `O_k = R_k - k` 与长度校验 → 回填 `char_offset` → 最终按 offset 排序。
- 单测新增/更新：
  - 富文本 markup 解析：实体 `& < > "`、heavy 样式、多块；
  - 同 raw offset 的表优先级 tie-break（codebox/grid/image → `O = 5, 4, 3`，最终按 O 排序）；
  - 负 offset 拒绝；归一化后超界拒绝（第二锚点 `7 - 1 = 6 > 5`）；
  - 损坏 markup 报 `StorageError::Markup`，不 panic；
  - 空富文本 / 纯文本 / 空节点；
  - fixture `test_документ.ctb` node5 归一化向量 `28, 38, 47, 48, 57, 74, 92`，plain text 201 字符；node4 解析后 plain text 为 `second rich\n`。

### 3.2 `crates/ct-storage/src/ctb/write.rs`

- 删除 `legacy_ctb_projection` 全部参数与分支：`write_ctb_tables` / `validate_document` / `plan_anchors` / `validate_anchors` / `write_anchors` 不再接收该标志；逆变换与长度校验对所有来源生效。
- 删除 `node_text` 单 span 占位 parse 启发式与 `is_placeholder_plain_content`；富文本一律 `render_node_markup(content)`，纯文本 `plain_text()`；`node_text` 不再返回 `Result`。
- 移除 prod 路径 `parse_node_markup` 导入；测试模块按需保留 ct-core 类型。
- 保留 `CtbWriteError::Markup(#[from] FormatError)` 变体（公开错误类型稳定性；生产路径已不可达，见 §7 残余风险）。
- 单测更新/新增：
  - A1 fixture 往返改为直接比较 `blocks`（不再回解析 plain text）；
  - B7 富文本往返比对源 IR blocks 与持久化 `node.txt` 含 `<rich_text`；
  - B7b 单 span 富文本含 `& < > "` 往返语义相等；
  - B7c 非 Ctb 来源（`StorageKind::Ctx`）锚点写 `.ctb` 不重复加 k：raw `2, 4`，回读归一化 `2, 3`。

## 4. 验收记录（fix 分支，真实运行）

环境：`export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true`，工作树 `/tmp/ct-fix-ctb` @ `e1f2c33f`。

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage ctb_read --offline --locked` | 0 | **14 passed, 0 failed**（8 原 + 6 新） |
| 2 | `cargo test -p ct-storage ctb_write --offline --locked` | 0 | **18 passed, 0 failed**（16 原 + 2 新） |
| 3 | `cargo test -p ct-storage --offline --locked` | 0 | **194 passed, 0 failed** |
| 4 | `cargo test -p ct-testkit --offline --locked` | 0 | **17 passed, 0 failed** |
| 5 | `cargo run -p ct-testkit --offline --locked -- compare` | 0 | `fixture_count=10`、`exact=true`、`difference_count=0` |
| 6 | `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps` | 0 | 10/10 exact，0 diff |
| 7 | `bash scripts/check.sh` | 0 | `[check] all checks passed`（依赖守卫、unsafe 守卫、fmt、clippy `-D warnings`、workspace 全量测试） |

workspace 全量测试计数：`ct-core` 35、`ct-format` 18（含集成测试 `fixture_roundtrip` 4、`token_table` 5）、`ct-storage` 194、`ct-export` 0、`ct-import` 0、`ct-testkit` 17，全部 0 failed。

compare 10 个 fixture：`7zr.ctz`、`MULTI_NODE_TEST_FIXTURE.ctd`、`SourCherry`、`mimetype_ctb.ctb`、`test_pdf_unicode_link.ctd`、`test_документ.ctb`、`test_документ.ctd`、`test_документ.ctx`、`test_документ.ctz`、`test_папка`，全部 exact / 0 difference。

## 5. T2.4 blocker 复核（临时隔离 worktree）

方法：`git worktree add --detach /tmp/ct-fix-verify 17545c07`（T2.4 代码头），在该临时 worktree cherry-pick 本分支代码提交（落地为 detached `7dadd694`，不进 fix 分支、不进 T2.4 分支）；验毕已 `git worktree remove --force`，未改动 `/tmp/ct-t24`、主仓库或其他 worktree。

### 5.1 ct-storage 集成测试

| 命令 | 结果 |
| --- | --- |
| `cargo test -p ct-storage --offline --locked` | 194 lib + 4 roundtrip 集成 + 7 negatives，**全部 0 failed** |

### 5.2 roundtrip --all（主验收）

`cargo run -p ct-testkit --offline --locked -- roundtrip --all`（exit 0，JSON 摘要）：

```json
{
  "schema_version": 1,
  "mode": "all",
  "fixture_count": 9,
  "excluded_count": 1,
  "passed": 9,
  "failed": 0,
  "exact": true,
  "property": {
    "seed": 20261227,
    "cases": 100,
    "passed": 100,
    "failed": 0,
    "generator": "splitmix64-v1",
    "failures": []
  },
  "errors": []
}
```

- fixture 循环：9 passed，1 excluded（`SourCherry`，KD-15，与本 blocker 无关）；`test_документ.ctx` `status=passed`、`exact=true`、`difference_count=0`、`differences=[]`——F-02 的 `.ctx` 偏移漂移在真实往返中不再出现。
- property 循环：100 个生成用例全部通过（coverage：353 节点、312 锚点、127 富文本 span、104 表、57 codebox、41 嵌入文件、74 书签、72 Unicode 用例、14 空文档）。
- compare：`compare` 与 `compare --with-timestamps` 均 `fixture_count=10`、`exact=true`、`difference_count=0`。

### 5.3 仍需 T2.4 B 更新的探针（旧缺陷断言）

临时 worktree 上 ct-testkit 有 **3 个探针失败**，它们是 T2.4 分支里把旧缺陷钉为 expected-fail 的断言，fix 落地后必须由 T2.4 B 改为“已修复”断言；本任务未修改 T2.4 分支文件：

| 探针 | 旧断言（旧缺陷） | 修复后实测 | T2.4 B 更新方向 |
| --- | --- | --- | --- |
| `probe::f01_rich_single_plain_span_loses_verbatim_text` | `loaded != "hello plain world"` | 回读 `loaded == "hello plain world"`（丢字消失） | 改为 `assert_eq!` 语义相等断言 |
| `probe::f01_special_characters_reach_markup_error` | `save_ctb(...).is_err()`（实体触发 markup 桥接错误） | save 成功（`Ok`），文本 `a < b & "c"` 往返保留 | 改为 `is_ok()` + 往返文本/blocks 相等断言 |
| `probe::f02_cross_source_offset_drift_observed` | offsets `[2, 8]`（漂移） | offsets `[2, 7]`（漂移消失） | 期望值改为 `[2, 7]` |

同模块其余探针在 fix 后仍通过：`f02_ctb_source_offsets_preserved`（回读 `[2, 7]`，与新口径一致）、`f02_non_ctb_overbound_offset_is_rejected`（越界仍拒绝）、`plain_text_node_roundtrips_ctb` 及 H-02 N1–N7 全部通过。

> 说明：临时 worktree 的 `bash scripts/check.sh` 因上述 3 个旧缺陷探针失败而 exit 101；其余 gate（依赖守卫、unsafe、fmt、clippy、其他全部测试）通过。fix 分支自身 `check.sh` exit 0。

## 6. 根因 → 修复 → 验证对照

| Blocker | 根因 | 修复点 | 验证证据 |
| --- | --- | --- | --- |
| F-01 P1 单 span 富文本丢字 | reader 占位单 span；writer 误判占位回解析 | reader 按 syntax 解析 markup；writer 删启发式，直接 render | B7/B7b 往返 blocks 相等；探针 P1 实测回读原文 `hello plain world` |
| F-01 P2 实体报 Markup | writer 把纯文本当 XML 解析 | 富文本直接 `render_node_markup`（实体由 formatter 转义） | B7b `a < b & "c" dsecond` 往返相等；探针 P2 实测 save `Ok` |
| F-02 跨来源 offset 二次加 k | reader 未减 k；writer 按 provenance 豁免逆变换/校验 | reader `O_k = R_k - k`；writer 一律 `R_k = O_k + k` 并校验 | B7c raw `2, 4` / 回读 `2, 3`；ctx fixture roundtrip exact；探针实测 `[2, 7]` |

## 7. 残余风险与 C 审查要点

1. **`CtbWriteError::Markup` 变体保留但生产不可达**：writer 不再做 markup 解析，该变体仅为公开错误类型稳定而保留；C 可复核是否在后续 T2.4 收尾时一并移除（移除前需确认无外部 match）。
2. **解析失败口径**：reader 对损坏 markup 直接 `StorageError::Markup` 中止整库加载，与 ctd 侧错误传播风格一致；不做逐节点降级容错。
3. **负 raw offset 口径**：ctb reader 沿用“负 raw 拒绝”，与 ctd reader 的“非负钳到 0”口径不同；该差异来自本任务约束（hint §5 与旧 reader 行为），如后续对齐需在规格层统一。
4. **富文本空内容**：`parse_node_markup("")` 返回空 blocks；writer 对空富文本节点仍写 `<node></node>` 包装，空富文本/纯文本/空节点均有单测覆盖。
5. **未触碰面**：ctd / crypt / multifile 业务逻辑、ct-core、ct-format、ct-testkit、fixtures、scripts、status、known-diffs、Cargo.* 均无 diff；无 `unsafe`、无新三方依赖。
6. **T2.4 集成**：本修复不包含 T2.4 分支的 harness / generator / probe 代码；合并到 reimpl 前，需先完成 §5.3 三个探针的断言翻转，避免 T2.4 门禁把已修复行为判为回归。

## 8. 提交与分支

- 代码提交：`e1f2c33f` `fix(ct-storage): normalize ctb reader content and anchor offsets`（2 files changed, 382 insertions, 157 deletions）。
- 文档提交：见本报告与 `verify-T2.1.md` 追加记录（docs commit）。
- 推送：`origin agent/fix-ctb-norm`；不合并 reimpl，等待 A0 独立 C 审查后处理。

## 9. 独立 C 审查结论（回填）

- 审查对象：`agent/fix-ctb-norm @ bbcad3b4`（代码 `e1f2c33f`），隔离 worktree `/tmp/ct-av-fix-ctb`，`--offline --locked` 独立复跑。
- 结论：**PASS with minors**（可合并，无 BLOCKER/无 MAJOR）；报告 `/tmp/ct-fix-ctb-c-review.md`（237 行）。
- C 独立复跑：ct-storage 194 passed、ct-testkit 17 passed、compare / `--with-timestamps` 10/10 exact、`check.sh` exit 0；T2.4+fix 临时副本 `roundtrip --all` exit 0（9 passed / 1 excluded / 0 failed、`errors=[]`、property 100/100、`test_документ.ctx` exact）；独立探针确认 F-01 P1/P2 与 F-02 已消除。
- C findings（不阻断）：MINOR-1 本报告原 §4 测试计数标签误标（本提交已订正）；MINOR-2 ctb 负 raw 拒绝与 ctd 非负钳到 0 口径差异建议规格层后续统一；OBS-1 `CtbWriteError::Markup` 生产不可达；OBS-2 逆变换 `R=O+k` 可后续改 `checked_add`；OBS-3 reader 逐节点全表扫描；OBS-4 纯函数辅助 `unwrap_or(i64::MAX)`。
- C 核查通过：reader 富文本/纯文本/空内容分支、markup 错误映射、三表 `(raw, priority)` 稳定合并、平票优先级、`O=max(0,R-k)`、归一化后校验、最终稳定排序、`RawTables` 原样；writer 两处桥接 grep 无残留；写域干净、无 unsafe/新依赖、提交信息全英文、旧测试 hunk 无削弱/放宽断言。
- 后续动作：T2.4 B 翻转 3 个旧缺陷探针断言后复跑；MINOR-2/OBS 挂入后续硬化清单（A0 在 known-diffs / Gate 记录）。
