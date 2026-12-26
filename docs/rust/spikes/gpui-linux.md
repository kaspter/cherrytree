# GPUI Linux 栈 spike 报告（T0.3）

- 日期：2026-12-26
- 环境：Ubuntu 22.04.5 LTS（x86_64，4 vCPU / 7 GiB）、Rust 1.101.0、Xvfb 2:21.1.4-2ubuntu1.7~22.04.16、Mesa llvmpipe（libgl1-mesa-dri / libegl-mesa0）
- 工程：`spikes/gpui_linux/`（独立 Cargo 工程，`Cargo.toml` 内含 `[workspace]`，不属于主 workspace）
- 结论：**PASS（带基线修正）**。GPUI 栈在 Linux X11（Xvfb 软件渲染）下可编译并渲染 gpui-rich 富文本（粗体、斜体、字号、颜色、背景高亮、内联 data-URI 图片、中文）；计划 §3.1 原定的 `gpui 0.3.0 + gpui-kit 1.1.0 + gpui-rich 0.1.0-pre.3` 组合无法解析，实际可用基线为 **`gpui-kit =0.10.0`（内含 `gpui-pre 0.3.12`）+ `gpui-rich =0.1.0-pre.3`**，不直接依赖 `gpui`。

## 1. 依赖基线修正（计划 §3.1）

### 1.1 原组合不可解析

按计划 §3.1 原表在临时工程写入 `gpui = "=0.3.0"`、`gpui-kit = "=1.1.0"`、`gpui-rich = "=0.1.0-pre.3"` 后执行 `cargo generate-lockfile`，exit 101：

```text
error: failed to select a version for `gpui-pre-macros`.
    ... required by package `gpui-kit v0.10.0`
    ... which satisfies dependency `gpui-kit = "^0.10.0"` of package `gpui-rich v0.1.0-pre.3`
versions that meet the requirements `=0.3.12` are: 0.3.12

all possible versions conflict with previously selected packages

  previously selected package `gpui-pre-macros v0.3.16`
    ... which satisfies dependency `gpui_macros = "=0.3.16"` of package `gpui-kit v1.1.0`
```

原因：`gpui-rich 0.1.0-pre.3` 依赖 `gpui-kit ^0.10.0`（gpui-kit 0.10.0 → `gpui-pre =0.3.12` / `gpui-pre-macros =0.3.12`），而 `gpui-kit 1.1.0` → `gpui-pre-macros =0.3.16`，两者对同一宏 crate 的精确锁定冲突；`gpui` 0.3.0 与 `gpui-pre` 0.3.12 也不是同一发布家族。

### 1.2 实际可用组合

`spikes/gpui_linux/Cargo.toml`：

```toml
gpui-kit = { version = "=0.10.0", default-features = false }
gpui-rich = { version = "=0.1.0-pre.3", default-features = false, features = ["gpui"] }
```

`cargo tree` 核实：

```text
gpui-linux-spike v0.1.0
├── gpui-kit v0.10.0
└── gpui-rich v0.1.0-pre.3
gpui-pre v0.3.12
├── gpui-base v0.10.0
│   └── gpui-kit v0.10.0
└── gpui-pre-linux v0.3.12
```

- `gpui-rich` 与 `gpui-kit` 共用同一份 `gpui-pre 0.3.12`（`Cargo.lock` 中只有一份 `gpui-pre`）。
- 应用侧只依赖 `gpui-kit`，经 `use gpui_kit::*` 使用 GPUI 类型（`App`、`AppContext`、`Entity`、`Bounds`、`WindowOptions`、`div`、`px` 等），不直接把 `gpui` 写进依赖；`gpui-rich` 经 `gpui_rich::prelude::*` 使用。
- `spikes/gpui_linux/Cargo.lock` 已提交（696 个 package），保证复现。

### 1.3 对后续编码的约束

- `ct-ui` / `ct-editor` 的 `[workspace.dependencies]` 应写 `gpui-kit = { version = "=0.10.0", default-features = false }` 与 `gpui-rich = { version = "=0.1.0-pre.3", default-features = false, features = ["gpui"] }`，**不要**再引入 `gpui =0.3.0` 或 `gpui-kit =1.1.0`。
- `scripts/check.sh` 的依赖守卫按前缀 `gpui` / `gpui-` 匹配，本组合仍被正确限制在 `ct-editor` / `ct-ui`。

## 2. 系统依赖

### 2.1 链接期缺失与安装

Rust 侧全部 crate 编译通过后，链接报错（exit 101）：

```text
rust-lld: error: unable to find library -lxkbcommon-x11
collect2: error: ld returned 1 exit status
```

安装的 apt 包（`apt-get install`，阿里云镜像）：`libxkbcommon-x11-dev`（带入 `libxcb-xkb-dev`）、`libxkbcommon-dev`、`libxcb1-dev`、`libwayland-dev`、`libx11-dev`、`libfontconfig1-dev`。

运行时 `ldd target/debug/gpui-linux-spike` 直接依赖：

```text
libxcb.so.1 => /lib/x86_64-linux-gnu/libxcb.so.1
libxkbcommon.so.0 => /lib/x86_64-linux-gnu/libxkbcommon.so.0
libxkbcommon-x11.so.0 => /lib/x86_64-linux-gnu/libxkbcommon-x11.so.0
```

### 2.2 渲染与字体

- 渲染走 Mesa 软件栈（Xvfb 下 llvmpipe），无需 GPU。
- 中文由 fontconfig 回退到 `wqy-zenhei.ttc`（WenQuanYi Zen Hei）；CI/新环境需预装至少一款 CJK 字体，否则中文会显示为豆腐块。

## 3. 编译验证

| 命令 | 结果 |
| --- | --- |
| `cargo build --manifest-path spikes/gpui_linux/Cargo.toml` | exit 0（装 `libxkbcommon-x11-dev` 后；所有依赖与 spike 编译通过，0 warning） |
| `cargo build --locked --manifest-path spikes/gpui_linux/Cargo.toml`（touch `src/main.rs` 后增量） | exit 0，56.62 s（大头是最终链接），0 warning |
| debug 二进制产物 | `spikes/gpui_linux/target/debug/gpui-linux-spike`，752,371,976 字节（未 strip，不入库） |

首轮全量编译涵盖 wgpu、naga、cosmic-text、gpui-pre 系列、gpui-rich 等约 696 个 package，耗时明显长于主 workspace；最终链接写出 752 MB 的 debug 二进制产物是增量耗时的主因。`target/` 由根 `.gitignore` 的 `spikes/**/target/` 忽略。

## 4. 运行验证（X11 / Xvfb）

复现脚本：`spikes/gpui_linux/run_xvfb.sh [screenshot.png]`（先 `cargo build --locked`，再在独立 `Xvfb :98 -screen 0 1280x800x24` 上启动，存活 6 s 后 `import -window root` 截屏；可用 `GPUI_SPIKE_DISPLAY` 改显示号）。

```bash
bash spikes/gpui_linux/run_xvfb.sh out/spikes/gpui-linux-xvfb.png
# OK: gpui-linux-spike alive under Xvfb :98; screenshot saved to ...
```

- 进程存活 ≥ 6 s，stderr 无输出，窗口 900×680。
- 连续两次运行（手工 Xvfb :98 与 `run_xvfb.sh`）截图逐像素一致：`compare -metric AE` = 0，sha256 均为 `a6e1c994c12bcd9933bca03c7960ef40d3f7d3fed2e05f91361971ece852a0e1`，说明 Xvfb 渲染后端可做确定性截图回归。
- 截图入库为 `docs/rust/spikes/gpui-linux-xvfb.png`（43,815 字节；T0.3 交付物明确要求报告含截图，`scripts/gate.sh` 的 `docs/rust/spikes/*` 白名单允许该证据文件；产物截图仍按 D6 不入库）。

![GPUI Linux spike under Xvfb](gpui-linux-xvfb.png)

截图中可见的渲染结果：

1. 标题段落（`StyleId::TITLE`）：`CherryTree RustCT — GPUI Linux spike`，自动换行，字号与粗细正确。
2. 内联字符样式：`Plain text, `、**bold**、*italic*、`blue 18pt`（18 pt 半粗 + `#0b57d0`）、`highlighted span`（半透明 `#ffd43b6b` 背景高亮）。
3. 内联对象：`data:image/png;base64,...` 的 2×1 像素 PNG 经 `ImageAssetId::new` + `InlineObject::Image { width_pt: 120, height_pt: 60, valign: Middle }` 成功解码并绘制为红→蓝渐变（`gpui-rich` 内联图片链路可用）。
4. 中文段落：`中文渲染检查：节点、富文本、表格、代码框。` 字体回退正常，无缺字。

API 使用面（均为 gpui-kit 0.10.0 / gpui-rich 0.1.0-pre.3 公开安全 API）：

- `gpui_kit::application().run` + `gpui_kit::init` + `register_default_keybindings` + `gpui_kit::open_window`；
- `RichDocumentView::new_with_config(document, ViewConfig::default().with_policy(...).with_theme(ThemeSource::FollowApp), cx)`、`view.register_markdown_input_rules()`；
- `RichEditor::new(&self.document_view)` + `gpui_kit::base::FocusableExt::focus_ring(..., false)`，背景取 `document_view.read(cx).active_theme(cx).canvas.surface_background`；
- `Document::new()` / `add_paragraph(InlineContent, BlockStyle)`、`InlineStyle::{bold, italic, with_font_size, with_weight, with_color, with_background}`、`InlineObject::Image`。

## 5. X11 / Wayland / 无显示行为

| 场景 | 命令 | 结果 | 结论 |
| --- | --- | --- | --- |
| X11（Xvfb 软件渲染） | `bash spikes/gpui_linux/run_xvfb.sh <png>` | 存活，截图渲染正确，两次截图 AE=0 | **可用**，作为 CI 与截图回归固定后端 |
| Wayland（有后端、无合成器） | `env -u DISPLAY WAYLAND_DISPLAY=wayland-0 XDG_RUNTIME_DIR=/tmp/xdg-rt ./target/debug/gpui-linux-spike` | exit 101，panic：`failed to connect to Wayland compositor at /tmp/xdg-rt/wayland-0: No such file or directory (os error 2)`（`gpui-pre-linux-0.3.12/src/linux/platform.rs:381:45`） | 二进制已编入 Wayland 后端，设置 `WAYLAND_DISPLAY` 时优先选 Wayland；缺合成器时快速失败、报错明确。**沙箱内无 weston/sway，Wayland 实际渲染未验证**，留给真机/有合成器环境按 T4.1 补验 |
| 无显示（无 `DISPLAY`、无 `WAYLAND_DISPLAY`） | `env -u DISPLAY -u WAYLAND_DISPLAY timeout 10 ./target/debug/gpui-linux-spike` | exit 124（进程一直存活到 10 s 超时），stderr 空 | `gpui-pre-linux 0.3.12` 的 `GraphicalEnvironment::detect()` 在无显示环境变量时回落为 headless（`platform.rs` 的 `connect_initially`：无可用显示服务器且允许 headless 时进入 headless 连接），不崩溃、无窗口；**不能**用于截图回归，可用于纯逻辑/无渲染测试 |

## 6. 风险与后续建议

- **D4 锁定**：锁定 `gpui-kit =0.10.0`（传递 `gpui-pre 0.3.12`）+ `gpui-rich =0.1.0-pre.3`；后续升级单独立任务，只改 `ct-editor` / `ct-ui` 与转换测试（`gpui-rich` 仍处 pre 阶段，API 可能破坏性变更）。
- **R6 跟踪**：Wayland 真机渲染待验证；v1 以 X11（Xvfb）为 GA 与回归后端（与 D2 默认值一致）。
- **CI 镜像**：需预装 `libxkbcommon-x11-dev`、`libxkbcommon-dev`、`libxcb1-dev`、`libxcb-xkb-dev`、`libx11-dev`、`libwayland-dev`、`libfontconfig1-dev`、Mesa 软件渲染库、Xvfb、ImageMagick（`import`/`compare`）与 CJK 字体。
- **unsafe 边界**：spike 自有代码无 `unsafe`；spike 是独立工程不属 `scripts/check.sh` 扫描范围。进入主 workspace 后 `ct-editor` / `ct-ui` 仍受 `#![forbid(unsafe_code)]` 与 unsafe 守卫约束，只调用 gpui 家族公开安全 API。
- **编译体量**：GPUI 栈 debug 链接产物体积大（752 MB）、增量全链接约 1 分钟，后续 CI 应缓存 `target/` 并考虑链接参数（如 `-C link-arg=-fuse-ld=lld` 已默认启用）。