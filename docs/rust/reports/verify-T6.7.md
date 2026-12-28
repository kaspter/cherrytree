# T6.7 验证记录 — Linux `.deb` 打包（B 实现）

- 结论：**B 实现完成**；本机组包/结构/字段/哈希复核/Xvfb 冒烟通过；干净容器启动阻塞按 §5.2
  如实记录，未伪造容器内 PASS。C 独立审查与 A0 合并由后续流程安排。
- 被验分支：`agent/T6.7-impl`；B 实现 commit hash 见 `git log`。
- 复核方式：当前工作树 `/tmp/ct-T511-impl`；共享 target `spikes/gpui_linux/target`；
  `CARGO_NET_OFFLINE=true`、`CARGO_BUILD_JOBS=1`、`RUSTFLAGS=-L /tmp/ct-ui-lib`；
  复核日期 2026-12-28。
- 复核范围：`packaging/**`、`docs/rust/reports/delivery.md`、`docs/rust/reports/T6.7.md`、
  本文件、`docs/rust/plan/handoff/T6.7.md`、`docs/rust/spec/linux-packaging.md` §7 回填；
  未改 `crates/**`、`Cargo.toml`/`Cargo.lock`、scripts、status、known-diffs、decisions、
  blockers、fixtures、其他 docs。

## 1. 写域与合规

- `git status --porcelain`：仅 `packaging/` 与本批 docs 新增；无 `crates/**`、`Cargo.toml`、
  `Cargo.lock`、`scripts/`、`status.json`、`known-diffs.md`、`decisions.md`、`blockers.md`、
  fixtures 改动。
- 未新增三方 crate；打包逻辑为 shell 脚本 + 既有产物，不进 Rust 依赖图。
- 打包脚本内无 `cargo` 编译步骤、无 `apt`/下载、无联网；`README.md` 中的 `cargo build` 仅为
  复现文档步骤，不在脚本执行路径。
- 脚本无 Rust `unsafe`/`panic`/`unwrap`（shell 交付，无生产 Rust 代码）。
- `.deb` 产物落在 `out/`（`.gitignore` 已覆盖），未入库；`target/`/fixtures/截图未入包。
- 脚本 `bash -n` 语法检查通过；postinst 为 POSIX `sh`，语法通过。

## 2. 必跑验收（本机）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `CT_BIN=.../debug/ct-ui packaging/build-deb.sh --out out/cherrytree_0.1.0_amd64.deb` | 0 | deb 生成；113,535,426 B（108.28 MiB）；sha256 `4d4d75410ee9046d7120161abd98260b0ae532be9fe62dcd8adf95ba68957c73` |
| 2 | `dpkg-deb -f out/cherrytree_0.1.0_amd64.deb` | 0 | Package/Version/Section/Priority/Architecture/Maintainer/Homepage/Depends/Description 齐全 |
| 3 | `dpkg-deb -c out/cherrytree_0.1.0_amd64.deb` | 0 | 文件树与 §3.1 一致；二进制 0755、desktop/icon/doc 0644、目录 0755、postinst 0755 |
| 4 | `dpkg-deb -x` 解包后二进制 sha256 | 0 | 包内二进制 `7bcd50758aadde58bf6671e4c19802950b89dd9e8ceff3bcd6df74bec41faed0` 与源 debug 二进制一致 |
| 5 | Xvfb 冒烟（`:98`，`timeout --kill-after=3s` + 进程组清理） | 0 | 存活 3s 未早退；app 日志无 stderr 崩溃；结束后 `pgrep -x ct-ui`/`pgrep -x Xvfb` 无命中 |
| 6 | 干净容器探针 | 阻塞 | `docker`/`podman` 缺失；`unshare -U -m chroot` EPERM（exit 125），按 §5.2 记阻塞 |

### control 字段实测

```
Package: cherrytree
Version: 0.1.0
Section: editors
Priority: optional
Architecture: any
Maintainer: kaspter <488555+kaspter@users.noreply.github.com>
Homepage: https://www.giuspen.net/cherrytree/
Depends: libbsd0, libc6, libgcc-s1, libmd0, libxau6, libxcb1, libxcb-xkb1, libxdmcp6, libxkbcommon0, libxkbcommon-x11-0
```

### 包内文件树（`dpkg-deb -c`）

| 路径 | 权限 | 大小 |
| --- | --- | --- |
| `./DEBIAN/control` | — | 550 B |
| `./DEBIAN/postinst` | 0755 | 281 B |
| `./usr/bin/cherrytree` | 0755 | 785,143,768 B |
| `./usr/share/applications/cherrytree.desktop` | 0644 | 572 B |
| `./usr/share/doc/cherrytree/README.md` | 0644 | 3,040 B |
| `./usr/share/doc/cherrytree/copyright` | 0644 | 655 B |
| `./usr/share/icons/hicolor/48x48/apps/cherrytree.svg` | 0644 | 9,445 B |

## 3. 规格矩阵核对（spec §3 / §4）

| # | 规格条款 | 落地 | 结果 |
| --- | --- | --- | --- |
| 1 | §3.1 `/usr/bin/cherrytree` 0755 | 包内二进制来自 ct-ui，更名 `cherrytree` | ok |
| 2 | §3.1 desktop 就位 | `/usr/share/applications/cherrytree.desktop`，字段对齐上游 | ok |
| 3 | §3.1 hicolor 图标就位 | `/usr/share/icons/hicolor/48x48/apps/cherrytree.svg` | ok |
| 4 | §3.1 doc 目录 | README + copyright 随包 | ok |
| 5 | §3.1 `DEBIAN/control` | 模板渲染，字段齐全 | ok |
| 6 | §3.1 `DEBIAN/postinst` | `update-desktop-database`，命令存在才调用 | ok |
| 7 | §3.1 包名/二进制名 `cherrytree` | `ct-ui` 不进 `/usr/bin` | ok |
| 8 | §3.2 Depends 实测 | NEEDED + ldd 映射；未照搬上游 GTK3 清单 | ok |
| 9 | §3.2 GPL-3.0-or-later 随包 | copyright 登记来源 | ok |
| 10 | §3.3 脚本不编译 | 无 cargo 步骤；只消费既有二进制 | ok |
| 11 | §3.3 debug 降级记录 | delivery §7 标注未 strip、体积/耗时偏差、release 待补 | ok |
| 12 | §3.4 不入 target/out/fixtures/大文件 | 包内仅二进制 + desktop/icon/doc/control | ok |
| 13 | §4 `dpkg-deb -c/-f` 核查 | exit 0 | ok |
| 14 | §4 冒烟 timeout + 进程组清理 | 专用 `:98`，trap 清理，无残留 | ok |
| 15 | §5.2 容器不可得如实记阻塞 | delivery §8 记录探针结果，未伪造 PASS | ok |

## 4. 依赖实测核对（OBS-04）

- NEEDED（readelf）：`libxcb.so.1`、`libxkbcommon.so.0`、`libxkbcommon-x11.so.0`、
  `libgcc_s.so.1`、`libm.so.6`、`libc.so.6`、`ld-linux-x86-64.so.2`。
- ldd 传递：`libXau.so.6`、`libXdmcp.so.6`、`libxcb-xkb.so.1`、`libbsd.so.0`、`libmd.so.0`；
  `not found`：无。
- soname→包名映射在 `build-deb.sh` `dep_for_soname()`；`ld-linux` 不入 Depends；未知名原样保留。
- 包名映射需在真实 deb 环境复核（OBS-03/OBS-04）。

## 5. 边界核对

- 未改产品代码；未改 Cargo 清单；未引打包工具 crate。
- desktop `Exec=cherrytree %f`：上游 `--new_window` 待 ct-ui CLI（OBS-01）；文件内已标注。
- 未实现 AppImage/snap/Flatpak（OBS-02）；未签名、未上仓库（T7.1）。
- 未夹带 T6.5 i18n 资源决策；本地化 Comment[xx] 未入 desktop（OBS-05）。
- 打包脚本无常驻 GUI、无后台进程遗留；暂存目录由 `trap cleanup EXIT` 清理。

## 6. 未决 / 待 A0 或干净环境补跑

- [ ] 真实 Debian/Ubuntu 环境 `dpkg -i` 安装，核对 Depends 包名解析与缺失库。
- [ ] 干净容器内解包启动 `/usr/bin/cherrytree`（spec §5.1）。
- [ ] release 二进制可用后重新组包，记录 strip 后体积/启动耗时。
- [ ] fakeroot 缺失对属主/权限的影响在真实环境复核（OBS-03）。
- [ ] `desktop-file-validate` 复核（本机工具缺失）。
- [ ] T6.5 i18n 后回填 po/语言资源与 desktop 本地化（OBS-05）；T6.1 回填外挂资源范围（D-T6.7-02）。
