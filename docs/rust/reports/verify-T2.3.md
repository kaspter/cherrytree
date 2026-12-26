# T2.3 验证报告 — 加密容器与多文件目录写入器

- 分支：`agent/T2.3`（基线 `41246c67`）；对象：`crates/ct-storage/src/crypt/write.rs`、`crates/ct-storage/src/multifile/write.rs` 及对应 mod 导出/依赖边
- 验证时间：2026-12-27；环境：Linux，`CARGO_NET_OFFLINE=true`，所有 cargo 命令 `--offline --locked`
- 结论：**本地 PASS；oracle 1.7.4 三类产物互读 exit 0；既有 10 fixtures compare exact 0 diff；待 C1/C2 独立复核**。无 BLOCKER/MAJOR。

## 1. 规格对照（冻结契约 vs 实现）

| 规格条目 | 实现位置 | 结论 |
| --- | --- | --- |
| §2.2 冻结签名 `save_encrypted` / `save_multifile` | `crypt/write.rs::save_encrypted`、`multifile/write.rs::save_multifile` | 一致 |
| §2.3.1 `CryptWriteError` 9 变体 | `crypt/write.rs` 枚举 | 变体/`#[source]`/`#[from]` 一致，无多余公开变体 |
| §2.3.2 `MultifileWriteError` 11 变体 | `multifile/write.rs` 枚举 | 变体/`#[source]`/`#[from]` 一致，无多余公开变体 |
| §2.4 Debug/Display/Error/Send+Sync+'static、无 panic、不 `#[non_exhaustive]` | 两个枚举派生 thiserror；生产路径无 `unwrap/expect/panic!` | 通过（clippy `-D warnings`、unsafe 守卫） |
| §1.1.2 内层 `.ctb` 来自 `save_ctb`、`.ctd` 来自 `render_ctd` | `build_inner` | 一致 |
| §1.1.6 单条目、固定条目名 `7zr.ctb`/`7zr.ctd` | `ArchiveEntry::new_file(...)`；测试 `crypt_write_archive_has_single_canonical_entry` 直连 sevenz reader 断言 1 普通文件条目、条目名匹配 | 通过 |
| §1.1.4 头部不加密 | `set_encrypt_header(false)` | 通过 |
| §1.1.3 LZMA2 level 1 / dict 64 KiB / nice_len 32 / 单线程 | `Lzma2Options::from_level(1)`、`set_dictionary_size(64*1024)`、`set_nice_len(32)`；未设多线程 | 通过（参数可表达；压缩率差异不影响互读） |
| §1.1.5 AES-256-SHA256、power=19、随机盐/IV | `AesEncoderOptions::new(Password::from(password))`（sevenz 0.30.0 默认 power 19、随机 16 字节盐、随机 IV） | 通过 |
| §3.1 同目录临时文件 + 原子 rename、失败清理 | `.ctx-write-*`/`.ctz-write-*.tmp`，`sync_all` + `persist`；drop 清理 | 通过（单测覆盖成功路径与失败不残留；系统级 rename 失败未注入，见 §6） |
| §1.2.3 根 `subnodes.lst` 恒写、非根按需写 | `write_tree`/`write_node` | 通过 |
| §1.2.4 书签非空才写、悬空保留 | `write_tree` 书签分支；校验只要求 id 为正 | 通过 |
| §1.2.6 共享节点仅 `unique_id`/`master_id`，子节点独立落目录 | `render_node_xml` 共享分支；`write_node` 无条件递归子节点 | 通过（测试 `multifile_write_shared_node_xml_and_chain`） |
| §1.2.7/1.2.8 Png `.png`、EmbFile 哈希+扩展名、sha256sum 外置 | `write_blobs`/`render_png`/`render_embfile` | 通过（测试覆盖命名/多点/无扩展名/Unicode） |
| §1.2.9 Anchor/Latex 不落 blob | `write_blobs` 仅处理 Png/EmbFile | 通过 |
| §1.2.10 同名普通文件跳过重写、空 blob 落空文件、跨节点各自落盘 | `write_blob_if_absent`；测试 `multifile_write_blob_naming_and_per_node_storage`、`multifile_write_empty_blob_writes_empty_file` | 通过 |
| §1.2.11 前序遍历、兄弟顺序按模型 | `children_of` 顺序递归 | 通过 |
| §1.2.12 全量新写、非增量 | 镜像目录全量重建，不读旧目标 | 通过 |
| §3.4 路径安全：id 十进制、blob 名不含 file_name、不跟随符号链接 | 节点目录名 `id.raw()` 十进制；blob 名仅哈希+扩展；`symlink_metadata` 拒绝符号链接 | 通过（测试 `multifile_write_blob_path_is_safe_from_file_name`） |
| §4.2 依赖最小变更 | 根 Cargo.toml 仅 `compress` feature；ct-storage 仅 `sha2`；Cargo.lock 仅一条边 | 通过（git diff 见 §5） |
| §7.2 不改读侧/ctb/ctd 写入器/ct-core/ct-format/ct-testkit/fixtures/scripts/status/known-diffs | git status 仅含允许文件 | 通过 |

## 2. 本地测试证据（真实输出摘录）

- `cargo test -p ct-storage crypt_write --offline --locked` → **exit 0**；`running 10 tests` / `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 109 filtered out`
- `cargo test -p ct-storage multifile_write --offline --locked` → **exit 0**；`running 18 tests` / `test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 102 filtered out`
- `cargo test -p ct-storage --offline --locked` → **exit 0**；`test result: ok. 120 passed; 0 failed; 0 ignored; 0 filtered out`（既有 crypt_read/multifile_read/ctb_write/ctd_write 无回归）
- `cargo test -p ct-testkit --offline --locked` → **exit 0**；`test result: ok. 17 passed; 0 failed`
- `cargo run -p ct-testkit --offline --locked -- compare` → **exit 0**；`fixture_count=10, exact=true, difference_count=0`
- `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps` → **exit 0**；10 fixtures exact，0 diff
- `bash scripts/check.sh` → **exit 0**；依次 `dependency guard OK`、`unsafe guard OK`、`cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace`，末行 `[check] all checks passed`

测试过滤命名：`crypt_write_*` 10 个、`multifile_write_*` 18 个；完整清单见 `reports/T2.3.md` §10。

## 3. 往返语义等价（Rust 读 API）

- Rust 写出的 `.ctx`/`.ctz` 经 `load_encrypted` 读回：容器类型、条目名、节点前序与源模型一致；错口令落入 `CryptError::BadPasswordOrCorrupt`。
- Rust 写出的多文件目录经 `load_multifile` 读回：节点前序 `1,2,3,6,8,9,7,4,10,5`、书签 `[1,2]`、共享节点 `10.shared_master_id=Some(5)`；fixture `test_папка` 两 blob 字节与磁盘哈希与模型一致（`cmp` 一致）。
- 既有 10 fixtures（ctb/ctd/ctx/ctz/multifile）testkit compare 仍 exact，无读侧回归。

## 4. Oracle 互读证据（[O]）

- Oracle 二进制：`/home/user/Doubao/chats/38461984709403650/cherrytree/out/oracle-src/build/cherrytree`（CherryTree 1.7.4），经 `CT_ORACLE_BIN` 覆盖 `scripts/oracle/cherrytree.sh` 默认路径；无 `DISPLAY` 时 xvfb-run 兜底。
- 往返样例（由本地临时探针写出，探针未入库）：
  - `/tmp/ct-t23-oracle/roundtrip.ctx`：源 `test_документ.ctb` 模型，口令 `7zr`
  - `/tmp/ct-t23-oracle/roundtrip.ctz`：源 `test_документ.ctd` 模型，口令 `7zr`
  - `/tmp/ct-t23-oracle/multi`：源 `test_папка` 多文件目录模型
- 命令模板：
  ```bash
  CT_ORACLE_BIN=<bin> bash scripts/oracle/cherrytree.sh \
    -P 7zr -x <html_dir> -w <written.ctx|ctz|dir>
  ```

| 写出产物 | oracle 命令 | exit | 导出文件数 | 与原版 fixture 导出 `diff -rq` |
| --- | --- | --- | --- | --- |
| `roundtrip.ctx`（Rust） | `-P 7zr -x html_ctx -w roundtrip.ctx` | 0 | 17 | 仅 `index.html` `<title>` 由 `roundtrip.ctx` 替代 `test_документ.ctx`，其余 16 文件零差异 |
| `test_документ.ctx`（原版 fixture） | `-P 7zr -x html_ctx_orig -w fixtures/test_документ.ctx` | 0 | 17 | 基准 |
| `roundtrip.ctz`（Rust） | `-P 7zr -x html_ctz -w roundtrip.ctz` | 0 | 17 | 仅 `index.html` `<title>` 差异，其余零差异 |
| `test_документ.ctz`（原版 fixture） | `-P 7zr -x html_ctz_orig -w fixtures/test_документ.ctz` | 0 | 17 | 基准 |
| `multi`（Rust） | `-x html_multi -w multi` | 0 | 17 | `EmbeddedFiles/` 逐字节一致；仅 `index.html` `<title>` 由 `multi` 替代 `test_папка`，其余逐节点 HTML 零差异 |
| `test_папка/`（原版 fixture） | `-x html_multi_orig -w fixtures/test_папка` | 0 | 17 | 基准 |

- 错口令：对 `roundtrip.ctx` 传 `-P wrong`，oracle 日志 `ERROR: Data Error in encrypted file. Wrong password? : roundtrip.ctb`，`CtP7zaIface::p7za_extract retVal=2`。（GUI 进程整体退出码仍为 0，拒绝以日志 `p7za_extract retVal=2` 为准；与 T1.5 读侧错口令拒绝口径一致。）
- 非致命告警：AT-SPI DBus 缺失、`config.cfg missing`、环境缺 `dvipng` 时 LaTeX 位图栅格化 `system(dvipng …) returned 32512`；不影响导出 exit 0，与 T2.1/T2.2 口径一致。
- 多文件 blob 字节复核：原 fixture `5fca3acaf280d30c46d74bf1a281324ceda43272ddad16942010a1cbfcda3107.png`、`e3e7946d63c8627b1d0633cd03b18493166ddd2c0fa1b8b17bc7c590abaa8bcb.txt` 与 Rust 写出目录内同名文件 `cmp` 一致。

## 5. 依赖与锁文件 diff（规格 §4.2）

```
Cargo.toml
- sevenz-rust2 = { version = "=0.30.0", default-features = false, features = ["aes256"] }
+ sevenz-rust2 = { version = "=0.30.0", default-features = false, features = ["aes256", "compress"] }

crates/ct-storage/Cargo.toml
+ sha2 = { workspace = true }

Cargo.lock
  "sevenz-rust2",
+ "sha2",
  "tempfile",
```

无新包、无版本浮动；未引入其他 sevenz 可选特征或 baseline 外三方 crate；无 `unsafe`、无外部 7z/7za 子进程。

## 6. 上游差异与残余风险（交 C 复核）

1. **故障注入未覆盖**：临时文件写失败、`sync_all` 失败、rename 失败、备份回滚失败未做系统级故障注入；成功路径与「失败不残留临时文件」由单测间接覆盖。`save_encrypted` 内层 SQLite 临时文件依赖 `NamedTempFile` drop 清理。
2. **节点 XML 字节保真**：富文本槽按 ct-format 规范序列化（KD-08），与旧 fixture 中逐槽独立 `<rich_text>` 的字节布局可不等价；读侧 canonical 投影 exact，oracle HTML 语义等价。
3. **富文本槽原语复用方式**：规格 §3.3 指向 `ctd::write_anchors::render_slots`，该模块在 ctd 内为私有；为遵守 §7.2「不改 ctd 写入器主体」，写侧在 `multifile/write.rs` 内复刻了同口径的槽剥离逻辑（剥除声明与 `<node>` 包装），转义/控制字符仍经 `crate::ctd::write` 的 `escape_text/escape_attr/check_control_char`。未向 ctd 模块追加任何 pub(crate) 透传项。
4. **书签存在性**：写侧只校验书签 id 为正，不校验目标节点存在（规格 §1.2.4/§3.2 允许悬空书签保留，对齐读侧）。
5. **大文档/编码器资源**：未对 >512 MiB 内层文档做真实大样本（超限分支由 `check_inner_size` 守卫）；LZMA2 编码器内存由 sevenz-rust2 默认约束，单线程；并发写无文件锁（规格 §9.6 范围外）。
6. **表格片段**：保留片段仅做 row/cell 子串存在性检查与 C0 扫描，不做 XML 良构解析（沿用 T2.2 OBS-4/OBS-6 设计口径）。
7. **EmbFile 空 `file_name`**：模型不变量下不会出现；越界构造落 `Unsupported`（规格 §9.4）。

## 7. 给 C1/C2 的审查要点

- 两个枚举是否与 §2.3.1/§2.3.2 冻结一致：变体名、字段、`#[from]`、`#[source]` 位置；有无多余公开项；`Send+Sync+'static`。
- 加密容器：扩展名/口令前置顺序；内层字节来源；单条目固定名；头部不加密；方法链 AES 在外层；LZMA2 参数映射；临时文件前缀/后缀、原子 rename、失败清理与原目标不变；口令不落盘、不回显。
- 多文件：索引规则（根恒写/按需写/CSV 顺序）；共享节点只写引用不克隆内容；blob 摘要/命名/扩展名/去重/外置类别；节点 XML 不内联子节点；书签保序与悬空保留；镜像目录与备份前缀、原子切换失败回滚。
- 校验顺序：id → 共享链 → offset → 表格 → 类别 → 控制字符；负向用例变体字段是否正确。
- 边界合规：未改 `crypt/read.rs`、`multifile/read.rs`、`ctb/**`、`ctd/**`、`ct-core/**`、`ct-format/**`、`ct-testkit/**`、fixtures、scripts、status.json、known-diffs.md；锁文件仅一条边；无 `unsafe`、无新 crate、无外部进程。
- 单测独立性：全部独立 tempdir，不依赖时钟/网络/固定路径；负向用例不断言错误消息文本。
- 复核口径：D1 语义等价（时间戳归一化后逐值相等），不要求与上游旧 fixture 字节相等。

## 8. 独立 C 复核结论（A0 回填）

- **最终结论：PASS with minors，可合并，无 BLOCKER/MAJOR**（reviewed `agent/T2.3 @ 8c37327b`，隔离 worktree `/tmp/ct-av-t23` + 全新 target，报告 `/tmp/ct-t23-c-review.md`）。
- 独立复跑（exit 0）：`crypt_write` **10 passed**；`multifile_write` **18 passed**；`ct-storage` **120 passed**；`ct-testkit` **17 passed**；`compare` 与 `--with-timestamps` 10 fixtures `exact=true, difference_count=0`；`scripts/check.sh` 依赖守卫/unsafe/fmt/clippy `-D warnings`/workspace 测试全绿。
- 写域/依赖干净：`41246c67` 规格 → `2154b3e0` 代码 → `8c37327b` 文档；读侧/ctb-ctd 写入器/ct-core/ct-format/ct-testkit/fixtures/scripts/known-diffs 未改；依赖仅 `sevenz-rust2` 追加 `compress`（版本仍 `=0.30.0`）+ `ct-storage` 追加 `sha2` workspace 边（`Cargo.lock` 仅一条边、无新包/版本浮动）；无 unsafe、无外部 7z 子进程。
- 独立核对通过：API/错误契约（CryptWriteError 9 变体、MultifileWriteError 11 变体含 `Xml(#[from] CtdWriteError)` 字段/`#[from]`/`#[source]`/Display/Error、无多余公开项）；AES-256-SHA256 power=19 + 随机盐/IV、LZMA2 level1/dict64KiB/nice_len32/单线程、头不加密、单条目 `7zr.ctb/7zr.ctd`；多文件根 subnodes 恒写/书签按需/共享节点仅 `unique_id/master_id`/blob SHA-256 小写 hex+受控扩展名、恶意名（`../x`/`a/b`/多点/大写/非 ASCII）不越界、镜像+.ct-mf-bak 回滚无残留；`ctd` 槽渲染逐行比对等价（未漏 KD-05/06/08、C0 扫描、表格 col_widths、offset 逆变换）；oracle 1.7.4 对 Rust 写出的 `.ctx`/`.ctz`/多文件目录全部 exit 0、各 17 文件、除 `index.html` `<title>` 随文件名外零差异，共享节点 10↔5 XML 逐字节一致；12 项独立对抗探针全过（缺失 master/自指环/互环/悬空书签/空 EmbFile 名/offset 越界/空表/瞬态 Link/C0/缺父目录/普通文件目标/symlink 目标/恶意文件名/空文档/256KiB 大 blob/空 blob/目录替换幂等/错口令/多锚点顺序/CodeBox+LaTeX）。
- **登记 MINOR（不要求返工，留后续硬化/T2.4）**：
  - MINOR-1（可维护性）：`multifile/write.rs` 复刻/双份维护了 ctd 渲染/校验原语（render_slots、validate_content、validate_table、表格/锚点/CodeBox/EmbFile 渲染）；当前独立比对等价，无漂移；建议后续上提为 `pub(crate)` 共享原语（需单独任务，不在本任务写域）。
  - MINOR-2（格式）：multifile `node.xml` 槽位行多 4 空格前缀（ctd 单文件无此前缀），仅行首空白、语义/读侧不受影响；后续可统一 prettifier 或固定口径，不阻断合并。
- OBS 登记：空 EmbFile 名写侧收紧；oracle 错口令为 GUI 对话框阻塞（CLI 非零退出不可验，Rust 读侧 `BadPasswordOrCorrupt` 两类已探针覆盖）；产物模式 0600；rename 失败/只读父目录无故障注入单测；内层 CTB 先生成再做 512MiB 边界；布尔属性全量写出沿用 T2.2 口径。
- 合并记录：`854b5545 merge: T2.3 encrypted and multifile writers`（reimpl）；合并后集成复跑 `ct-storage` **186 passed**、`ct-testkit` **17 passed**、10 fixtures compare `difference_count=0`、`scripts/check.sh` 全绿。
