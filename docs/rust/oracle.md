# 上游 Oracle 构建与调用（T0.4）

## 1. 目标与对象

- 上游仓库：`https://github.com/giuspen/cherrytree`（本地 `master`）。
- 固定基线：`1d4923ea0997987979b201077e1e514940441ac6`（`master` @ 2026-12-24，版本输出 `CherryTree 1.7.4`）。
- 用途：作为行为与导出结果的参照 oracle（`[O]` 级证据）；Rust 侧不调用、不链接、不翻译原版代码，只通过 CLI 输出做 L2/L3 比对。
- 产物位置：`out/oracle-src/build/cherrytree`（`out/` 被 gitignore，不入库）；构建日志 `out/oracle-build.log`。

## 2. 环境与依赖（Ubuntu 22.04.5 LTS，2026-12-26 实测）

Rust 工具链与 oracle 无关；需要 g++ 11、cmake、ninja、pkg-config、xvfb 和 GTK3 开发包。`BUILDING.md`（Ubuntu 22.04 走 GTK3 + libxml++2.6 分支）对应安装命令：

```sh
sudo apt-get update
sudo apt-get install -y build-essential cmake ninja-build \
  libgtkmm-3.0-dev libgtksourceview-4-dev libxml++2.6-dev libsqlite3-dev \
  gettext libgspell-1-dev libcurl4-openssl-dev libuchardet-dev libfribidi-dev \
  libvte-2.91-dev libfmt-dev libspdlog-dev file libxml2-utils \
  webp-pixbuf-loader xvfb
```

实测 pkg-config 版本：gtkmm-3.0 3.24.5、gtksourceview-4 4.8.3、libxml++-2.6 2.40.1、gspell-1 1.9.1、vte-2.91 0.68.0、fmt 8.1.1、spdlog 1.9.2。

环境注意事项：

- `archive.ubuntu.com` 在本沙箱返回 503，本次把 `/etc/apt/sources.list` 临时替换为 `https://mirrors.aliyun.com/ubuntu/` 后安装（原文件备份在 `/etc/apt/sources.list.bak`）；其它环境如官方源可用无需切换。
- `BUILDING.md` 里的 `texlive-latex-base dvipng` 是 LaTeX 可选支持，本次未安装；原版启动时会打印 `dvipng: not found` 并继续，不影响 html/txt 导出。
- 原版是 GTK 应用，无 `DISPLAY` 时需 `xvfb-run -a`；`scripts/oracle/cherrytree.sh` 已自动处理。

## 3. 复现构建

```sh
# 仓库根目录
bash scripts/oracle/build.sh
```

脚本行为：检查 pkg-config 模块（缺失会打印 apt 命令并退出 1）→ 若 `out/oracle-src/src/ct` 不存在则 `git archive 1d4923ea... | tar -x -C out/oracle-src` → 在 `out/oracle-src` 执行 `./build.sh release notest`（日志写 `out/oracle-build.log`）→ 校验 `build/cherrytree` 存在且 `--version` 含 `CherryTree 1.7.4`。

实测结果（2026-12-26）：

- 构建命令 `./build.sh release notest`：CMake Release，GTK3，系统共享 fmt/spdlog，`BUILD_TESTING` 关闭；ninja 284 个目标全部完成，构建日志中 `warning:` 0 条、`error:` 0 条。
- 二进制：`out/oracle-src/build/cherrytree`，10,416,000 字节，SHA-256 `8210c6fd6ef8fc3b5dd397a009641e2fbbccbd9b329fc5fdfd461d13ad1d69eb`。
- 版本输出：`CherryTree 1.7.4`；运行时版本日志：GTK 3.24.33、GLib 2.72.4、GtkSourceView 4.8.3、Pango 1.50.6、Cairo 1.16.0、SQLite 3.37.2、libxml2 20913。
- 再次执行 `bash scripts/oracle/build.sh` 为增量的 nop 构建，6.6 秒完成（验证脚本可重复）。

## 4. 调用封装

```sh
# 任意上游 CLI 选项；无 DISPLAY 时自动 xvfb-run -a
bash scripts/oracle/cherrytree.sh --export_to_html_dir /tmp/ct_out crates/ct-testkit/fixtures/test_документ.ctb
```

- `CT_ORACLE_BIN=/path/to/cherrytree` 可覆盖二进制路径。
- 已验证选项（本次实跑）：`--export_to_html_dir <dir>`；上游还提供 `--node`、`--node-id`、`--export_to_txt_dir`、`--export_to_pdf_dir`、`--export_overwrite`、`--export_single_file` 等，M3 的 T3.6 建选项矩阵时逐项实跑记录。
- T3.x 导出比对将调用该 wrapper，把原版输出当作 L2 参照。

## 5. 导出基线（对 fixture 实测）

```text
bash scripts/oracle/cherrytree.sh --export_to_html_dir /tmp/ct_out2 crates/ct-testkit/fixtures/test_документ.ctb
exit 0
```

- 生成 17 个文件、49,050 字节：`index.html`、10 个节点 html（含俄文节点名）、`images/`、`EmbeddedFiles/`、`res/`。
- 日志中的 `config.cfg missing` 警告与 `dvipng` 缺失提示均不影响退出码与导出产物。
- 输出目录结构可供 T1.7/T3.3 的比对 harness 作为 fixture 真值之外的补充基准。

## 6. 不在本任务内

- 不构建上游 C++ 单元测试（`notest`；googletest 子模块未初始化），需要 L3 原版参照时再单独补。
- 不修改 `out/oracle-src` 中的任何源码；不在仓库跟踪 `out/`。
