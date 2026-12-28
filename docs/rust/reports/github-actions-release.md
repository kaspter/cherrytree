# GitHub Actions Linux Release Pipeline

- 状态：**已完成（2026-12-28）**——工作流已入库，真实 GitHub Actions 构建成功并发布 GitHub Release 资产。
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
- 资产（Release API digest 与本地下载 `sha256sum -c SHA256SUMS` 一致）：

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