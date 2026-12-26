# T1.2 独立复核（干净 worktree）

- 结论：**PASS**
- 复核对象：`reimpl` @ `74bb1ed69b8c3afec2e6e404c053e073fc251b9e`（merge `agent/T1.2` `1038782a`；merge parent `e60b31fe`，基线 `942e54b1`）
- 方式：`git worktree add --detach /tmp/ct-av-t12 74bb1ed69b8c3afec2e6e404c053e073fc251b9e` + 全新 `CARGO_TARGET_DIR=/tmp/ct-av-t12-target`，全命令 `--offline --locked`，不改动主工作树/主 target。

## 复核命令与结果

| 命令 | 结果 |
| --- | --- |
| `cd /tmp/ct-av-t12 && export PATH="$HOME/.cargo/bin:$PATH" && export CARGO_TARGET_DIR=/tmp/ct-av-t12-target && cargo test -p ct-storage ctb_read --offline --locked` | exit 0；`test result: ok. 8 passed; 0 failed; 0 ignored` |
| `… cargo run -q -p ct-testkit --offline --locked -- compare --fixture test_документ.ctb` | exit 0；`exact=true`，`difference_count=0`，`differences=[]` |
| `… cargo run -q -p ct-testkit --offline --locked -- compare --fixture mimetype_ctb.ctb` | exit 0；`exact=true`，`difference_count=0`，`differences=[]`（旧 schema 覆盖） |
| `cd /tmp/ct-av-t12 && export PATH="$HOME/.cargo/bin:$PATH" && export CARGO_TARGET_DIR=/tmp/ct-av-t12-target && bash scripts/check.sh` | exit 0；`[check] all checks passed`（依赖守卫、unsafe 守卫、fmt --check、clippy -D warnings、全 workspace tests） |

## 关键复核点

- **范围与写域**：改动为 `crates/ct-storage/src/ctb/**`、`crates/ct-storage/{Cargo.toml,src/lib.rs}`、根 `Cargo.toml`/`Cargo.lock`、`crates/ct-testkit/{Cargo.toml,src/lib.rs,src/main.rs,src/compare.rs}`、`docs/rust/spec/ctb-schema.md`、任务卡/handoff/报告；未改 fixtures、门禁脚本、`ct-core` 或其他 crate 业务源码。计划“5 张表”笔误已在任务卡与 `ctb-schema.md` §0 明确为实际 6 表。
- **只读性**：`load_ctb` 仅以 `SQLITE_OPEN_READ_ONLY` 打开并执行 `PRAGMA quick_check`/`PRAGMA table_info`/`SELECT`；未调用 `_fix_db_tables` 或写语句；单测 `ctb_read_open_is_read_only_and_does_not_alter_legacy_schema` 验证旧库加载前后 `sqlite_master` 不变。
- **旧 schema 矩阵**：`ctb-schema.md` 覆盖 master 47 commits 与 future 18 commits 中的关键演进（`9983e7d8`/`551237c2`/`157ef11e`/`edcf866a`/`7534c284`/`07fbfa28`/`6f8bc0ca`/`4902af45` 等），并给出 6 表必需列/旧可选列默认（node ts、image filename/link/time、children master_id）；实现与文档一致。
- **模型映射**：两份 `.ctb` fixture 全模型断言通过（`test_документ.ctb` 10 节点含 shared master 5、7 锚定对象、位域 91/133693447 与 level 3/1/2；`mimetype_ctb.ctb` 3 列 children、REAL 时间戳截断）；合成测试覆盖图片四类判定顺序、header anchor `Expanded/Collapsed/None`、`TEXT`/`REAL` 时间解析、空 justification→Left、light table 检测、缺失/越界/损坏路径。
- **compare 真值隔离**：`ct-testkit` 通过自身 rusqlite 查询直接读取原 6 表作为 truth，`ct-storage` 读取器输出 `RawTables` 作为 loaded；两侧独立按 canonical-dump 规则归一化后做 JSON Pointer diff，非同一函数自证；两份 fixture 零差异（含 `children.master_id` NULL vs 0、REAL 时间戳、旧 grid XML、blob SHA-256/长度）。
- **边界声明**：T1.2 `NodeContent.blocks` 为单 unstyled span 原样保存 `node.txt`（富文本 XML 解析归 T1.4）；`ct-testkit compare` 仅支持 `.ctb`（全量 harness 归 T1.7）；`EmbeddedFile.file_name` 原始保留，消毒提示已记录于 `ctb-schema.md` §4.3/§6。

## 清理
- `/tmp/ct-av-t12`（worktree）与 `/tmp/ct-av-t12-target` 复核后由执行者移除；`git worktree list` 仅余主工作树。