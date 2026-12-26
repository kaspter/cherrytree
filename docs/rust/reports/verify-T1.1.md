# T1.1 独立复核（干净 worktree）

- 结论：**PASS**
- 复核对象：`reimpl` @ `1e52bd2f7b72006bbf2c8dce0cde4b835065b43c`（merge `agent/T1.1` `94f15d16`；merge parent `f7076219`）
- 方式：`git worktree add --detach /tmp/ct-av-t11 1e52bd2f` + 全新 `CARGO_TARGET_DIR=/tmp/ct-av-t11-target`，不改动主工作树/主 target。

## 复核命令与结果

| 命令 | 结果 |
| --- | --- |
| `cd /tmp/ct-av-t11 && export PATH="$HOME/.cargo/bin:$PATH" && export CARGO_TARGET_DIR=/tmp/ct-av-t11-target && cargo test -p ct-core --offline --locked` | exit 0；`test result: ok. 35 passed; 0 failed; 0 ignored`；Doc-tests `0 passed` |
| `cd /tmp/ct-av-t11 && export PATH="$HOME/.cargo/bin:$PATH" && export CARGO_TARGET_DIR=/tmp/ct-av-t11-target && bash scripts/check.sh` | exit 0；`all checks passed`（dependency guard OK、unsafe guard OK、cargo fmt --check OK、clippy -D warnings OK、全 workspace tests OK） |

关键复核点：
- `crates/ct-core/Cargo.toml` 仅依赖 `bitflags.workspace`、`thiserror.workspace`；无 IO/GUI/time/rusqlite/quick-xml 依赖，无 `unsafe`。
- 位域单测含 fixture 实测向量：`is_ro=91`、`is_richtxt=133_693_447`、`level=3/1/2`；未知位保真测试通过。
- 树操作单测覆盖自动/显式 id、插入越界、重复 id、根不可变、重排/换父、防环、拒绝操作不改结构、子树移除前序返回。
- 锚定对象单测覆盖 8 个 `AnchorKind`、投影/可变性与 `Link` 非持久化。
- 契约文档 `docs/rust/spec/core-model.md` 与实现字段、位图、错误表一致；14 字段计数、位域移位、锚定对象存储字段映射逐项核对无差异。
- 写域核对：改动均在 `crates/ct-core/**`、`docs/rust/spec/core-model.md`、任务卡/handoff/报告及 A0 共享依赖文件 `Cargo.toml`/`Cargo.lock`；未触碰 fixtures/门禁脚本/其他 crate 源码。

## 清理
- `/tmp/ct-av-t11`（worktree）与 `/tmp/ct-av-t11-target` 复核后由执行者移除。
