# Spike：T6.5 国际化方案与 gettext-rs 离线可得性核查

- 日期：2026-12-28
- 关联任务：T6.5（计划 §10.7：国际化；评估 `gettext-rs` 兼容 `po/` 语言文件，不可行记录替代；2 AU；至少英文与中文生效）
- 结论（先说结果）：**离线环境下 `gettext-rs 0.9.0` 在本地 registry 索引/源码/缓存中均不可得，`Cargo.lock` 无条目；系统虽带 gettext 工具与 `preloadable_libintl.so`，但无 `libintl` pkg-config 条目，且绑定层 FFI 与本仓库 `#![forbid(unsafe_code)]` 冲突。决策：不引入 gettext-rs，v1 采用纯 Rust 方案——手写子集 `.po` 解析器 + 编译期 `include_str!` 嵌入 `zh_CN.po`，英文 msgid 为回退。**
- 边界：本 spike 不修改任何 `Cargo.toml`/`Cargo.lock`，不安装系统包，不触网；只做本地只读核查。

## 1. 目标与判据

1. 核对计划 §3 依赖基线（`REIMPLEMENTATION_PLAN.md:144`）给定的 `gettext-rs 0.9.0` 在本机离线缓存中是否可得；
2. 核对系统 gettext 运行库/工具现状与链接可行性；
3. 核对上游 po 资源规模、格式特征与许可证，评估把 `zh_CN.po` 作为资源入库的体积/许可可行性；
4. 给出决策：可接入 gettext-rs / 纯 Rust 替代 / 占位不实现，并记录风险与待联网核验项。

## 2. 离线核查记录（2026-12-28，worktree `agent/M6-spec-w2` @ `3d90edc2`）

### 2.1 registry 可得性

| 核查项 | 命令 | 结果 |
| --- | --- | --- |
| registry 索引 | `find ~/.cargo/registry/index -iname "*gettext*"`；`grep -rl "gettext-rs" ~/.cargo/registry/index` | 无命中 |
| registry 源码 | `find ~/.cargo/registry/src -iname "*gettext*"` | 无命中 |
| registry 缓存 crate | `find ~/.cargo/registry/cache -iname "*gettext*"` | 无命中（缓存共 768 个 `.crate`） |
| 工作区锁文件 | `grep -c "gettext" Cargo.lock` | 0 命中（锁文件 766 个条目） |

> 索引目录仅 `index.crates.io-1949cf8c6b5b557f`（含 `.cache`）；离线构建无法解析未缓存的 crate 元数据。

### 2.2 系统 gettext 运行环境

| 核查项 | 命令 | 结果 |
| --- | --- | --- |
| 工具链 | `which gettext msgfmt msginit xgettext` | 均在 `/usr/bin/` |
| libintl 包配置 | `pkg-config --exists libintl` | 未找到（pkg=no） |
| 运行库文件 | `ls /usr/lib/x86_64-linux-gnu/ | grep -i intl/gettext` | `gettext/`、`libgettextlib-0.21.so`、`libgettextsrc-0.21.so`、`preloadable_libintl.so`；无 `libintl.so` 常规链接名 |

- `gettext-rs` 通常经 `libc`/`libintl` FFI 调 `gettext()` 绑定；绑定 crate 自身与可能的 FFI 桥接需要 unsafe，与本仓库所有 crate 的 `#![forbid(unsafe_code)]` 约束冲突。
- 即便联网可得，版本/传递依赖/MSRV/许可证也需 C2 独立登记；本轮不做该评估。

### 2.3 上游 po 资源（`out/oracle-src/po/`，只读快照，不入库）

| 核查项 | 结果 |
| --- | --- |
| `.po` 文件数 | 33 个（计划文本写“约 40 个语言文件”，实际快照 33；差异登记 §6） |
| 模板 | `cherrytree.pot`，48,256 字节，msgid 为空头条目 |
| 简体中文 | `zh_CN.po`，74,697 字节（约 73 KB），UTF-8，`Language: zh_CN` |
| `zh_CN.po` 条目 | 1037 个 `msgid`；`msgid_plural` 0；`msgctxt` 0；`#, c-format` 33；`#, fuzzy` 0 |
| 占位符样例 | `msgid "The Maximum Size for Embedded Files is %s MB."` / `msgstr "嵌入文件的最大尺寸是 %s MB"`；`%s`/`%d` 位置与 msgid 对齐 |
| 许可证 | `out/oracle-src/license.txt`：GPL-3.0-or-later；po 文件与项目同许可 |

格式特征对 v1 解析器的影响：
- **无复数形式**：`zh_CN.po` 无 `msgid_plural`，v1 可不实现 plural 选择（边界说明写入规格）。
- **无 msgctxt**：v1 不需上下文键。
- **33 条 c-format**：`%s`/`%d` 位置占位；v1 做位置替换即可，不解析宽度/精度。
- **无 fuzzy**：当前快照无 `#, fuzzy` 条目；解析器仍需跳过 fuzzy 标记（未来 po 更新可能出现），fuzzy 条目按未翻译处理（回退 msgid）。

### 2.4 上游 i18n 接线方式 [S]

- C++ 侧宏 `_("...")`（glibmm/gettext 包装，见 `ct_imports.h:34 #include <glibmm/i18n.h>` 等）；菜单标签与对话框文案经此取出。
- 上游无语言配置键（`ct_config.h/cc` 未登记 language/locale 键）；语言由进程环境 `LANG`/`LC_MESSAGES`/`LC_ALL` 决定。
- Rust 侧现状：`crates/ct-ui/src/statusbar.rs:64` 已有集中标签 `mod labels`，注释标注“OBS-2: later replaced by i18n”，是天然接入点；`commands.rs` 标签为静态注册表字符串。

## 3. 候选方案对比

| 方案 | 可行性（离线） | 优点 | 风险/代价 |
| --- | --- | --- | --- |
| A. `gettext-rs 0.9.0` + 系统 libintl | **不可行**（缓存缺失；pkg-config 缺 libintl；FFI/unsafe 边界） | 复用上游 .po/.mo 生态；复数/上下文/格式串完整 | 需联网解析依赖；unsafe 审查；系统库版本绑定；离线复现脆弱 |
| B. 纯 Rust 子集 `.po` 解析器 + `include_str!` 嵌入 catalog | **可行**（纯 std，无依赖） | 离线可构建；无 unsafe；测试可在临时目录跑合成 po；英文 msgid 天然回退 | 只支持 v1 子集（无 plural/msgctxt/索引占位符）；po 更新需重新入库资源文件 |
| C. 不做 i18n，保留英文硬编码 | 可行但不达标 | 零成本 | 不满足计划“至少英文与中文生效”验收 |

**推荐 B**：v1 实现 `crates/ct-ui/src/i18n.rs`，解析 `zh_CN.po` 子集；英文为 msgid 直返；其余语言回退英文。复数、msgctxt、索引占位符（`%1$s`）、运行期 catalog 重载、`.mo` 编译推迟（规格 §10）。

## 4. 资源入库可行性（方案 B）

- 体积：`zh_CN.po` 约 73 KB 源码嵌入；编译期字符串不产生运行时读取；不引入打包期工具链。
- 许可：与项目同为 GPL-3.0-or-later，随源码入库合规；文件头保留译者/版权信息（`zh_CN.po:1-10`），不剥离头部注释。
- 位置：`crates/ct-ui/assets/po/zh_CN.po`，`include_str!` 编译期嵌入；不读取系统 `/usr/share/locale`。
- 其他 32 个 `.po` v1 不入库；未来按方案 B 同一管线补充。

## 5. 待联网/后续核验项（不阻断 v1）

- 若未来重新评估 gettext-rs：联网核对 0.9.0 源码、MSRV、传递依赖、许可证与 FFI 封装；C2 登记许可证。
- 上游 .po 更新时复核 plural/msgctxt/fuzzy 条目是否出现；v1 解析器对未支持条目的回退行为需有测试断言。
- 语言列表与 i18n 设置入口（首选项对话框）归 T6.1/T6.x 接线；v1 只提供解析与查询 API。

## 6. 差异登记建议（供 A0 写入 known-diffs，本任务不改 known-diffs.md）

- KD-I18N-01：v1 不使用 gettext-rs/系统 libintl，翻译来自内嵌纯 Rust 解析的 `.po`；无 plural/msgctxt/索引占位符支持。
- KD-I18N-02：计划文本“约 40 个语言文件”，上游快照实际 33 个 `.po`；v1 仅内置简体中文，其余语言回退英文。
