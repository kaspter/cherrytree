# AV 复核 T0.4

- 审查对象：`agent/T0.4` @ `f84a4591`
- 方式：干净 worktree `/tmp/ct-av-t04` + 已构建 oracle 二进制（`CT_ORACLE_BIN` 指向主工作区 `out/oracle-src/build/cherrytree`），独立重跑 wrapper 导出
- 结果：PASS

| 检查 | 结果 |
| --- | --- |
| `scripts/oracle/build.sh` 存在且可执行、可重复（主工作区复跑 6.6s exit 0） | 通过 |
| `scripts/oracle/cherrytree.sh` 存在且可执行，无 DISPLAY 自动 xvfb-run | 通过 |
| `--export_to_html_dir /tmp/ct_av_out crates/ct-testkit/fixtures/test_документ.ctb` | exit 0，生成 17 个文件，与 T0.4 报告一致 |
| `docs/rust/oracle.md` | 存在，含固定 commit、apt 依赖、构建命令、版本日志与导出基线 |
| 仓库无 out/ 跟踪 | 通过 |

## 结论

T0.4 验收通过，可标记 done。无整改项。
