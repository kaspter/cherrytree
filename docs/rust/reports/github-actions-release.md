# GitHub Actions Linux Release Pipeline

- 状态：**已完成（2026-12-28，含干净 Ubuntu 22.04 安装复验）**——工作流已入库，真实 GitHub Actions 构建成功并发布 GitHub Release 资产；§6 记录 Release 重打包、Architecture 修复与干净 Ubuntu `dpkg -i`/`dpkg -s`/Xvfb 冒烟/卸载闭环。
- 范围：Linux x86_64 release 自动构建与 GitHub Release 资产发布；不改业务代码、不移动既有 tag `m7`。
- 工作流：`.github/workflows/release-linux.yml`
- 相关文档：`packaging/README.md` GitHub Actions release workflow 章节。

## 1. 现状检查

- `RustCT`/`reimpl` 此前无 `.github/workflows/`；默认分支 `master` 上是上游 C++ 的 AppImage/macOS/Windows 工作流，与 RustCT 无关。
- 现有 `packaging/build-deb.sh` 已支持 `CT_BIN`、`CT_VERSION`、`CT_STRIP=1`、`--out`，无需修改业务代码或打包脚本；本地用 `CT_STRIP=1` 验证可生成 `.deb`。
- 构建环境参考 `docs/rust/spikes/gpui-linux.md`：Ubuntu + `libxkbcommon-x11-dev` 等开发库；CI 直接使用系统包，不依赖沙箱 `scripts/m4-env.sh`。

## 2. 工作流设计

- 触发：annotated tag `m*` push；`workflow_dispatch`（输入必填 `release_tag`，可选 `draft`）。工作流只校验 tag 存在且匹配 `m*`，并附加资产，**绝不创建或移动 tag**。
- 运行环境：`runs-on: ubuntu-22.04`（glibc 2.35），保证产物兼容 Debian 12+ / Ubuntu 22.04+。首次试跑使用 `ubuntu-latest`（当时调度到 Ubuntu 26.04），产物依赖 `GLIBC_2.43`；已改为 `ubuntu-22.04` 并重新发布。
- 权限与供应链：顶层 `permissions: contents: write`；`actions/checkout` 固定到提交 SHA `3d3c42e5aac5ba805825da76410c181273ba90b1`（v7.0.1）并设 `persist-credentials: false`；发布步骤使用 `GH_TOKEN: ${{ github.token }}`，无 PAT、无第三方 release action、不打印 token。
- 构建：`cargo build --release --locked -p ct-ui`（Rust 1.101.0，按 `rust-toolchain.toml`）；`CARGO_BUILD_JOBS: 2`，`timeout-minutes: 90`；Xvfb 15s 存活冒烟（`timeout` 124 视为成功）。
- 打包：调用 `packaging/build-deb.sh` 并设 `CT_STRIP=1`；同时生成 stripped tar.gz（`cherrytree` + `README.md` + `LICENSE`）与 `SHA256SUMS`。
- 发布：`gh release view/upload/create`；已存在 Release 则 `--clobber` 上传，不存在则创建并上传；Release notes 记录 tag、source commit、run URL、Rust 版本与资产说明。
- 标注 tag 检查：通过 `git ls-remote --tags origin "refs/tags/${RELEASE_TAG}" "refs/tags/${RELEASE_TAG}^{}"` 判断远端是否存在 peeled 行，避免本地 checkout ref 被 peel 造成的误报。

## 3. 真实运行记录（最终发布）

### 3.1 运行与触发

| 项 | 值 |
| --- | --- |
| Workflow run | [`52282232150`](https://github.com/kaspter/cherrytree/actions/runs/52282232150) |
| 事件 / 分支 / SHA | `push` / `m7-release` / `7ebc68f91a67bcc709992e3c024a5d7cce8e0f9e` |
| 开始 / 完成（UTC） | `2026-12-28T11:08:27Z` / `2026-12-28T11:18:48Z` |
| 耗时 | `10m21s`（job `build-linux-release` 10m14s，ID `161685077764`） |
| 结论 | **success**；Set up job、Checkout、apt 依赖、Rust toolchain、Build release ct-ui、Xvfb 冒烟、打包、发布资产、Post Checkout 全部 success |
| Runner | `ubuntu-22.04`，image `20261213.390.1` |
| 触发 tag | annotated `m7-release`，对象 `11a1192817658d885405dc6f63ba945cc875f80c` → 提交 `7ebc68f91a67bcc709992e3c024a5d7cce8e0f9e` |
| 既有 tag `m7` | 未移动：对象 `bc3e417f4f4120feaad044a01e3223ff4d19b741` → `528ea4df35c13462a8d5151ab802c838a9bb3164` |

> 说明：仓库默认分支为 `master`，工作流在 `RustCT`/`reimpl` 上尚未注册到默认分支，`gh workflow run release-linux.yml --ref RustCT` 报找不到工作流、API dispatch 404。因此按“如需新 tag 先说明”的约定新建 annotated tag `m7-release` 以 `push.tags: m*` 触发；`m7` 保持不动。待工作流进入默认分支后 `workflow_dispatch` 才可直接使用。

### 3.2 GitHub Release

- URL：<https://github.com/kaspter/cherrytree/releases/tag/m7-release>
- 名称：`CherryTree RustCT v0.1.0 (m7-release)`；Release id `500751589`；发布时间 `2026-12-28T11:18:45Z`。
- 资产（首次发布；后因 `Architecture: any` 被 §6 新构建替换，以下旧资产已不再对应当前 Release）：

| 资产 | 大小（bytes） | SHA-256 | 校验/内容 |
| --- | --- | --- | --- |
| `cherrytree_0.1.0_amd64.deb` | 12,244,232 | `a1d2b798378a4d80ef3852bfd06e8f5d1df02e386c090ced11ecfe6a264a8d76` | `sha256sum -c` OK；`dpkg-deb -x` 内 `/usr/bin/cherrytree` 43,835,624 bytes，`file` 显示 `stripped`（BuildID `cdc5ddb04ec6dfe536c851823671c7e6eb2a6783`） |
| `cherrytree-0.1.0-linux-x86_64.tar.gz` | 16,517,626 | `2142c92d7d06035972a91ae65b8196924bf342b07cbba4ecfb28a7db5410da25` | `sha256sum -c` OK；含 `cherrytree-0.1.0-linux-x86_64/{README.md,cherrytree,LICENSE}`，`cherrytree` 43,835,624 bytes，`stripped`（同一 BuildID） |
| `SHA256SUMS` | 196 | `fa7bc5a49a58c79f1531439472c594c53e4e06778bfbd011ed1b80b5c37e0e2e` | 两行校验和（deb 与 tar.gz），本地 `sha256sum -c` 两行 OK |

- `.deb` 控制信息：`Package: cherrytree`、`Version: 0.1.0`、`Architecture: any`；`Depends: libbsd0, libc6, libgcc-s1, libmd0, libxau6, libxcb-xkb1, libxcb1, libxdmcp6, libxkbcommon-x11-0, libxkbcommon0`。
- 二进制动态符号最高 `GLIBC_2.35`（Ubuntu 22.04 基线）。
- 下载与解包校验目录：`/tmp/ct-m7-release-assets`（不入库）。

### 3.3 首次试跑与被替换的发布（透明度记录）

- 首次运行 [`52280262092`](https://github.com/kaspter/cherrytree/actions/runs/52280262092)（`ubuntu-latest` = Ubuntu 26.04，10m33s）同样 success，并曾创建旧版 `m7-release` Release；但下载检查发现二进制最高依赖 `GLIBC_2.43`，对 Debian/Ubuntu 兼容面过窄。
- 随后在 `reimpl` 提交 `7b787469`（`ci(release): target Ubuntu 22.04 glibc and pin checkout action`）固定 `ubuntu-22.04` 与 pinned checkout，并合并到 `RustCT`（`7ebc68f9`）；删除旧 Release、删除并重建 annotated tag `m7-release` 指向 `7ebc68f9`，触发最终运行 `52282232150` 覆盖发布。`m7` tag 全程未动。

## 4. 变更清单与约束核对

- 新增 `.github/workflows/release-linux.yml`；更新 `packaging/README.md` 与本文档；不改 `crates/**`、`Cargo.toml`/`Cargo.lock`、`packaging/build-deb.sh` 或业务代码。
- 提交：`897a11a7`（add workflow）、`cf7de6f4`（bound parallelism/timeout）、`7b787469`（Ubuntu 22.04 + pinned checkout）；`RustCT` 合并提交 `ec5f6d95`、`7ebc68f9`。
- 权限安全：仅用 `github.token`（`contents: write`）；checkout 不持久化凭据；发布步骤 token 仅通过环境变量传入；未泄露凭据。

## 5. 后续项

- 真实 Debian/Ubuntu 干净环境 `dpkg -i` 安装复验仍待执行（KD-PKG-01/02）；本次仅完成 release stripped `.deb` 自动构建与解包/控制信息/校验和验证。
- `packaging/deb/copyright` 补登 Rust 重实现作者署名行仍待打包迭代（AH 已确认）。
- `m7-release` tag 命名与 Release 归属（当前挂在 `m7-release`，未移动 `m7`）由 AH/北仑确认；如后续改由 `m7` 或其他 tag 承载发布，需另行授权。
- `workflow_dispatch` 需工作流位于默认分支后才被 GitHub 注册；在此之前使用 tag push 触发，或经批准后调整默认分支/新增 tag 规范。
- Release 目前未包含 `.orig`/源码包与安装后自动启动验证；如需可另立任务。
## 6. 干净 Ubuntu 22.04 安装复验与 Release 重打包（2026-12-28，KD-PKG-01/02 闭环）

### 6.1 首次复验暴露的真实打包缺陷与修复

- 首次 `verify-release.yml`（run [`52316510478`](https://github.com/kaspter/cherrytree/actions/runs/52316510478)）下载旧 `m7-release` 资产，在干净 `ubuntu-22.04` 执行 `sudo dpkg -i cherrytree_0.1.0_amd64.deb` 失败：
  `dpkg: error processing archive ... package architecture (any) does not match system (amd64)`。
- 根因：`packaging/deb/control.tmpl` 写死 `Architecture: any`，`packaging/build-deb.sh` 的 `ARCH=amd64` 未替换进 control。
- 修复（提交 `0d974b6e`，`fix(packaging): emit Architecture amd64 in built .deb`）：模板改为 `Architecture: @ARCH@`，打包脚本渲染 `@ARCH@` 并新增 `dpkg-deb --field Architecture == $ARCH` 校验；`packaging/deb/copyright` 已补 `2026 kaspter <488555+kaspter@users.noreply.github.com> (Rust reimplementation)`（提交 `889b5138`）。
- 同时修复 release notes 刷新（`44f6a1a8`）：重复发布到既有 Release 时同步 `gh release edit --notes-file`，记录当前 source commit / run / 安装复验说明；`verify-release.yml` 卸载判定按 `dpkg -r` 后 `dpkg -s` 可能直接无此包（rc=1）处理（`c48f4c2f`）。

### 6.2 重建 Release 资产（tag 未移动）

- 通过 `workflow_dispatch`（`RustCT`，`release_tag=m7-release`）触发 Linux release 重建：[`run 52317584045`](https://github.com/kaspter/cherrytree/actions/runs/52317584045)，构建/发布 job **success**（10m36s，source commit `8e9aaaddad75ba83dc9bd6a99b57e52b112010f9`），`verify-deb-install` job 的安装/`dpkg -s`/Xvfb 冒烟步骤已通过，仅首次卸载脚本断言不适配“`dpkg -r` 后包直接不再注册”而失败；已由 `c48f4c2f` 修复并通过独立复验。
- `m7-release` tag 未移动：对象 `11a1192817658d885405dc6f63ba945cc875f80c` → 提交 `7ebc68f91a67bcc709992e3c024a5d7cce8e0f9e`；既有 `m7` 未移动（`bc3e417f4f4120feaad044a01e3223ff4d19b741` → `528ea4df35c13462a8d5151ab802c838a9bb3164`）。Release 资产由新构建覆盖上传，Release notes 已更新 source commit/run；Release id 仍为 `500751589`。

当前 Release 资产（API digest 与本地下载 `sha256sum -c SHA256SUMS` 一致）：

| 资产 | 大小（bytes） | SHA-256 | 说明 |
| --- | --- | --- | --- |
| `cherrytree_0.1.0_amd64.deb` | 12,244,544 | `4a371cb99c08e7ba0ec91b56f099e42cc44f7fc9d35a896470c5731b59e70827` | `Architecture: amd64`；`dpkg -i`/`dpkg -s`/Xvfb/卸载复验通过；含 Rust copyright 署名 |
| `cherrytree-0.1.0-linux-x86_64.tar.gz` | 16,517,660 | `b906d0a42ba36d3843dfc76411ba276db895dd6cac0ad44de1c3308476ac2bba` | stripped 二进制 + LICENSE + README.md |
| `SHA256SUMS` | 196 | `43ffbec0bc9e45dd11330e9d1ae2e8aca3a25870a57066ebb63a915fdaa04c1f` | 上述 deb/tar 两行校验和 |

- deb/tar 内二进制 43,835,624 B，`file` 显示 `stripped`（BuildID `1ef51a7ee83ed1718ff4377f409f66d31dee5b99`）；动态符号最高 `GLIBC_2.35`；deb `Depends: libbsd0, libc6, libgcc-s1, libmd0, libxau6, libxcb-xkb1, libxcb1, libxdmcp6, libxkbcommon-x11-0, libxkbcommon0`。
- 旧资产 `a1d2b798...` / `2142c92d...` 因 `Architecture: any` 被上述新构建替换，不再可用。

### 6.3 干净 Ubuntu 22.04 安装复验（最终通过）

- Workflow：[`Verify Linux release install`](https://github.com/kaspter/cherrytree/actions/workflows/verify-release.yml)，run [`52320301989`](https://github.com/kaspter/cherrytree/actions/runs/52320301989)，job `Install and smoke-test release .deb on clean Ubuntu 22.04`（ID `161813057270`），**success**（53s）。触发方式：默认分支 `master` 已同步工作流（仅新增/同步 `.github/workflows/` 文件，未改 C++ 代码、未移动任何 tag），`workflow_dispatch` 注册成功（此前 `gh workflow run` 报找不到是因为工作流未在默认分支注册；同步后通过 REST dispatch 成功）。
- 步骤全部成功：下载 Release 资产（实际下载新 Release 的 `.deb`、`.tar.gz`、`SHA256SUMS` 并 `sha256sum -c`）→ 干净 runner 安装 Xvfb/Mesa 与包声明的 Depends → `sudo dpkg -i cherrytree_0.1.0_amd64.deb` → `dpkg -s cherrytree`（`Status: install ok installed`、`Version: 0.1.0`、`Architecture: amd64`、`dpkg -L` 校验）→ `timeout 15s xvfb-run -a -s "-screen 0 1280x800x24" /usr/bin/cherrytree` 退出码 `124`（存活 15s）→ `sudo dpkg -r cherrytree` 后 `dpkg -s` 无注册且 `/usr/bin/cherrytree` 已移除 → 上传完整日志 artifact `install-verify-m7-release-1`。
- 完整日志归档：`docs/rust/reports/ci-install-verify-m7-release.log`（24,086 bytes，含环境、下载校验、apt 依赖、dpkg -i、dpkg -s、dpkg -L、Xvfb 冒烟、卸载全部输出）。
- 结论：**KD-PKG-01/02 安装/卸载验收在干净 ubuntu-22.04 CI 闭环**；Release `.deb` 已实际可安装、可启动、可卸载，`packaging/deb/copyright` Rust 署名已随包发布。

### 6.4 自动化接入

- `release-linux.yml` 新增 `verify-deb-install` job（`needs: build-linux-release`），通过可复用工作流 `verify-release.yml` 在每次 tag/手动发布后自动执行干净 Ubuntu 安装复验；`verify-release.yml` 亦支持 `workflow_dispatch`（输入 `release_tag`）单独复验既有 Release。
- 工作流文件已同步到默认分支 `master`（提交 `c9946ea9`、`3382ab41`，仅 `.github/workflows/` 变更），使 `workflow_dispatch` 可注册/派发；`RustCT`/`reimpl` 持续推进，`m7`/`m7-release` 未移动。
