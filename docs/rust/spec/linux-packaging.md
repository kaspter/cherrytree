# T6.7 Linux 打包规格（M6 波次，A 阶段冻结稿 v1.0）

> 用途：冻结 v1 Linux（deb 优先）打包方案：二进制/资源/desktop/icon 布局、control 依赖与元数据、构建脚本与可复现命令、干净容器验收口径；不引入 cargo-deb 或新三方 crate、不联网。
> 阶段边界：本文件是 **A 阶段规格**；release 二进制由 T6.6/后续构建流程产出，打包脚本消费既有产物。本任务不改产品代码、不改 Cargo.lock、不做联网安装。
> 关联规格：`ui-shell.md`（ct-ui 二进制入口与环境变量）、`acceptance.md`（交付层）、D2（Linux v1 GA 平台）。

## 1. 范围与边界

### 1.1 本任务覆盖

| 交付 | 口径 |
| --- | --- |
| `.deb` 包生成 | `packaging/build-deb.sh` 用系统 `dpkg-deb`（`ar`/`tar`/`gzip`/`xz` 配套）构建；不使用 cargo-deb |
| 二进制布局 | 打包已构建的 `ct-ui` 二进制；上游可执行名对齐 `cherrytree`（`/usr/bin/cherrytree`），内部 crate 名保持 `ct-ui` |
| desktop 文件 | 对齐上游 `data/cherrytree.desktop`：Name/Comment/Exec/Icon/MimeType/Categories；放入 `/usr/share/applications/cherrytree.desktop` |
| 图标 | 应用图标（上游 `icons/48px/cherry_*.svg` 选主图标）放入 `/usr/share/icons/hicolor/48x48/`；SVG 资源随包 |
| control 元数据 | `packaging/deb/control`：Source/Package/Section/Description/Homepage/Architecture；依赖只列系统图形栈与运行时共享库（见 §3.2） |
| 交付报告 | `docs/rust/reports/delivery.md`：包清单、已完成产物、可复现命令、干净容器验收结果或阻塞原因、待 AH 验证清单 |

### 1.2 本任务不覆盖

| 能力 | 归属 | 说明 |
| --- | --- | --- |
| AppImage / linuxdeploy / snap / Flatpak | 后续决策 | v1 优先 deb；其他格式待 A0/AH 决策 |
| 上游源码级 debhelper 规则树 | — | 本包为 Rust 产物打包，不复刻 `debian/rules`/`dh_auto_test` 链 |
| 签名 / 仓库发布 / PPA | T7.1 发布审计 | v1 产物不签名、不上仓库 |
| 应用内资源全部切片 | 视 T4.1/T6.1 落地 | 主题/语言/图标资源以二进制内嵌或打包清单冻结（§3.4） |
| 离线安装系统依赖 | 沙箱限制 | 包内 `Depends` 声明，实际装机由目标系统提供 |

### 1.3 证据等级

- [S] `out/oracle-src/debian/{control,rules,postinst,changelog,compat,copyright}`；`out/oracle-src/data/cherrytree.desktop`；`out/oracle-src/.old.pygtk2/create_debian_package.sh`（`dpkg-buildpackage -b -d -tc`）；`out/oracle-src/icons/48px/`。
- [H] `REIMPLEMENTATION_PLAN.md:505`（T6.7 产出物与验收）、`:526`（交付层）；D2（Linux v1 GA）。
- [T] 本机工具核查（§2.2）；`crates/ct-ui/Cargo.toml`（crate `ct-ui`）、`crates/ct-ui/src/main.rs`（入口与环境变量）、`crates/ct-ui/assets/`（内嵌图标/主题）。

## 2. 本机环境核查（2026-12-28，只读探针）

### 2.1 打包工具现状

| 工具 | 状态 | 用途 |
| --- | --- | --- |
| `dpkg-deb` | 可用 `/usr/bin/dpkg-deb` | 解包目录 → `.deb` 归档 |
| `ar` | 可用 `/usr/bin/ar` | dpkg-deb 内部归档工具 |
| `tar` / `gzip` / `xz` | 可用 | control/data 压缩 |
| `patchelf` | 可用 `/usr/bin/patchelf` | 必要时修补 ELF interpreter/rpath（v1 优先复用已链接产物） |
| `strip` | 可用 `/usr/bin/strip` | 剥离调试符号（release 产物复用策略见 §3.3） |
| `docker` / `podman` | **缺失** | 干净容器运行时不可用 |
| `desktop-file-validate` | **缺失** | desktop 校验改人工对照上游字段；不阻塞打包 |
| `cargo-deb` | **缺失**（且禁止新增） | 脚本手工组包 |
| `fakeroot` | **缺失** | 以当前用户权限组包；属沙箱限制，记入 OBS |
| `unshare` | 可用 `/usr/bin/unshare`（`unshare -U true` exit 0） | 用户命名空间可用；挂载命名空间内干净 chroot 启动需 B 阶段实测，受限则记阻塞 |
| `Xvfb` | 可用 `/usr/bin/Xvfb` | GUI 冒烟复用既有 `ct-ui/scripts/smoke.sh` 模式 |

### 2.2 约束

- 不联网：不从 registry 拉包、不 `apt-get install`、不下载 AppImage 工具。
- 不新增 Cargo 三方 crate；打包逻辑为 shell 脚本 + 既有产物，不进 Rust 依赖图。
- 沙箱内若无法获得干净容器（无 docker/podman、unshare 受限），验收走 §5.2 阻塞口径，不得伪造干净容器通过。

## 3. 冻结方案（B 不得改布局/命名口径）

### 3.1 包内文件树

```
DESTROOT/
  usr/bin/cherrytree                     # 来自已构建 ct-ui 二进制（权限 0755）
  usr/share/applications/cherrytree.desktop
  usr/share/icons/hicolor/48x48/apps/cherrytree.svg
  usr/share/doc/cherrytree/               # README / 许可证 / changelog（随包）
  DEBIAN/control                          # 由 packaging/deb/control 生成
  DEBIAN/postinst                         # update-desktop-database（对齐上游 postinst）
```

- 包名 `cherrytree`；二进制名 `cherrytree`（与上游 desktop `Exec` 一致）；`ct-ui` 仅作为 crate 内部名，不进 `/usr/bin`。
- desktop `Exec=cherrytree %f`（对齐上游 `cherrytree --new_window %f`；`--new_window` 口径待 ct-ui CLI 对齐，缺失时以 ct-ui 既有位置参数口径回填，OBS-01）。

### 3.2 control 依赖口径

- `Package: cherrytree`、`Architecture: any`、`Section: editors`、`Priority: optional`、`Homepage` 对齐上游。
- `Depends`：只列运行所需系统共享库与工具；当前 Rust 侧实际链接集合以 `cargo metadata`/`ldd` 实测为准填入，不照抄上游 GTK3/gspell/vte 依赖清单（v1 GPUI 栈不同）。
- 上游 `Depends`（`debian/control`，仅作对照，不照搬）：`libgtkmm-3.0-1t64`、`libgtksourceview-4-0`、`libxml++2.6-2v5`、`libsqlite3-0`、`libgspell-1-3`、`libcurl4t64`、`libuchardet0`、`libfribidi0`、`libvte-2.91-0`、`libspdlog1.15`、`${misc:Depends}`、`${shlibs:Depends}`。
- 许可证随包（GPL-3.0-or-later，对齐 workspace）；copyright 文本来自上游 `debian/copyright` 口径并登记来源。

### 3.3 二进制复用与耗时

- **优先复用 release 二进制**：`cargo build --release -p ct-ui` 产物（若构建链在 M6 可用）；脚本接受 `--bin <path>` 或环境变量 `CT_BIN` 指定既有产物。
- **降级：debug 产物**：release 不可得时可打包已构建 debug 二进制，但必须在 `delivery.md` 记录：未 strip、体积与启动耗时偏差、release 复用待补。
- 打包脚本本身不重复编译；编译归 cargo 门禁，打包只做 strip（可选）、patchelf（必要时）、组目录、`dpkg-deb`。
- 调试符号不入库；`strip` 产物路径与体积记入报告。

### 3.4 资源归属

- 二进制内嵌资源（`ct-ui/assets/icons`、themes）随可执行文件；外挂资源（主题文件、语言文件、缺省图标）是否切包由 T6.1/i18n 落地后回填；v1 先保证包可启动、主图标与 desktop 就位。
- 不把 `out/`、`target/`、截图、测试 fixtures、大文件打入 `.deb`。

### 3.5 脚本与文件布局（写域）

- `packaging/build-deb.sh`：输入二进制路径、输出 `.deb` 路径；组目录 → 写 control/desktop/icon/postinst → `dpkg-deb --build`；退出码语义：组包失败非 0。
- `packaging/deb/control.tmpl`（或 `control` 模板）、`packaging/deb/postinst`、`packaging/README.md`（打包口径与复现步骤）。
- desktop 与图标来源在 README 注明上游路径与哈希口径。

## 4. 验收命令（预期 exit 0）

> 所有 cargo 前先 `source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh`；cargo 单条经 `flock /tmp/ct-cargo.lock timeout 2400s` 排队；不设私有 `CARGO_TARGET_DIR`；开发期只跑目标包测试，全量 `check.sh` 由 A0 统一。

```bash
source /home/user/Doubao/chats/38461984709403650/cherrytree/scripts/m4-env.sh

# 1. 构建产物（release 优先；不可得则记录 debug 降级）
flock /tmp/ct-cargo.lock timeout 2400s cargo build --release -p ct-ui --offline --locked

# 2. 组包（脚本接受 CT_BIN 指定既有产物）
CT_BIN=target/release/ct-ui packaging/build-deb.sh --out out/cherrytree_0.1.0_amd64.deb

# 3. 包结构核查（dpkg-deb -c / -f，字段与文件树符合 §3.1）
dpkg-deb -c out/cherrytree_0.1.0_amd64.deb
dpkg-deb -f out/cherrytree_0.1.0_amd64.deb

# 4. GUI 冒烟（既有 smoke 模式，timeout + 进程组清理；不在沙箱常驻）
CT_UI_SMOKE_SECONDS=3 bash crates/ct-ui/scripts/smoke.sh
```

- 判据：`.deb` 可由 `dpkg-deb` 解包；文件树与 §3.1 一致；control 字段齐全、依赖非空；desktop/图标就位；冒烟进程不残留、退出码 0。

## 5. 干净容器验收口径

### 5.1 理想通过（有干净容器运行时）

- 在隔离挂载/命名空间（或 docker/podman，若后续可用）解包 `.deb` 到临时根，用 Xvfb 启动 `/usr/bin/cherrytree --help`（或冒烟入口），确认可启动、无缺失共享库报错、进程可清理；结果记入 `delivery.md`。

### 5.2 阻塞口径（当前沙箱现状）

- 本机 **docker/podman 缺失**；`unshare` 用户命名空间可用，挂载命名空间内干净 chroot 启动能力待实测。若沙箱无法做干净容器启动：
  - `docs/rust/reports/delivery.md` **必须如实记录**：阻塞点（缺容器运行时/unshare 受限）、已完成产物（`.deb` 路径与清单）、本地可复现命令、已通过的核查（包结构/字段/冒烟）、待 AH 在干净环境验证清单。
  - 不得以“脚本在本地解包成功”代替干净容器启动；不伪造容器内 PASS。

## 6. 写域与禁止项

- 允许：`packaging/**`（脚本、control 模板、postinst、README）；`docs/rust/spec/linux-packaging.md`（B 可回填 OBS）；`docs/rust/plan/handoff/T6.7-A.md`、`docs/rust/reports/delivery.md`、`docs/rust/reports/T6.7.md`、`docs/rust/reports/verify-T6.7.md`。
- 禁止：改 `crates/**` 产品代码（除 T4.1 既有 CLI/入口必要对齐，在报告列明）；改 `Cargo.toml`/`Cargo.lock`；新增三方 crate；联网安装或下载工具；改 fixtures/scripts/status/known-diffs/decisions/blockers；把 `target/`/`out/`/截图/大文件入包；在打包脚本内常驻 GUI 或留后台进程。

## 7. 对齐假设与 OBS

- `[T6.1-ALIGN]`：首选项/主题资源打包范围随 T6.1 落地回填。
- `[T6.6-ALIGN]`：release 二进制可用性与耗时口径引用 perf-report 环境指纹。
- OBS-01：desktop `Exec` 的 `--new_window` 口径待 ct-ui CLI 对齐；当前先按既有位置参数。
  - **B 阶段回填（2026-12-28）**：`ct-ui` 入口（`main.rs`）无 `--new_window` 选项；打包 desktop 用 `Exec=cherrytree %f`，文件内已标注。CLI 落地后再对齐。
- OBS-02：AppImage / snap / Flatpak 格式待 A0/AH 决策。
  - **B 阶段回填**：v1 仅交付 `.deb`，未实现其他格式。
- OBS-03：fakeroot 缺失对组包属主/权限的影响，在真实 deb 环境复核。
  - **B 阶段回填**：本机无 `fakeroot`；脚本以 `dpkg-deb --root-owner-group` 归一属主，目录 0755、二进制 0755、desktop/icon/doc 0644；属主/权限仍需真实 deb 环境复核。
- OBS-04：依赖清单以 `ldd` 实测共享库为准，GTK3 上游依赖不照搬。
  - **B 阶段回填**：实测 Depends = `libbsd0, libc6, libgcc-s1, libmd0, libxau6, libxcb1, libxcb-xkb1, libxdmcp6, libxkbcommon0, libxkbcommon-x11-0`；`not found` 无；soname→包名映射在 `build-deb.sh`，真实装机环境复核。
- OBS-05：本地化（po/40 语言）是否随包，随 T6.5 i18n 落地回填。
  - **B 阶段回填**：当前包未含 po/语言资源；desktop 仅保留英文 Comment，本地化 Comment[xx] 待 T6.5。
- D-T6.7-01：沙箱干净容器启动能力（unshare 挂载命名空间）B 阶段实测；受限则按 §5.2 记阻塞。
  - **B 阶段回填（阻塞）**：`docker`/`podman` 缺失；`unshare -U true`、`unshare -U -m true` exit 0，但 `unshare -U -m chroot` 报 EPERM（unprivileged 用户不得 chroot，exit 125）。按 §5.2 记阻塞，未伪造容器内 PASS。
- D-T6.7-02：T6.1 主题/图标外挂资源范围回填到 §3.4。
  - **B 阶段回填**：当前仅主图标随包；外挂主题/缺省图标资源范围待 T6.1 落地后回填。
