# T1.3 独立复核（干净 worktree）

- 结论：**PASS**
- 复核对象：`reimpl` @ `9cdb6473`（merge `agent/T1.3` `d7f9569f`；merge parent `cba6fb2c`，基线 `cba6fb2c`）
- 方式：`git worktree add --detach /tmp/ct-av-t13 9cdb6473` + 全新 `CARGO_TARGET_DIR=/tmp/ct-av-t13-target`，全命令 `--offline --locked`（`CARGO_NET_OFFLINE=true`），不改动主工作树/主 target。

## 复核命令与结果

| 命令 | 结果 |
| --- | --- |
| `cd /tmp/ct-av-t13 && export PATH="$HOME/.cargo/bin:$PATH" && export CARGO_TARGET_DIR=/tmp/ct-av-t13-target && export CARGO_NET_OFFLINE=true && cargo test -p ct-storage ctd_read --offline --locked` | exit 0；`test result: ok. 11 passed; 0 failed; 0 ignored` |
| `… cargo test -p ct-testkit --offline --locked` | exit 0；`test result: ok. 9 passed; 0 failed`（lib）+ 0 tests（bin/doc） |
| `… cargo run -q -p ct-testkit --offline --locked -- compare --fixture test_документ.ctd` | exit 0；`exact=true`，`difference_count=0`，`differences=[]` |
| `… compare --fixture test_pdf_unicode_link.ctd` | exit 0；`exact=true`，`difference_count=0`，`differences=[]` |
| `… compare --fixture MULTI_NODE_TEST_FIXTURE.ctd` | exit 0；`exact=true`，`difference_count=0`，`differences=[]` |
| 上述三份 fixture 分别加 `--with-timestamps` | 均 exit 0；`exact=true`，`difference_count=0` |
| `cd /tmp/ct-av-t13 && export PATH="$HOME/.cargo/bin:$PATH" && export CARGO_TARGET_DIR=/tmp/ct-av-t13-target && export CARGO_NET_OFFLINE=true && bash scripts/check.sh` | exit 0；`[check] all checks passed`（依赖守卫、unsafe 守卫、fmt --check、clippy -D warnings、全 workspace 测试） |

## 关键复核点

- **范围与写域**：改动为 `crates/ct-storage/src/ctd/{mod.rs,read.rs}`、`crates/ct-storage/{Cargo.toml,src/lib.rs}`、根 `Cargo.toml`/`Cargo.lock`、`crates/ct-testkit/{Cargo.toml,src/lib.rs,src/main.rs,src/compare.rs}` + 新增 `crates/ct-testkit/src/compare_ctd.rs`、`docs/rust/spec/ctd-schema.md`、任务卡/handoff/报告；未改 fixtures、门禁脚本、`ct-core` 或其他 crate 业务源码。`quick-xml`/`base64` 从 workspace metadata baseline 提升并锁定版本，未引入 baseline 之外依赖。
- **只读与 unsafe**：`load_ctd` 只读文件字节并解析，不写任何 `.ctd` 文件；`scripts/check.sh` 的 unsafe 守卫通过，所有新增 Rust 代码无 `unsafe`。
- **历史兼容矩阵**：`ctd-schema.md` §2 覆盖 `master -- src/ct/ct_storage_xml.cc` 从 `551237c2` 到 `5f3fe692` 的 16 组演进（含 `8884a73e` ts_lastsave、`80240171` indent、`7fb5f99b` 重复 id 差异、`07fbfa28` nosearch、`82143b72` LaTeX、`6628e886`/`e6b191a8` 轻量表、`6f8bc0ca` 共享节点、`6fd65746` 空表差异、`61fca359` 文件名消毒、`4902af45` italic/underline/strikethrough、`5cb20c93` 畸形属性容错、`51a73d9e`/`f4b21fef`/`5f3fe692` 编码差异），并给出旧文件属性缺省矩阵与 §0 上游差异说明。
- **offset 归一化自证**：fixture 实测归一口径写入 `ctd-schema.md` §4.4.1：`test_документ.ctd` node5 raw `28,39,49,51,61,79,98` → normalized `28,38,47,48,57,74,92`（text_len 201）；`MULTI_NODE_TEST_FIXTURE.ctd` node2 raw `18,28,38` → `18,27,36`（text_len 37）。单测 `ctd_read_missing_offsets_default_to_normalized_text_position` 与 `ctd_read_handles_bom_entities_cdata_comments_and_forward_shared_chain` 覆盖缺省偏移、BOM/CDATA/实体/前向共享链/书签去重；`ct-testkit` 独立 truth parser 同口径比对零差异。
- **compare 真值隔离与共享节点去重**：`compare_ctd.rs` 真值侧使用独立 `quick-xml` DOM parser 和直接 XML canonical 投影（不复用 `ct-storage` 投影）；loaded 侧由 `ct_storage::ctd::load_ctd` 的 `Document` 构造。共享节点 clone 的 anchors 不计入 canonical 的 `codeboxes`/`grids`/`images`（`test_документ.ctd` 修复前实测 2/4/8 vs truth 1/2/4，修复后全零差异）；`grids[].is_light` 已纳入真值与 loaded 比较。
- **边界声明**：T1.3 `NodeContent.blocks`/`TextSpan` 为 `<rich_text>` XML 槽直接投影，`ct_parser` token 全表规范化归 T1.4；`.ctd` compare 的 `nodes[].txt` 为扁平文本、不比较 span 样式（T1.4/T1.7 扩展）；重复 id/空表/非 UTF-8 编码等差异与下游约束已写入 `ctd-schema.md` §0/§6（含 `.ctb` raw offset 处理提示与 T2.2 逆变换公式）。

## 清理

- `/tmp/ct-av-t13`（worktree）与 `/tmp/ct-av-t13-target` 复核后由执行者移除；`git worktree list` 仅余主工作树。