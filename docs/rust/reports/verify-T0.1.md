# AV 复核 T0.1

- 审查对象：`agent/T0.1` @ `f307e699`
- 方式：`git worktree add --detach /tmp/ct-av-t01 f307e699` 干净检出后由 AV 独立重跑
- 结果：PASS

| 检查 | 结果 |
| --- | --- |
| `cargo metadata --no-deps --format-version 1` | exit 0 |
| `cargo build --workspace` | exit 0 |
| `cargo test --workspace` | exit 0 |
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| 11 个成员数（Cargo.toml） | 11，与计划 §3 一致 |
| 每个 crate 根 `#![forbid(unsafe_code)]` | 11/11 通过 |
| 依赖边界（无 gpui/rusqlite 进入 ct-core 等） | 骨架无外部依赖，通过 |
| 无 >1 MB 入库文件、无 out/ 跟踪 | 通过 |

## 结论

T0.1 验收通过，可标记 done。无整改项。
