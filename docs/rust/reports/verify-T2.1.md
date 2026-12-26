# T2.1 验证记录（本地 B 门禁 + 独立 C1/C2 复核待安排）

- 结论：**PASS with minors**（本地无 Blocker / Major / Minor 代码问题；两项过渡补偿为待复核 OBS/风险项，见 §5；独立 C 复核由 A0 安排后回填）
- 被验分支：`agent/T2.1`（基线 `reimpl @ ac7ad834`，规格提交 `0c163803`，代码提交 `bbcd619b`）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27
- 复核范围：`crates/ct-storage/src/ctb/write.rs`、`crates/ct-storage/src/ctb/mod.rs`、`crates/ct-storage/Cargo.toml`、`Cargo.lock`、本任务报告/handoff/verify；未改 `ctb/read.rs`、`ctd/**`、`crypt/**`、`multifile/**`、`ct-core/**`、`ct-format/**`、`ct-testkit/**`、fixtures、`scripts/**`、`status.json`、`known-diffs.md`

## 1. 写域与合规

`git status --short`（代码提交前）改动限于 `Cargo.lock`、`crates/ct-storage/Cargo.toml`、`crates/ct-storage/src/ctb/mod.rs`、新增 `crates/ct-storage/src/ctb/write.rs`。

- 生产依赖：仅新增 workspace 本地 `ct-format = { path = "../ct-format" }`；无 baseline 外三方生产依赖。
- `unsafe`：workspace `unsafe_code = "forbid"` 与 crate root `#![forbid(unsafe_code)]` 生效；unsafe 守卫通过，无 `unsafe`/`no_mangle`。
- `cargo fmt --all --check` 与 `cargo clippy --workspace --all-targets -- -D warnings` 通过；无未用依赖/死代码告警（`inverse_anchor_offsets` 为规格允许的 `pub(crate)` 测试纯函数，标注 `#[allow(dead_code)]`）。

## 2. 必跑验收（offline + locked）

环境：`export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true`。

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage ctb_write --offline --locked` | 0 | **16 passed, 0 failed, 0 ignored** |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **67 passed, 0 failed**（原 51 + 新增 16） |
| 3 | `cargo test -p ct-testkit --offline --locked` | 0 | 17 passed, 0 failed |
| 4 | `cargo run -p ct-testkit --offline --locked -- compare` | 0 | `fixture_count=10`、`exact=true`、`difference_count=0` |
| 5 | `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps` | 0 | 10 个 fixture 全部 exact，0 diff |
| 6 | `bash scripts/check.sh` | 0 | `[check] all checks passed`：依赖守卫、unsafe 守卫、fmt、clippy `-D warnings`、workspace 全量测试全绿 |

workspace 测试计数：`ct-core` 35、`ct-format` 18、`ct-storage` 67、`ct-testkit` 17（其余 crate 4/5），全部 0 failed。

## 3. 规格/实现对照抽查

| 检查项 | 规格（ctb-write v1.0） | 实现位置 | 实测 |
| --- | --- | --- | --- |
| API 签名 | §1.1：`save_ctb(path: impl AsRef<Path>, document: &Document) -> Result<(), CtbWriteError>`，导出 `ct_storage::ctb` | `write.rs` `save_ctb`、`mod.rs` 导出 | 签名/导出一致 |
| 错误矩阵 | §1.3：`Io/Sqlite/Markup/InvalidDocument/Core`，thiserror，`Send+Sync+'static`，不 panic | `CtbWriteError` | 编译满足；B10 悬空 master/越界 offset → `InvalidDocument`；C1 父目录缺失 → `Io`；Core 由树操作 `#[from]` 传播 |
| 六表 DDL | §2：列名/顺序/类型冻结 | `DDL_STATEMENTS` | 原始 schema 单测逐列断言 `node(13)/codebox(10)/grid(6)/image(8)/children(4)/bookmark(2)` |
| 位域 | §4.1/§14：复用 `NodeData` 编码；富文本位由 syntax 派生；`has_*` 派生 | `write_ctb_tables` | node4 `is_ro=91`、`is_richtxt=133693447`；level 节点 6=3、8=1、9=2；readonly/custom_icon 往返还原 |
| 逆变换 | §5.1：`R_k = O_k + k`；offset → codebox/grid/image → 稳定序 | `plan_anchors`、`inverse_anchor_offsets` | B4 同 offset codebox/grid/image raw `0,1,2`；fixture node5 raw `28,39,49,51,61,79,98` 与三表行一致 |
| 四类 image | §5.4 | `write_image_png/anchor/latex/emb_file` | B3：PNG blob/link；anchor 折叠 `state:coll`/展开空/None 空；LaTeX `__ct_special.tex` UTF-8 blob；EmbFile filename 原样 + time；空 blob 绑定空字节 |
| 共享节点 | §3.3：无 node/锚点行；`master_id` 正确；悬空拒绝 | `write_ctb_tables`、`validate_document` | B5：主节点 1 行 codebox；两 shared 无 node/锚点行、master_id=主节点；B10 悬空 master `InvalidDocument` |
| 书签 | §7：全局 1-based；悬空保留 | `write_ctb_tables` 末尾 | B6 `(first,1)`、`(99,2)` |
| 事务/原子性 | §8：显式事务、同目录临时文件、fsync、原子 rename、失败清理、原文件不变 | `save_ctb`/`write_document_to_temp`/`drop_temp_artifacts` | C1 缺失父目录 `Io`；C2 失败后目标字节不变、无 `-journal/-wal/-shm` 残留；C4 覆盖写读回第二份文档 |
| 富文本/纯文本 | §6.1/§6.2/§6.3 | `node_text` | B7 全 span 属性渲染→解析往返相等；B8 空树六表零行；空富文本节点输出空 `<node></node>` 包装 |
| Link 瞬态 | §5.4：不落库 | `write_anchors` `AnchoredObject::Link` 分支 | 直接跳过，不产生行 |

## 4. 原版 oracle 互读证据

- 二进制：`CT_ORACLE_BIN=/home/user/Doubao/chats/38461984709403650/cherrytree/out/oracle-src/build/cherrytree`（脚本 `scripts/oracle/cherrytree.sh`，缺 `xvfb` 时脚本自行处理无头环境）。
- 步骤：一次性测试把 `test_документ.ctb` 经 `load_ctb → save_ctb` 写到临时目录 `roundtrip.ctb`；再执行
  `bash scripts/oracle/cherrytree.sh -x /tmp/ct-t21-oracle/html -w /tmp/ct-t21-oracle/roundtrip.ctb`。
- 结果：**exit 0**；导出目录 17 个文件（`index.html`、10 个节点 HTML、`EmbeddedFiles/5-йцукенгшщз.txt`、`images/5-1.png`、`images/5-2.png`、`home.svg` 与 res 资源）。
- 对照：同一脚本导出原 fixture `test_документ.ctb`，`diff -r` 两目录仅剩 `index.html` 标题差异（标题取自文件名 `roundtrip.ctb` vs `test_документ.ctb`）；嵌入文件与 PNG `cmp` 逐字节一致。
- 非致命告警：环境缺 `dvipng`，LaTeX 位图渲染日志报错（`system(dvipng --version)` 返回 32512），不影响退出码与其余导出；与规格 §11.2「缺 dvipng 的 LaTeX 位图日志非致命」一致。
- 临时测试与产物未入库（`crates/ct-storage/tests/` 一次性文件已删除；产物在 `/tmp`）。

## 5. 过渡补偿待复核（OBS / 风险项，不阻塞合并）

写入器对 T1.2 `.ctb` 读取器两项过渡占位做了临时桥接，**C 复核需重点确认口径**：

1. **`node.txt` markup 占位补偿**（`node_text`）：识别单 unstyled span 占位后 `parse_node_markup` 还原 IR 再渲染；真实 IR 直接渲染。风险：占位形态误判（真实富文本节点恰好单 span 纯文本）会走解析路径，parse→render 等价，不产生语义差异。
2. **anchor offset 未归一化补偿**（`legacy_ctb_projection`）：`storage_kind == Ctb` 时 offset 原样回写、跳过 `O <= char_len` 校验；其余来源走 `R_k = O_k + k` 逆变换。风险：provenance 误判会导致 offset 重复加回/未加回；待 `.ctb` 读取器补齐 markup 解析与 offset 归一化后，两处补偿必须一并移除。

建议：读取器加固任务（markup 解析进 `NodeContent`、offset 扣除占位字符）落地后，回填本记录并删除 `write.rs` 中两处桥接分支。

## 6. Findings（B 自检，待 C 复核回填）

- O-1 两项过渡补偿的 provenance/形态判定依赖读取器当前占位状态，属临时桥接，见 §5。
- O-2 `inverse_anchor_offsets` 纯函数内部用 `i64::MAX` 兜底转换（规格 §1.2 允许的测试纯函数）；生产路径 `plan_anchors` 走显式 `try_from` 并映射 `InvalidDocument`，不依赖该兜底。
- O-3 未覆盖：`.ctx/.ctz` 加密容器往返、多文件目录往返（T2.3/T2.4/T2.6 范围）；`.ctd` 写出（T2.2 范围）。
- O-4 本任务未实现 `_fix_db_tables` 等价补列（总是新建当前 schema 库，规格 §0.4 允许）；旧库原地升级不在本任务范围。
- 独立 C1 复核结论（2026-12-27，隔离 worktree @ `a6c27181`，报告 `/tmp/ct-t21-c-review.md`）：**PASS with minors，可合并，无 BLOCKER/MAJOR**。独立复跑：`ctb_write` 16 passed；`ct-storage` 67 passed；`ct-testkit` 17 passed；`compare`/`--with-timestamps` 10/10 exact；`check.sh` 全绿。写域干净（`ctb/read.rs` 0 diff；无 unsafe/新三方依赖）；六表 DDL 列序/类型逐字一致；node5 向量 `28,38,47,48,57,74,92 → 28,39,49,51,61,79,98` 独立复算一致；oracle 1.7.4 导出 exit 0、正文/资源逐字节相同，仅 `index.html` 标题随输入文件名变化属预期。
  - **F-01 MINOR（补偿 A）**：markup 占位启发式误判——真实 IR 富文本节点若恰好单 plain span，会被误判为读取器占位（C 探针 P1 丢字、P2 含 `< & "` 报 `Markup`）。当前管线仅由 T1.2 读取器独占产出，暂不可达、无 fixture 命中。**强制挂账**：读取器加固时必须改用显式 provenance 标记或收紧判据并删除桥接，落地前不得引入会构造 Ctb 标记富文本的上游路径。
  - **F-02 MINOR（补偿 B）**：offset 桥接以 `storage_kind == Ctb` 替代“offset 是否已归一化”的语义事实，豁免逆变换与长度校验；当前自洽必要，**强制挂账**为读取器归一化落地后的撤销项，过渡期保留 raw 越界防御校验。
  - F-03 MINOR：rename 后未 fsync 父目录（规格 §8.1 未强制）；F-04–F-09 OBS：Link 瞬态跳过无单测、`i64::MAX` 纯函数兜底、共享节点锚点不落盘、bookmark 目标未校验、逆变换未 checked_add、空 blob 0 长 BLOB 等价、其他容器/.ctd 属后续任务。C 对抗探针另验证了特殊字符/`\0` blob 往返一致、目标为目录→`Io`、失败后原文件字节不变且无 journal/wal/shm 残留、超界 offset 拒绝、悬空书签保留、错误类型 `Send+Sync+'static`。
- 合并记录：`24dc82a4 merge: T2.1 ctb writer`（reimpl）；合并后集成复跑 `cargo test -p ct-storage --offline --locked` 92 passed、10 fixtures compare `difference_count=0`、`scripts/check.sh` 全绿。

## 7. A0 fix 回填（2026-12-27，分支 `agent/fix-ctb-norm` @ `e1f2c33f`）

§5 两项过渡补偿与 §6 F-01/F-02 挂账项已由 A0 隔离修复撤销，本记录为追加回填，不改动上述历史结论：

- **补偿 A（`node_text` 占位启发式）已移除**：writer 不再识别单 plain span 占位并回解析；富文本节点一律 `render_node_markup`，纯文本 `plain_text()`。F-01 P1（丢字）/ P2（实体报 Markup）在 T2.4 探针中实测消失。
- **补偿 B（`legacy_ctb_projection` offset 桥接）已移除**：writer 不再按 `storage_kind == Ctb` 豁免 `R_k = O_k + k` 逆变换与 `O <= char_len` 校验；同时 ctb reader 落地 markup 解析与 `O_k = R_k - k` 归一化。F-02 跨来源 `.ctx` 偏移漂移在 roundtrip --all 中消失（ctx fixture exact，0 diff）。
- 详细根因、公式、验收计数与待 T2.4 B 翻转的探针清单见 `docs/rust/reports/fix-ctb-normalization.md`。
