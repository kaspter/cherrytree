# Spike：T5.10 拼写检查依赖成熟度与离线可得性核查

- 日期：2026-12-27
- 关联任务：T5.10（计划 §10.6：拼写检查，先查 hunspell 绑定成熟度，不可用按决策门降级；2 AU，产出 spike 报告 + 可选实现）
- 结论（先说结果）：**离线环境下两个候选 crate（`zspell 0.5.5` / `hunspell-rs 0.4.0`）本地 registry 缓存均缺失，当前无法构建；许可证/特性/API 成熟度无法离线核验。建议 M5 v1 按决策门降级：不接入拼写检查引擎，保留配置键与 UI 占位；联网后由 A0 批准依赖、C2 登记许可证，优先评估纯 Rust 的 `zspell`。**
- 边界：本 spike 不修改任何 `Cargo.toml`/`Cargo.lock`，不安装系统包，不触网；只做本地只读核查。

## 1. 目标与判据

1. 核对计划 §3 依赖基线（`REIMPLEMENTATION_PLAN.md:127`）中两个候选在本机离线缓存中是否可得；
2. 核对系统侧 hunspell 运行库与词典现状；
3. 核对上游 CherryTree 拼写检查的实际依赖、配置键与 UI 形态，作为未来实现口径参照；
4. 给出决策建议：可实现 / 占位降级 / 不实现，并记录风险与待联网核验项。

## 2. 上游行为取证（oracle 快照）

### 2.1 实际依赖与适配器

- 上游使用 GNOME **libspelling**（封装 gspell/hunspell）：`ct_actions_edit.cc:32 #include <libspelling.h>`；`ct_text_view.cc:439-469` 重建拼写适配器：
  - `_static_spell_checkers: unordered_map<string, GspellChecker*>`（`ct_text_view.cc:32`）按语言缓存 checker；
  - `spelling_checker_get_default()` 获取默认 checker；`spell_check_lang` 非空则 `spelling_checker_set_language`；
  - `spelling_text_buffer_adapter_new(buffer, checker)` 挂到缓冲；适配器提供右键菜单模型（`get_menu_model`）并以 action group `"spelling"` 插入（`:463-469`）。
- 开关动作：`CtActions::toggle_ena_dis_spellcheck`（`ct_actions_edit.cc:582-586`）；`_validate_enable_spell_check` 在语言不可用时回退关闭（`:589-606`，`gspell_language_get_available()` 判定）。
- 菜单：`spellcheck_toggle`，快捷键 `Shift+Alt+S`（`ct_menu_actions.cc:305-306`、`ct_menu_ui.cc:293`）。

### 2.2 配置键（`config-keys.md` §3 已登记）

| 键 | 类型 | 默认 | 说明 | 证据 |
| --- | --- | --- | --- | --- |
| `enable_spell_check` | bool | `false` | 为真才读语言键 | `ct_config.h:120-121`、`ct_config.cc:307,642` |
| `spell_check_lang` | string | `""` | 语言码（如 `en_US`） | `ct_config.cc:308,644` |

### 2.3 词典资源

- 上游仓库 `hunspell/` 目录随包携带 20 个语言（`cs_CZ de_DE el_GR en_GB en_US es_ES fr hy_AM it_IT lt_LT nl pl_PL pt_BR ru_RU sl_SI sv_FI sv_SE tr_TR uk_UA`），39 个文件（`.aff`/`.dic` + README）。
- 计划 §4 明确 **gspell 不引入**（`REIMPLEMENTATION_PLAN.md:160`）；本项目 Rust 侧只在 `zspell` 与 `hunspell-rs` 间二选一。

## 3. 候选 crate 基线（计划给定版本）

| crate | 计划版本 | 形态 | 备注（待联网核验） |
| --- | --- | --- | --- |
| `zspell` | 0.5.5 | 纯 Rust，Hunspell 词典兼容引擎 | 无系统库链接；理论上契合 `#![forbid(unsafe_code)]`；许可证/API/MSRV/特性集**离线未核验** |
| `hunspell-rs` | 0.4.0 | FFI 绑定系统 `libhunspell` | 依赖系统运行库；绑定层存在 FFI/unsafe 边界，需 wrapper 审计；许可证/API/MSRV**离线未核验** |

> 两者目前仅记录在根 `Cargo.toml` 的 `[workspace.metadata.ct-dependency-baseline]`（`Cargo.toml:61-62`），**未进入任何 crate 依赖、未出现在 `Cargo.lock`**。

## 4. 离线可得性核查（可复现命令）

### 4.1 本地 registry 源码与缓存

```bash
# 源码解压目录（768 个已缓存 crate）
ls /home/user/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/ | grep -iE "zspell|hunspell|spell|aspell|enchant"
# 索引缓存（688 条索引记录）
grep -rl "zspell" /home/user/.cargo/registry/index/index.crates.io-1949cf8c6b5b557f/.cache | wc -l
grep -rl "hunspell" /home/user/.cargo/registry/index/index.crates.io-1949cf8c6b5b557f/.cache | wc -l
# 压缩包缓存
find /home/user/.cargo/registry/cache -iname "*spell*" -o -iname "*hunspell*"
# 工作区锁文件
grep -iE "zspell|hunspell|spell" Cargo.lock
```

实测结果（2026-12-27，toolchain cargo/rustc 1.101.0）：

| 检查项 | 结果 |
| --- | --- |
| registry 源码目录匹配 | **无匹配**（`NO MATCH`） |
| 索引缓存 `zspell` 记录 | 0 条 |
| 索引缓存 `hunspell` 记录 | 0 条 |
| cache 压缩包 | 无 |
| `Cargo.lock` 拼写检查依赖 | **无** |

结论：在 `CARGO_NET_OFFLINE=true` 下，两个候选都无法解析、拉取与编译；本项目当前 `Cargo.lock` 锁定依赖集中无任何拼写检查能力（lock 共 766 条记录，`grep -i spell/hunspell` 无命中）。

### 4.2 系统侧 hunspell 运行库与词典（只读）

```bash
ldconfig -p | grep -i hunspell
ls /usr/share/hunspell/
which aspell enchant hunspell
dpkg -l | grep -i hunspell
```

实测：

| 项 | 现状 |
| --- | --- |
| 运行库 | `libhunspell-1.7.so.0` → `/lib/x86_64-linux-gnu/libhunspell-1.7.so.0`（包 `libhunspell-1.7-0 1.7.0-4build1`） |
| 词典 | 仅 `en_US.aff`、`en_US.dic`（包 `hunspell-en-us 1:2020.12.07-2`） |
| 其他拼写引擎 | `aspell`/`enchant`/`hunspell` 可执行文件均不存在 |
| 其他语言词典 | 无（仅 en_US） |

即：即便选 `hunspell-rs`，本机也只有 en_US 可用；上游 20 语言词典需要随包分发或由系统包提供。

## 5. 成熟度风险（离线可判断部分）

1. **离线阻塞**：crate 未缓存，`--offline` 构建必然失败；B 阶段若要实现，必须先联网 `cargo fetch` 锁入 `Cargo.lock`（计划 §8.3 依赖准入流程）。
2. **FFI 边界**：`hunspell-rs` 绑定系统库，Rust 侧需封装 unsafe 调用；项目全局 `#![forbid(unsafe_code)]`，需在适配层隔离 FFI 并由 C2 审计；`zspell` 纯 Rust 路线无此问题（待核验其自身是否含 unsafe）。
3. **许可证待登记**：计划 §14/D5 要求新增依赖逐个登记许可证；hunspell 系许可证（MPL/GPL 兼容情况）需联网核对上游 crate `LICENSE` 与 `Cargo.toml`。
4. **词典分发**：引擎与词典分离；v1 若只支持 en_US，需明确词典文件来源（随包或系统）；多语言对齐上游 20 语言是后续工作。
5. **UI 适配**：上游右键候选菜单由 libspelling 适配器提供；gpui-rich 侧的错词波浪线标记、右键候选菜单属于未验证能力，需另开渲染/交互 spike，不在本 spike 结论内。

## 6. 决策建议

### 6.1 当前（离线、A 阶段）

- **降级口径**：T5.10 在 M5 v1 **不接入拼写检查引擎**；保留配置键 `enable_spell_check`/`spell_check_lang` 的存取（与 `config-keys.md` 对齐），UI 开关与菜单动作为占位，行为等价于关闭。
- 验收按计划降级分支：「拼写错误有标记与右键候选，**或记录降级结论**」；本文件即为降级结论记录。

### 6.2 联网后准入流程（B 阶段若重启）

1. A0 批准候选；优先 `zspell`（纯 Rust、无系统库依赖、契合 unsafe 禁令）；`hunspell-rs` 仅在系统库可用性与 FFI 审计通过后考虑。
2. C2 登记：许可证、MSRV、特性集、依赖树（是否引入重复 major 版本）、是否含 unsafe。
3. 联网 `cargo fetch` 锁入 `Cargo.lock`；补最小可运行用例：en_US 词典加载、错词标记、候选建议 API 可达。
4. 再开 gpui-rich 渲染/交互 spike：错词下划线标记、右键候选菜单、语言切换；词典分发口径（随包 en_US / 复用系统）由 A0 拍板。

### 6.3 待 A0 决策项

| 编号 | 事项 |
| --- | --- |
| D-10-01 | M5 v1 是否接受「不接入引擎 + 配置/UI 占位」的降级口径（本 spike 建议：接受）**A0 决议（2026-12-27）：接受降级口径，M5 v1 不接引擎、仅保留配置键与 UI 占位，验收走降级分支。** |
| D-10-02 | 联网后候选优先序：`zspell` 优先（建议）还是 `hunspell-rs` 优先；是否允许引入系统 `libhunspell` 依赖（M5 v1 不做决定，联网后另提） |
| D-10-03 | v1 词典范围：仅 en_US 随包 / 复用系统词典 / 对齐上游 20 语言（M5 v1 不做决定，联网后另提） |

## 7. 待联网核验清单（不得凭记忆写死）

- [ ] `zspell 0.5.5`：许可证、MSRV、公开 API（加载词典/查词/建议）、是否含 `unsafe`、依赖树与版本冲突；
- [ ] `hunspell-rs 0.4.0`：许可证、绑定的 libhunspell SONAME 兼容范围、API 成熟度、unsafe 面；
- [ ] 二者对 `.aff`/`.dic` 词典格式版本的兼容度（上游 hunspell 1.7 词典）；
- [ ] gpui-rich 文本层是否支持错词样式标记与自定义右键菜单（对接 T5.3 文本层结论）。

## 8. 证据位置索引

- 上游：`ct_actions_edit.cc:32,582-606`；`ct_text_view.cc:32,159-160,439-469`；`ct_config.h:120-121`；`ct_config.cc:307-308,642-644`；`ct_menu_actions.cc:305-306`；`ct_menu_ui.cc:293`；`hunspell/`（20 语言词典）。
- 计划：`REIMPLEMENTATION_PLAN.md:127`（候选基线）、`:160`（gspell 不引入）、`:491`（T5.10 验收口径）。
- 本地：根 `Cargo.toml:61-62`（metadata baseline）；`Cargo.lock`（无拼写依赖）；`/usr/share/hunspell/en_US.{aff,dic}`；`libhunspell-1.7.so.0`。
