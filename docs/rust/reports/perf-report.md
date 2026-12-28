# T6.6 性能基准报告（formal 运行，2026-12-28）

> 口径：`docs/rust/spec/performance-bench.md` v1.0。本报告为 dev profile 下的现场实测；
> 阈值 D2 = Rust 中位耗时 ≤ oracle 基线 × 1.20。基线不可得的场景判 `N/A`，不记 PASS、不估算。

## 1. 机器与环境指纹

| 项 | 值 |
| --- | --- |
| 采样日期 | 2026-12-28（Asia/Shanghai） |
| CPU | AMD EPYC 9Y24 96-Core Processor |
| 内核 | Linux 6.6.95.bck.4-rc6-amd64 x86_64 |
| rustc | 1.101.0 (4fe83d837 2026-12-22) |
| cargo | 1.101.0 (6b5fa4792 2026-12-16) |
| 构建 profile | `dev`（unoptimized + debuginfo，OBS-03） |
| 构建环境 | `CARGO_NET_OFFLINE=true`、`CARGO_BUILD_JOBS=1`、共享 target（`scripts/m4-env.sh`）；cargo 经 `flock /tmp/ct-cargo.lock timeout 2400s` 串行排队 |
| 采样 | 预热 1 次（不入统计）；formal N=11；smoke N=3 |

## 2. 冻结输入（OBS-04）

| 参数 | formal | smoke |
| --- | --- | --- |
| 合成树节点数 | 10 000 | 200 |
| 分支因子 | 5 | 5 |
| LCG 种子 | 20 261 228 | 20 261 228 |
| S1 打开 fixture | `test_документ.ctb`（10 节点）/ `MULTI_NODE_TEST_FIXTURE.ctd`（46 节点） | 同左 |
| S3 命中 query | `cherrytree`（默认 `SearchOptions`） | 同左 |
| S4 写出路径 | 进程临时目录 `ct-bench-<pid>/`，运行结束清理，产物不入库 | 同左 |

合成树节点名/正文由固定种子与索引确定性派生；两次生成指纹一致（harness 自测覆盖）。
S2 构建成本计入 S2a，不计入 S2b 遍历计时；S3/S4 的文档重建同样在计时体外。

## 3. Oracle 基线核查（D-T6.6-01，现场取证）

| 核查项 | 结果 |
| --- | --- |
| 上游二进制 | `out/oracle-src/build/cherrytree`，10 416 000 B，2026-12-26 构建（主仓库检出；本 worktree 未拷贝 `out/`） |
| 运行尝试 | `timeout 10 ./cherrytree` → `error while loading shared libraries: libgtkmm-3.0.so.1: cannot open shared object file: No such file or directory`，退出码 127 |
| `ldd` 缺失库 | `libatkmm-1.6.so.1`、`libcairomm-1.0.so.1`、`libfmt.so.8`、`libgdkmm-3.0.so.1`、`libgiomm-2.4.so.1`、`libglibmm-2.4.so.1`、`libgspell-1.so.2`、`libgtkmm-3.0.so.1`、`libgtksourceview-4.so.0`、`libpangomm-1.4.so.1`、`libsigc-2.0.so.0`、`libuchardet.so.0`、`libxml++-2.6.so.2` |
| 可 headless 路径 | 上游 `src/ct/ct_main.cc:167-181` 仅解析 `-S` / `--secondary_session`；随后 `r_app->run(argc, argv)` 进入 GTK Application 主循环；无 headless 打开/保存/搜索子命令 |

结论：本机不具备运行原版二进制的图形栈共享库，且原版本身无 headless 离线路径；
四场景 oracle 基线均**不可得**，全部判 `N/A`。未用估算、其他场景数据或 GUI 截图替代。
待具备 GTK3/gtkmm 运行栈（或干净容器挂载）后，按本报告 §2 同一输入现场补测基线与比率。

## 4. Formal 结果（N=11，10 000 节点；dev profile）

| id | 场景 | 输入 | Rust 中位 (ms) | 最小 (ms) | 最大 (ms) | RSS 峰值 (KiB) | 基线中位 (ms) | 比率 | 判定 | 备注 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| S1a | 打开 `.ctb` | `test_документ.ctb`，10 节点 | 1.13 | 1.11 | 1.30 | 3 968 | N/A | N/A | N/A | 基线不可得（§3） |
| S1b | 打开 `.ctd` | `MULTI_NODE_TEST_FIXTURE.ctd`，46 节点 | 2.64 | 2.57 | 2.79 | 4 796 | N/A | N/A | N/A | 基线不可得（§3） |
| S2a | 合成树构建 | 10 000 节点，分支 5 | 1 974.41 | 1 956.85 | 1 987.14 | 10 428 | N/A | N/A | N/A | dev profile 未优化；基线不可得 |
| S2b | 合成树遍历 | 10 000 节点，前序 + 节点 + 子表遍历，482 903 字符 | 16.28 | 16.09 | 16.48 | 17 468 | N/A | N/A | N/A | 构建在计时体外；基线不可得 |
| S3 | 内容搜索 | query `cherrytree`，10 000 节点，1 428 命中 | 54.73 | 54.17 | 57.38 | 17 516 | N/A | N/A | N/A | 基线不可得 |
| S4a | 保存 `.ctb` | 10 000 节点 → 临时目录 | 74.97 | 74.74 | 75.85 | 17 516 | N/A | N/A | N/A | 基线不可得 |
| S4b | 保存 `.ctd` | 10 000 节点 → 临时目录 | 59.63 | 59.00 | 61.90 | 20 844 | N/A | N/A | N/A | 基线不可得 |

- 比率 = Rust 中位 / 基线中位；基线为 N/A 时比率不计算（spec §5）。
- RSS 峰值取自 `/proc/self/status` 的 `VmHWM`（KiB），进程级高水位，仅作趋势对照，不做跨版本绝对值判决（spec §4.3）。
- S2a 构建耗时含 dev profile 解释器/调试符号开销；release profile 口径见 OBS-03，T6.7 打包复用 release 二进制后回填。

## 5. 不可测 / 不可比项

| 项 | 说明 |
| --- | --- |
| 多文件 / 加密容器保存 | `multifile` 后端落地进度未覆盖本批；按 D-T6.6-02 标 N/A，未在 S4 度量 |
| GUI 打开/渲染/滚动帧率 | 归后续视图波次（OBS-02），v1 harness 只测离线可复现的纯逻辑/存储路径 |
| 长跑内存增长 | 归稳定冒烟（acceptance.md 稳定层）；本批只采样单次 RSS 峰值 |
| criterion 在线基准 | 离线不可得（OBS-01）；v1 为零三方依赖 harness，中位/RSS 口径与报告字段不变 |

## 6. 复现命令

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh
flock /tmp/ct-cargo.lock timeout 2400s cargo test -p ct-bench --offline --locked
flock /tmp/ct-cargo.lock timeout 2400s cargo fmt --check -p ct-bench
flock /tmp/ct-cargo.lock timeout 2400s cargo clippy -p ct-bench --all-targets --offline --locked -- -D warnings
flock /tmp/ct-cargo.lock timeout 2400s cargo run -p ct-bench -- --smoke   # 门禁，exit 0
flock /tmp/ct-cargo.lock timeout 2400s cargo run -p ct-bench -- --all    # formal 采样
```

## 7. OBS 回填状态

| 编号 | 事项 | 本批状态 |
| --- | --- | --- |
| OBS-01 | criterion 升级（联网后 A0 批准）、绘图与回归告警 | 未落地；v1 零依赖 harness |
| OBS-02 | GUI 打开/渲染/滚动帧率基准 | 待视图波次 |
| OBS-03 | release profile 耗时/RSS 口径 | 当前 dev profile；T6.7 打包 release 后回填 |
| OBS-04 | 合成树规模/分支/种子冻结 | 见 §2 |
| D-T6.6-01 | oracle headless 可行性实测 | 已实测不可得（§3），基线 N/A |
| D-T6.6-02 | 多文件/加密容器保存 | 视后端落地进度标 N/A |
