# GitHub Actions Linux Release Pipeline

- 状态：进行中（工作流已入库，真实 GitHub Actions 运行待触发/跟踪）
- 范围：Linux x86_64 release 自动构建与 GitHub Release 资产发布；不改业务代码、不移动既有 tag `m7`。
- 工作流：`.github/workflows/release-linux.yml`
- 相关文档：`packaging/README.md` GitHub Actions release workflow 章节。

## 1. 现状检查

- `RustCT`/`reimpl` 分支此前无 `.github/workflows/`（默认分支 `master` 上是上游 C++ 的 AppImage/macOS/Windows 工作流，与 RustCT 无关）。
- 现有 `packaging/build-deb.sh` 已支持 `CT_BIN`、`CT_VERSION`、`CT_STRIP=1`、`--out`，无需修改业务代码或打包脚本；本地用 `CT_STRIP=1` 验证可生成 `.deb`（依赖由 readelf/ldd 派生）。
- 构建环境参考 `docs/rust/spikes/gpui-linux.md`：Ubuntu + `libxkbcommon-x11-dev` 等开发库；CI 直接使用系统包，不依赖沙箱 `scripts/m4-env.sh`。

## 2. 工作流设计

- 触发：annotated tag `m*` push；`workflow_dispatch`（输入现有 `release_tag`，可选 `draft`）。工作流只校验 tag 存在并附加资产，绝不创建/移动 tag。
- 权限：顶层 `permissions: contents: write`；`actions/checkout@v4` 使用 `persist-credentials: false`；发布步骤使用 `GH_TOKEN: ${{ github.token }}`，无 PAT、无第三方 action、不打印 token。
- 构建：`cargo build --release --locked -p ct-ui`（Rust 1.101.0，按 `rust-toolchain.toml`）；Xvfb 15s 存活冒烟。
- 打包：调用 `packaging/build-deb.sh`并设 `CT_STRIP=1`；同时生成 stripped tar.gz 与 `SHA256SUMS`。
- 发布：`gh release view/upload/create`；已存在 Release 则 `--clobber` 上传，不存在则创建并上传；Release notes 记录 tag、source commit、run URL、Rust 版本与资产说明。

## 3. 真实运行记录

- 待触发：见后续更新（workflow run URL、Release URL、资产大小/SHA256、结果原因）。
