# T6.7 Delivery — Linux `.deb` packaging (B 实现)

- Date: 2026-12-28
- Branch: `agent/T6.7-impl`（基线 `reimpl`，含 A0 共享接线与 M6 A 规格）
- Worktree: `/tmp/ct-T511-impl`
- Spec: `docs/rust/spec/linux-packaging.md` v1.0
- Handoff: `docs/rust/plan/handoff/T6.7.md`（B 阶段）
- Packaging product: `out/cherrytree_0.1.0_amd64.deb`（**不入库**，`out/` 已在 `.gitignore`）

## 1. Package summary

| Field | Value |
| --- | --- |
| Package | `cherrytree` |
| Version | `0.1.0`（workspace `version = "0.1.0"`） |
| Architecture | `any`（本机实测 x86_64；包内二进制为 x86_64） |
| Section | `editors` |
| Priority | `optional` |
| Homepage | https://www.giuspen.net/cherrytree/ |
| License | GPL-3.0-or-later（`DEBIAN/copyright` 随包） |
| Installed binary | `/usr/bin/cherrytree`（内部 crate 名 `ct-ui` 不进 `/usr/bin`） |

## 2. Package file tree（`dpkg-deb -c` 实测）

```
./DEBIAN/control
./DEBIAN/postinst                                  0755
./usr/bin/cherrytree                               0755  785,143,768 B
./usr/share/applications/cherrytree.desktop        0644
./usr/share/doc/cherrytree/README.md              0644
./usr/share/doc/cherrytree/copyright              0644
./usr/share/icons/hicolor/48x48/apps/cherrytree.svg  0644
```

目录权限 0755；`postinst` 0755；二进制 0755；desktop/icon/doc 0644。与 spec §3.1 逐项一致。

## 3. Runtime dependencies（`ldd` 实测，OBS-04）

### 3.1 ELF NEEDED（`readelf -d`）

`libxcb.so.1`、`libxkbcommon.so.0`、`libxkbcommon-x11.so.0`、`libgcc_s.so.1`、`libm.so.6`、`libc.so.6`、`ld-linux-x86-64.so.2`（动态链接器不列入 Depends）。

### 3.2 `ldd` 解析出的传递依赖

`libXau.so.6`、`libXdmcp.so.6`、`libxcb-xkb.so.1`、`libbsd.so.0`、`libmd.so.0`；`not found` 条目：**无**。

### 3.3 control `Depends`（脚本 soname → Debian 包名映射，去重排序）

```
libbsd0, libc6, libgcc-s1, libmd0, libxau6, libxcb1, libxcb-xkb1, libxdmcp6, libxkbcommon0, libxkbcommon-x11-0
```

未照搬上游 GTK3/gspell/vte/gtksourceview/sqlite 清单（spec §3.2）。未知名 soname 会原样保留；本二进制无未映射 soname。包名映射需在真实 deb 装机环境复核（OBS-03/OBS-04）。

## 4. Delivered artifacts（入库）

```
packaging/build-deb.sh              手工组包脚本（dpkg-deb，无 cargo-deb/无新 crate/不联网）
packaging/deb/control.tmpl           control 元数据模板（@VERSION@/@DEPENDS@）
packaging/deb/postinst               update-desktop-database（对齐上游 postinst）
packaging/deb/copyright              GPL-3.0-or-later 版权与来源登记
packaging/desktop/cherrytree.desktop desktop 条目
packaging/icons/cherrytree.svg       48×48 应用图标
packaging/README.md                  打包口径、上游路径/哈希、复现步骤、降级策略
docs/rust/reports/delivery.md        本报告
docs/rust/reports/T6.7.md            任务报告
docs/rust/reports/verify-T6.7.md     验证记录
docs/rust/plan/handoff/T6.7.md       B 阶段 handoff
docs/rust/spec/linux-packaging.md    §7 OBS 实测回填
```

## 5. Build product（不入库）

| Item | Value |
| --- | --- |
| `.deb` 路径 | `/tmp/ct-T511-impl/out/cherrytree_0.1.0_amd64.deb` |
| `.deb` 大小 | 113,535,426 B（108.28 MiB） |
| `.deb` SHA-256 | `4d4d75410ee9046d7120161abd98260b0ae532be9fe62dcd8adf95ba68957c73` |
| 打包二进制 | 共享 target debug `ct-ui`（785,143,768 B / 748.77 MiB） |
| 二进制 SHA-256 | `7bcd50758aadde58bf6671e4c19802950b89dd9e8ceff3bcd6df74bec41faed0` |
| 包内二进制哈希 | 与上表一致（`dpkg-deb -x` 解包后复核相同） |
| 图标 SHA-256 | `fd1a09fb54575178314c416332d3fef7aa34bc65eef365a7451cf1833bf85eb9`（= `crates/ct-ui/assets/icons/cherrytree.svg`，= 上游 48px SVG） |

## 6. Reproducible commands

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh

# 1. 产品二进制（release 优先；本沙箱 release 不可得，详见 §7）
flock /tmp/ct-cargo.lock timeout 2400s cargo build --release -p ct-ui --offline --locked

# 2. 组包（脚本只消费既有二进制，不编译、不联网、不引打包 crate）
CT_BIN="$CARGO_TARGET_DIR/debug/ct-ui" \
    packaging/build-deb.sh --out out/cherrytree_0.1.0_amd64.deb

# 3. 结构与字段核查
dpkg-deb -c out/cherrytree_0.1.0_amd64.deb
dpkg-deb -f out/cherrytree_0.1.0_amd64.deb

# 4. Xvfb 冒烟（既有 smoke 模式；timeout + 进程组清理，无残留）
CT_UI_SMOKE_SECONDS=3 bash crates/ct-ui/scripts/smoke.sh
```

脚本可调参数：`CT_BIN`/`--bin`（二进制路径）、`--out`（deb 路径）、`CT_VERSION`（默认 `0.1.0`）、`CT_STRIP=1`（按需 strip；debug 默认不 strip）。

## 7. Binary profile: debug downgrade（spec §3.3，如实记录）

- **release 产物不可得**：`target/release/` 为空；本任务在共享 target 上发起过一次
  `cargo build --release -p ct-ui --offline --locked`（经 `flock /tmp/ct-cargo.lock` 排队），
  但共享 target 被其他并行任务的 debug 测试编译占用锁，release 全量依赖图未能在本任务
  边界内编译完成，已终止该排队进程，**未伪装 release 产物**。
- **本包使用既有 debug 二进制**：未 strip、含调试符号；体积 748.77 MiB（包内压缩后
  deb 108.28 MiB）；启动耗时与运行性能不代表 release 形态，**release 复用待补**。
- 打包脚本本身不重复编译；strip 为可选（`CT_STRIP=1`），未对 debug 二进制做 strip。

## 8. Clean-container acceptance: BLOCKED（spec §5.2，不伪造容器内 PASS）

| 探针 | 结果 |
| --- | --- |
| `docker` | 缺失（`which docker` 无命中） |
| `podman` | 缺失（`which podman` 无命中） |
| `unshare -U true` | exit 0（用户命名空间可用） |
| `unshare -U -m true` | exit 0（挂载命名空间可建） |
| `unshare -U -m chroot /tmp/<probe> true` | **EPERM**（unprivileged 用户不得 `chroot`，exit 125） |

**结论**：本机无 docker/podman；unprivileged 用户命名空间内无法做干净 chroot 启动。
按 spec §5.2 记为阻塞：本报告不以“本地解包成功”代替干净容器启动，未伪造容器内 PASS。
已完成的本地核查：包结构/字段/权限/依赖实测/包内二进制哈希复核/Xvfb 冒烟（§9）。

## 9. Xvfb smoke（本机，非干净容器）

- 方式：复用既有 smoke 模式（独立进程组、`timeout --kill-after=3s`、EXIT/INT/TERM trap
  清理 `kill -TERM/-KILL` 进程组）；专用显示 `:98`，避免与既有 `:99` 冲突。
- 结果：exit 0；进程存活 3 秒未早退；应用日志无 stderr 崩溃；Xvfb 日志仅
  `_XSERVTransmkdir` 良性提示。
- 残留核查：冒烟结束后 `pgrep -x ct-ui` / `pgrep -x Xvfb` 均无命中，无残留进程。

## 10. 待 AH / 干净环境验证清单

1. 在真实 Debian/Ubuntu 环境 `dpkg -i` 安装本包，核对 `Depends` 包名解析正确、无缺失共享库。
2. 干净容器（docker/podman 或特权 chroot）内解包 `.deb`，Xvfb 启动 `/usr/bin/cherrytree`，
   确认无缺失库、窗口可起、进程可清理（spec §5.1）。
3. release 二进制可用后重新组包，记录 strip 后体积/启动耗时，替换 debug 降级产物。
4. 复核 fakeroot 缺失对包属主/权限的影响（OBS-03）；本机以 `--root-owner-group` 归一属主，
   目录 0755、文件 0755/0644。
5. desktop 字段在装机环境由 `desktop-file-validate` 复核（本机该工具缺失）。
6. T6.5 i18n 落地后回填 po/40 语言资源与 desktop 本地化 Comment（OBS-05）。

## 11. Residual OBS / KD candidates

| ID | 现状 | 归属 |
| --- | --- | --- |
| OBS-01 | desktop `Exec=cherrytree %f`；上游 `--new_window` 待 ct-ui CLI 对齐 | T4.1/CLI 后续 |
| OBS-02 | AppImage / snap / Flatpak 未实现 | A0/AH 决策 |
| OBS-03 | fakeroot 缺失；属主/权限待真实 deb 环境复核 | 装机环境验证 |
| OBS-04 | Depends 由 ldd 实测映射；包名映射待真实环境复核 | 装机环境验证 |
| OBS-05 | po/40 语言、desktop 本地化 Comment 未随包 | T6.5 i18n |
| D-T6.7-01 | 干净容器启动阻塞（docker/podman 缺失 + chroot EPERM） | AH 干净环境 |
| D-T6.7-02 | 外挂主题/缺省图标资源打包范围随 T6.1 回填 | T6.1 后续 |

无新增 known-diffs 条目建议：本批为打包脚本与交付文档，未改产品行为；上述 OBS 已在 spec §7 登记。
