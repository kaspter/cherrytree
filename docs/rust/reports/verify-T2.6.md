# T2.6 验证记录 — `config.cfg` / `print.cfg` GKeyFile 读写

- 结论：**PASS**（本地单测 + 全量门禁全绿；oracle 1.7.4 互读 exit 0、配置解析无报错；独立 C 复核待 A0 安排）
- 被验分支：`agent/T2.6`（基线 `reimpl @ ac7ad834`，HEAD 见 `git log`）
- 复核方式：当前工作树，`--offline --locked`，`CARGO_NET_OFFLINE=true`；复核日期 2026-12-27
- 复核范围：`crates/ct-storage/src/config.rs`、`crates/ct-storage/src/config_keys.rs`、`crates/ct-storage/src/lib.rs`；未改 ctb/ctd/crypt/multifile、ct-core、ct-format、ct-testkit、fixtures、scripts、status、known-diffs。

## 1. 写域与合规

`git status --short`（提交前）仅：

- `M crates/ct-storage/src/lib.rs`（新增 `pub mod config;` 一行）
- `?? crates/ct-storage/src/config.rs`
- `?? crates/ct-storage/src/config_keys.rs`
- `?? docs/rust/plan/handoff/T2.6.md`、`docs/rust/reports/T2.6.md`、`docs/rust/reports/verify-T2.6.md`

- 生产依赖：无新增；`Cargo.toml`/`Cargo.lock` 零改动（提交后以 `git diff --name-only ac7ad834..HEAD` 复核）。
- `unsafe`：workspace `unsafe_code = "forbid"` 生效；unsafe 守卫扫描全仓无 `unsafe`/`no_mangle`。
- 未引入 glib/gtk/`rust-ini` 等绑定或新三方依赖；`ct-storage` 未反向依赖 ct-core 以外的内部 crate。
- 实现为手写 GKeyFile 兼容解析/序列化（D5：不逐行翻译上游）。

## 2. 必跑验收（offline + locked）

| # | 命令 | exit | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage config --offline --locked` | 0 | **27 passed, 0 failed, 0 ignored** |
| 2 | `cargo test -p ct-storage --offline --locked` | 0 | **78 passed**（基线 51 + T2.6 新增 27）, 0 failed |
| 3 | `bash scripts/check.sh` | 0 | 依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --all --check` OK、`cargo clippy --workspace --all-targets -- -D warnings` OK、`cargo test --workspace` **157 passed** / 0 failed；`[check] all checks passed` |

新增 27 个 `config_*` 用例（3 注册表 + 24 容器/外壳）：

```
config::config_keys::registry_tests::config_registry_entries_are_consistent
config::config_keys::registry_tests::config_registry_literal_key_count
config::config_keys::registry_tests::config_registry_style_key_names_keep_cusor_spelling
config::tests::config_atomic_save_leaves_no_tmp_file
config::tests::config_atomic_save_writes_and_keeps_original_on_failure
config::tests::config_comments_blank_and_unknown_entries_preserved
config::tests::config_duplicate_key_latter_wins
config::tests::config_dynamic_index_keys_roundtrip
config::tests::config_empty_and_comment_only_files_parse
config::tests::config_escaped_separators_roundtrip
config::tests::config_escapes_and_utf8_roundtrip
config::tests::config_illegal_values_rejected_by_typed_getters
config::tests::config_inline_comment_is_value_not_comment
config::tests::config_legacy_aliases_are_retained
config::tests::config_load_missing_file_is_empty
config::tests::config_load_save_roundtrip_on_disk
config::tests::config_map_groups_keep_arbitrary_keys
config::tests::config_oracle_sample_dump
config::tests::config_parse_rejects_structural_errors
config::tests::config_print_cfg_roundtrip_preserves_gtk_entries
config::tests::config_registry_all_keys_roundtrip_non_default
config::tests::config_registry_defaults_parse
config::tests::config_rejects_non_utf8_bytes
config::tests::config_reserialize_is_model_equal
config::tests::config_string_list_escapes_separators_roundtrip
config::tests::config_shells_delegate_to_container
config::tests::config_style_keys_roundtrip_all_sixteen
```

## 3. 键表覆盖证明（规格 §3）

| 类别 | 规格数量 | 注册表/测试覆盖 | 证据 |
| --- | --- | --- | --- |
| 字面量固定键 | 172 | `FIXED_KEYS` 172 条（10 组：state 31 / tree 12 / editor 65〔含 1 个 R-2 条件编译键〕/ codebox 9 / table 4 / fonts 5 / colors 19 / misc 23 / proxy 3 / codexec_term 1）；`config_registry_literal_key_count` 断言 172、`CONDITIONAL_KEYS` 1 条且被 `FIXED_KEYS` 引用 | `config_keys.rs`；`config_registry_all_keys_roundtrip_non_default`、`config_registry_defaults_parse` |
| 用户样式键 | 16 | 2 样式 × 8 后缀，`style_1..2_text_fg/_text_bg/_sel_fg/_sel_bg/_cusor/_curr_line_bg/_linenum_fg/_linenum_bg`；`cusor` 拼写逐字保留 | `config_style_keys_roundtrip_all_sixteen`、`config_registry_style_key_names_keep_cusor_spelling` |
| 动态索引模式 | 8 | `doc_/visit_/expcol_/nodep_/curs_/vscr_/search_/replace_`，0..9 roundtrip | `config_dynamic_index_keys_roundtrip` |
| 自由映射组 | 3 | `keyboard`/`codexec_type`/`codexec_ext`，任意键名（空格/`-`/`.`）保留 | `config_map_groups_keep_arbitrary_keys` |
| 历史别名 | 17 | state 4 + tree 13，读入保留不丢 | `config_legacy_aliases_are_retained` |
| 未持久化成员 | — | §3.15 成员未新增键（字体重置标志、fallback 字体族等） | 代码审查：注册表无对应键 |

键名与上游 `ct_config.cc` 写出/读入键表逐字对齐；默认值取自 `ct_config.h`/`ct_const.h`（Linux 口径）。

## 4. 规格/实现对照抽查

| 检查项 | 规格 | 实现位置 | 实测 |
| --- | --- | --- | --- |
| 布尔口径 | §2.4/§5：`true/1/false/0`；非法值 pygtk2 `True` → 真，否则回退默认 | `get_bool_or` | `True` → true；`notabool`/`yes` → 默认；raw 可经 `get_raw` 保留 |
| 整数口径 | §2.4：strtol 十进制，前导符号/尾随空白容忍；非数字/越界 `InvalidValue` | `parse_int` | `abc`/空串/`99999999999999999999999` → `InvalidValue` |
| Double 口径 | §2.4：`g_ascii_strtod`；空值/尾随非法字符报错 | `parse_double` | `xyz` → `InvalidValue` |
| 未知转义/裸反斜杠 | §2.6：`InvalidValue`，不静默 | `decode_value` | `\x`、行尾 `\` → `InvalidValue` |
| 未知键/组/注释/顺序 | §2.7：全部保留 | `KeyValueConfig` 模型 | `config_comments_blank_and_unknown_entries_preserved`、`config_reserialize_is_model_equal` |
| 重复键 | §2.2：后者覆盖，序列化不重复 | 解析 upsert 路径 | `config_duplicate_key_latter_wins`（1 个键） |
| 原子保存 | §6.5：同目录 tmp → flush/fsync → rename；失败清理、原文件不变；父目录缺失 `InvalidSavePath` | `save_atomic` | `config_atomic_save_writes_and_keeps_original_on_failure`、`config_atomic_save_leaves_no_tmp_file` |
| 缺文件 | §5：`load` 返回空模型 | `load` | `config_load_missing_file_is_empty` |
| 非 UTF-8 | §5：报 `Parse`，不静默修复 | `parse_bytes` | `config_rejects_non_utf8_bytes` |
| print.cfg | §4：容器级往返，不做 GTK 解释 | `PrintConfigFile` | `config_print_cfg_roundtrip_preserves_gtk_entries` |
| string-list | §2.6/§6.3：list 写出转义分隔符；读回尊重值内转义分隔符 | `set_string_list`/`get_string_list`、`split_encoded_list` | `config_string_list_escapes_separators_roundtrip`：元素 `a;b`/`c,d` 写出 `a\;b`/`c\,d`，同模型回读原样（磁盘重载残余见 附-1） |
| 配置定位 | §1/§6.6：不读环境变量、不拼主目录 | 全模块仅显式路径入参 | 代码审查：无 `std::env` HOME/XDG 读取、无进程/时间副作用 |

## 5. Oracle 互读证据（规格 §7）

### 5.1 环境

- Oracle 二进制：`out/oracle-src/build/cherrytree`，由 `bash scripts/oracle/build.sh` 构建（上游 `1d4923ea`，v1.7.4）；运行期 GTK 3.24.33、**GLib 2.72.4**、GtkSourceView 4.8.3、SQLite 3.37.2（与规格 §0/R-8 探针基线版本一致）。
- 样本生成：`CT_ORACLE_SAMPLE_DIR=/tmp/ct-oracle-sample cargo test -p ct-storage config_oracle_sample_dump`，由 Rust `ConfigFile`/`PrintConfigFile` 序列化产出 `config.cfg`（171 活动固定键 + 16 样式键；R-2 条件编译键不写入；含中文路径/分号样式值）与 `print.cfg`（Page Setup + Print Settings 两组）。
- 配置目录定位实测：上游 `get_cherrytree_configdir()` = `Glib::get_user_config_dir()/cherrytree`；实测 `XDG_CONFIG_HOME` 生效，`HOME` 单独覆盖不重定位（环境预置 `XDG_CONFIG_HOME=/home/user/.config`）。

### 5.2 命令与输出

样本拷贝到临时配置目录：

```bash
rm -rf /tmp/ct-oracle-smoke && mkdir -p /tmp/ct-oracle-smoke/.config/cherrytree
cp /tmp/ct-oracle-sample/config.cfg /tmp/ct-oracle-sample/print.cfg /tmp/ct-oracle-smoke/.config/cherrytree/
```

**冒烟 1：版本启动**

```bash
XDG_CONFIG_HOME=/tmp/ct-oracle-smoke/.config HOME=/tmp/ct-oracle-smoke \
  bash scripts/oracle/cherrytree.sh --version
```

exit 0，日志（`/tmp/ct-oracle-smoke/version.log`）：

```
[debug] GTK 3.24.33, GLib 2.72.4, GtkSourceView 4.8.3, Pango 1.50.6, Cairo 1.16.0, SQLite 3.37.2, libxml2 20913 (runtime versions)
[warning] AT-SPI: Error retrieving accessibility bus address: org.freedesktop.DBus.Error.ServiceUnknown ...
[debug] /tmp/ct-oracle-smoke/.config/cherrytree/config.cfg parsed
[debug] currDesktop ->
CherryTree 1.7.4
```

**冒烟 2：HTML 导出（带 fixture 打开文档）**

```bash
XDG_CONFIG_HOME=/tmp/ct-oracle-smoke/.config HOME=/tmp/ct-oracle-smoke \
  bash scripts/oracle/cherrytree.sh --export_to_html_dir /tmp/ct-oracle-html \
  crates/ct-testkit/fixtures/test_документ.ctb
```

exit 0，日志（`/tmp/ct-oracle-smoke/export.log`）：

```
[debug] /tmp/ct-oracle-smoke/.config/cherrytree/config.cfg parsed
[debug] export arguments are detected
[debug] file to export: /tmp/ct-t26/crates/ct-testkit/fixtures/test_документ.ctb
[debug] autosave on 1 min
[debug] html export to: /tmp/ct-oracle-html
[debug] overwrite: false single_file: false
[error] !! system(dvipng --version > /dev/null) returned 32512   # 环境缺 dvipng，LaTeX 图片节点相关，与配置读取无关
[debug] export is done, closing app
```

HTML 产物已生成于 `/tmp/ct-oracle-html/test_документ.ctb_HTML/`。

### 5.3 判据核对

| 判据（§7.3） | 实测 |
| --- | --- |
| 无 `cannot be interpreted` / `KeyFileError` / `invalid value` / parse 错误 | 两份日志均无上述条目（grep 无命中） |
| 配置加载为 `config.cfg parsed`（非 `missing`） | 已观测到 `config.cfg parsed` |
| 退出码 0 | 两个命令 exit 0 |
| 导出产物正常生成 | HTML 目录与页面文件存在 |
| `print.cfg` 容器级往返 | Rust 单测往返通过；Oracle 侧 print.cfg 在 PDF 导出链路加载，HTML 冒烟未触达（见 R-7） |

## 6. 替代证据（§7.4）

- 上游源码对照：注册表 172 + 16 键与 `ct_config.cc` 写出（L201–475）/读入（L478–841）逐键对齐；bool 兼容规则对照 `ct_config.cc:138–159`。
- GLib 行为对照：解析/转义规则对照 GLib 2.72.4 `gkeyfile.c`（`g_key_file_parse_value_as_string` / `g_key_file_parse_string_as_value` / 名称合法性 / bool/int/double 解析），与规格附录 A 探针结论一致。
- 单元 roundtrip：Rust 解析 Rust 写出文件模型深比较相等；未知键/注释/顺序保留（§8 #6/#13）。

## 7. 残余风险处置（R-1..R-8）

| 编号 | 风险 | 处置/状态 |
| --- | --- | --- |
| R-1 | 上游重写配置时丢弃注释；本实现保留注释为增强 | 已接受（语义等价）；序列化回写注释；如未来需字节比对再由 A0 决策登记 known-diffs |
| R-2 | `enable_md_formatting` 条件编译键 | 上游读/写均包在 `#ifdef MD_AUTO_REPLACEMENT`（`ct_config.cc:332–334/669–671`、`ct_config.h:149–151`）；本地 oracle 构建未定义该宏（build tree 无 `MD_AUTO`）。Rust 侧登记在 `CONDITIONAL_KEYS`，默认不进活动 dump/样本序列化；目标构建启用后将该键提升为活动键并补访问器 |
| R-3 | 平台默认差异（标题栏/对象点击/链接命令/vte shell） | 规格与注册表仅列 Linux 口径；其他平台留后续（D2/D3） |
| R-4 | CLI 无配置 dump，GUI 行为键 headless 不可逐项断言生效 | 已记录；当前以源码对照 + GLib 对照 + roundtrip + oracle 冒烟作为证据；T4.1 接入 UI 后补行为级冒烟 |
| R-5 | `colours_user` 用 `:` 分隔，非 GKeyFile 列表 | 按字符串原样保留；拆分语义对齐上游 `str::split`（空段跳过），归消费层；含 `:` 样例在注册表默认/单测覆盖 |
| R-6 | 非 UTF-8 读侧收紧于上游（上游 `g_utf8_make_valid` 兜底） | 已接受：报 `Parse`；如需编码恢复另立任务 |
| R-7 | `print.cfg` GTK 键集合随版本变化；T2.6 不固化类型表 | 容器级往返已覆盖；GTK 类型化访问器推迟 T5.x；Oracle 侧 PDF 加载路径未在本次 HTML 冒烟触达 |
| R-8 | 本机探针 GLib 版本与 oracle 运行期版本差异 | 实测 oracle 运行期 GLib 2.72.4，与探针基线一致；无版本差异告警 |
| 附-1 | string-list 磁盘重载：解析路径先全局反转义，转义分隔符 `\;` 被还原为 `;`；从磁盘重载后，list 元素内的分隔符不做元素级保留（`set_string_list` 写入与同模型回读路径完整保留）；list 条目经 `get_raw` 暴露的是转义后的拼接串，解码元素请走 `get_string_list` | 低风险：`config.cfg` 无 GKeyFile string-list 消费键（§3 注），list 访问器为后续预留；若 T4.x 出现 list 消费键，需把解析改为先按未转义 `;` 切分、再逐元素反转义 |

## 8. 给 C 的独立审查要点（规格 §10）

1. 依赖与边界：无 glib/gtk/`rust-ini` 新依赖；未改 fixtures/门禁/其他 crate；无 `unsafe`；无反向内部依赖。
2. 格式等价：解析/转义/反转义与 GLib 2.72.4 一致；bool 仅 `true/1/false/0` + pygtk2 `True`；int/double 口径对齐 §5；未知转义上抛不静默。
3. 键表完整性：172（含 1 个 R-2 条件编译键 `CONDITIONAL_KEYS`，默认不活动）+ 16 样式 + 8 模式 + 3 组 + 17 别名无遗漏；`cusor` 拼写未被改正；§3.15 未持久化成员未新增键。
4. 保留语义：未知键/未知组/注释/顺序在解析—写回后不丢；类型化访问器不删除未引用键。
5. 原子保存：tmp 同目录、flush/sync、rename；失败清理、原文件不变；无半截文件；父目录缺失 `InvalidSavePath`。
6. 错误口径：`ConfigError: Send + Sync + 'static`；无 `unwrap/expect` 越界；缺键回默认；非法值走 `InvalidValue`。
7. 配置定位：模块不读环境变量、不拼主目录；路径全由调用方传入。
8. print.cfg：容器级往返，未擅自实现 GTK 打印解析；未知打印键保留。
9. 互读证据：oracle 冒烟命令可复现；替代证据与残余风险已登记。

## 9. 未决项

无阻塞。待 A0 安排 C 独立审查；`status.json` 由 A0 更新，本任务未改动。
