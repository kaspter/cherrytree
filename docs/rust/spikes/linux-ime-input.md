# Spike：Linux 输入法（XIM）可用性与降级取证（T5.3）

> 用途：记录 T5.3 规格引用的 Linux IME 后端机制与沙箱实测结论。**只做只读检查，未安装/未改系统、未起并行 cargo 或完整构建。**
> 基线：gpui-rich 0.1.0-pre.3（`gpui-pre 0.3.12` / `gpui-pre-linux 0.3.12` / `zed-xim 0.4.0-zed`，registry 路径 `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`）；沙箱 Xvfb `:99`。
> 配套规格：`docs/rust/spec/text-input-ime.md` §5。

## 1. 后端机制（源码取证）

| 事实 | 证据位置 |
| --- | --- |
| gpui-pre Linux/X11 唯一 IME 后端是 XIM | `gpui-pre-linux-0.3.12/src/linux/x11/xim_handler.rs`：`XimHandler` 实现 `zed_xim::ClientHandler`，负责连接、IC 创建、preedit/commit 回调 |
| XIM 客户端库 | `zed-xim-0.4.0-zed/src/x11rb.rs`；`X11rbClient::init(conn, screen_num, im_name: Option<&str>)`（`:161`） |
| 服务名解析顺序 | `x11rb.rs:423–425`：先 `std::env::var("XMODIFIERS")` 剥 `@im=` 前缀；未命中再读根窗口 `XIM_SERVERS` 属性原子列表（`:400–455`）；两者均无 → `ClientError::NoXimServer` |
| 连接失败被吞 | `gpui-pre-linux-0.3.12/src/linux/x11/client.rs:488`：`let ximc = X11rbClient::init(...).ok();`——连接失败不 panic，仅 `ximc=None`，视图回退直接字符路径 |
| 未接入的协议 | gpui-pre 源码中无 ibus / dbus text-input / fcitx5 dbus-frontend / fcitx4 / scim / uim 对接；`gpui-pre-linux-0.3.12/src/linux/x11/` 下 IME 相关文件仅 `xim_handler.rs` |
| 预编辑状态归属 | gpui-rich 视图 `ime_preedit`（`block_id, replace_range, text, selected_range`），与 `Document`/`History` 分离；commit 后才入 History |

## 2. 沙箱环境实测（可复现命令）

### 2.1 显示与输入法环境变量

```bash
env | grep -iE "XMODIFIERS|GTK_IM_MODULE|QT_IM_MODULE|INPUT_METHOD|IM_MODULE|DISPLAY|XDG_SESSION_TYPE"
```

结果：

- `DISPLAY=:99.0`；`DISPLAY_WIDTH=1920`、`DISPLAY_HEIGHT=1080`、`DISPLAY_DEPTH=24`。
- `XMODIFIERS`、`GTK_IM_MODULE`、`QT_IM_MODULE`、`INPUT_METHOD`、`IM_MODULE` **均未设置**。

### 2.2 输入法守护进程与二进制

```bash
ps aux | grep -iE "ibus|fcitx|scim|uim" | grep -v grep
for b in ibus fcitx fcitx5 fcitx-remote ibus-daemon ibus-engine-scim scim; do which $b 2>/dev/null; done
dpkg -l | grep -iE "ibus|fcitx|scim"
```

结果：

- 进程：`/usr/bin/fcitx5 --replace`（PID 377）在跑；**无 ibus/scim/uim 进程**。
- 二进制：仅 `/usr/bin/fcitx5`；无 ibus 系列命令。
- 已装包：`fcitx5`、`fcitx5-chinese-addons(-bin/-data)`、`fcitx5-frontend-gtk3`、`fcitx5-frontend-qt5`、`fcitx5-module-pinyinhelper/-punctuation/-modules`；**无 `fcitx5-xim` / `fcitx5-frontend-xim` 包，无 ibus 包**。

### 2.3 fcitx5 addon 与 XIM 注册

```bash
ls /usr/lib/x86_64-linux-gnu/fcitx5/            # 前端 addon .so
ls /usr/share/fcitx5/addon/                    # 前端 addon 配置
xprop -root XIM_SERVERS                          # 根窗口 XIM 服务原子
```

结果：

- fcitx5 模块目录仅有 `dbusfrontend.so`、`dbus.so`、`fcitx4frontend.so`、`ibusfrontend.so`、`kimpanel.so`、`testfrontend.so` 等；**无 `libxim.so` / XIM frontend addon 配置**。
- `xprop -root XIM_SERVERS`：`XIM_SERVERS: no such atom on any window.`——**根窗口未发布任何 XIM 服务**；`_XKB_RULES_NAMES = evdev, pc105, us`。
- fcitx5 进程自身环境（`/proc/377/environ`）带 `XMODIFIERS=@im=fcitx`、`GTK_IM_MODULE=fcitx`、`QT_IM_MODULE=fcitx`、`DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1234/dbus-session-bus`；这些变量未继承到应用 shell。

### 2.4 dbus 与会话连通性

```bash
env | grep -i DBUS                       # 应用 shell 无 DBUS_SESSION_BUS_ADDRESS
ls -la /run/user/1234/                   # dbus-session-bus 套接字存在
fcitx5-remote                            # 缺 bus："Failed to create dbus connection"，abort
DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1234/dbus-session-bus fcitx5-remote
```

结果：

- 默认 shell 无 `DBUS_SESSION_BUS_ADDRESS`；`fcitx5-remote` 无 bus 时 `std::runtime_error: Failed to create dbus connection` 并 abort。
- 显式指定 bus 后 `fcitx5-remote` 返回 `1`（inactive/英文态）；`fcitx5-remote -n` 在此版本不支持（usage 无 `-n`）；用户配置目录 `~/.config/fcitx5/profile` 为空（默认输入法组）。
- 中文词库 addon（pinyin/pinyinhelper/punctuation/table）已装，但因 XIM 前端缺失，gpui-pre 路径接不到 fcitx5。

### 2.5 locale

```bash
locale
echo "LANG=$LANG"
```

结果：`LANG=en_US.UTF-8`，`LC_CTYPE` 等均 `en_US.UTF-8`；中文 locale 未在本 spike 验证（真机补验项）。

## 3. 结论

### 3.1 可用性判定

| 项 | 沙箱结论 |
| --- | --- |
| 拉丁/ASCII 键盘直入 | **可用**（直接字符路径，不依赖 IME 后端） |
| fcitx5 拼音/中文 commit 落字 | **不可用**：无 XIM frontend addon、根窗口无 `XIM_SERVERS`；gpui-pre 又只走 XIM，不走 fcitx5 dbus/ibus frontend |
| preedit 候选窗交互 | **未验证**（无 XIM 服务可连） |
| ibus / 其他 IME | 未安装，不适用 |

**降级范围（T5.3 规格 §5.2 冻结）**：IME 连接失败不 panic、不阻塞启动；回退直接字符路径；preedit 标记区间为空；普通输入、选区、复制不受影响；不新增三方 IME 依赖、不自绘候选窗、不自接 fcitx5 dbus 协议。

### 3.2 真机 / 有 XIM 环境补验清单（B 阶段回填）

1. 具备 XIM 服务：安装 fcitx5 XIM frontend 或 ibus XIM 桥；确认 `xprop -root XIM_SERVERS` 非空。
2. 启动应用前导出：`XMODIFIERS=@im=<server>`、`GTK_IM_MODULE`、`QT_IM_MODULE`、`DBUS_SESSION_BUS_ADDRESS`（按所选后端）。
3. 断言项：Ctrl+Space 切换引擎；拼音候选 preedit 高亮区间正确；commit 后中文落入选区；undo 可回退；候选窗跟随 caret 位置。
4. 非 BMP 字符（emoji/扩展汉字）偏移与组合键行为按 T5.3 规格 T5.3-3 用例核对。
5. 若真机环境走 Wayland：gpui-pre Linux 后端在无合成器时快速失败（见 `gpui-linux.md` §Wayland 行）；Wayland 文本-input 协议不在本后端范围。

## 4. 证据局限

- 本 spike 未启动可编辑 gpui-rich 窗口做端到端 IME 冒烟；后端结论基于 gpui-pre/zed-xim 源码 + 环境只读检查。
- 沙箱 fcitx5 处于 inactive 态、默认输入法组；即便补齐 XIM frontend，引擎选择/词库可用性仍需真机复验。
- 未验证 `XMODIFIERS` 与根 `XIM_SERVERS` 同时存在时 zed-xim 的最终选择顺序（OBS-4，见规格 §8）。
