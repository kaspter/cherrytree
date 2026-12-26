# AV 复核 T0.5

- 审查对象：`agent/T0.5` @ `8e79cd13`
- 方式：干净 worktree `/tmp/ct-av-t05` 独立重跑
- 结果：PASS

| 检查 | 结果 |
| --- | --- |
| `bash scripts/check.sh` | exit 0 |
| `cargo run -p ct-testkit -- list \| wc -l` | 67 |
| `cargo run -p ct-testkit -- hash testimage.gif` | `99211ec806130ff0e4c8f46a3f77b0b5c60b0f158ac09510c786663f1a52edef  testimage.gif` |
| fixtures 未修改、单文件 ≤1 MiB | 通过（67 个文件，399,956 字节，最大 63,783 字节） |
| 溯源说明 README（上游路径、commit、GPL-3.0-or-later） | 存在 |
| canonical-dump.md | 存在且含排序、归一化、diff 语义 |

## 结论

T0.5 验收通过，可标记 done。无整改项。
