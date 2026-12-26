# T1.4 独立复核（C2，干净 worktree 对抗验证）

- 结论：**PASS**（首轮 `132d8b37` 与复审 `4e1d7305` 两轮 AV 均 PASS，无 Blocker/Major）
- 被验分支：`agent/T1.4`
- **最终代码提交：`4e1d7305df272dba2717b8547b4799bb37975500`**（`test(T1.4): tighten token mapping assertions and document token table tolerance`；第二轮 AV 以此提交为准，详见 §11）
- 首轮提交：`132d8b377ae846eb4fd0d0c02a05d016bdbb072e`（`feat(T1.4): implement ct-format storage markup parser and renderer`）；首轮结论不变，全部证据保留于 §1–§10。
- 基线提交：`5dedcc6d347be70cb0d99c529709e76431e95d72`（`chore(T1.4): mark T1.4 in_progress`，仅改 `docs/rust/plan/status.json` 与任务卡，未含业务代码）
- 复核方式：独立干净 clone（不复用主工作树产物、不复用 B1 测试代码做真值提取），全新 `CARGO_TARGET_DIR`，全命令 `--offline --locked`（`CARGO_NET_OFFLINE=true`）。
- 干净 clone 位置：`/tmp/av-t14`；独立 target：`/tmp/av-t14-target`。复审 detached 到 `4e1d7305`，`git status --porcelain` 为空；复核结束后 clone 内临时探针文件已删除。
- 复核日期：2026-12-27。

## 1. 环境与命令

| 项 | 值 |
| --- | --- |
| OS | Linux（云主机 vm） |
| Rust / cargo | `$HOME/.cargo/bin`，`--offline --locked` |
| 克隆命令 | `git clone --no-hardlinks <主仓库> /tmp/av-t14 && git checkout --detach 4e1d7305df272dba2717b8547b4799bb37975500`（首轮 detached 于 `132d8b37`） |
| HEAD 校验 | 复审 `git rev-parse HEAD` = `4e1d7305df272dba2717b8547b4799bb37975500`；`git status --porcelain` 为空 |
| 依赖提交存在性 | `5dedcc6d` 存在，状态 in_progress，无业务改动 |

## 2. 写域 / 依赖 / 安全复核

### 2.1 diff 范围（`git diff --name-only 5dedcc6d..132d8b37`）

```
Cargo.lock
crates/ct-format/Cargo.toml
crates/ct-format/src/error.rs
crates/ct-format/src/lib.rs
crates/ct-format/src/link.rs
crates/ct-format/src/markup.rs
crates/ct-format/src/token.rs
crates/ct-format/tests/fixture_roundtrip.rs
crates/ct-format/tests/token_table.rs
docs/rust/plan/tasks/T1.4.md
docs/rust/spec/richtext-markup.md
```

- 写域判定：**合规**。改动仅落在 `crates/ct-format/**`、根 `Cargo.lock`、规格与任务卡；未触碰 `ct-core`、`ct-storage`、`ct-testkit`、门禁脚本、fixtures、`ct-import`/`ct-export` 等其他 crate。根 `Cargo.toml` 在基线已登记 `ct-format` 为 workspace member，故本次 diff 未改动根清单（属允许范围）。
- `Cargo.lock` diff 仅为 `ct-format` 包补充 4 条依赖条目，未引入新的外部 crate 版本。

### 2.2 依赖边界（`cargo tree -p ct-format --offline`）

```
ct-format v0.1.0
├── base64 v0.23.1
├── ct-core v0.1.0 (path, ../ct-core)
│   ├── bitflags v2.13.2
│   └── thiserror v2.0.24 (→ thiserror-impl/proc-macro2/quote/syn/unicode-ident)
├── quick-xml v0.43.0 (→ memchr v2.8.4)
└── thiserror v2.0.24
```

- 直接依赖：`ct-core`（path）、`quick-xml =0.43.0`、`base64 =0.23.1`、`thiserror =2.0.24`，与任务卡 §禁止/边界批准 baseline 完全一致；`bitflags`/`memchr`/`proc-macro2`/`quote`/`syn`/`unicode-ident` 为传递依赖，未越界。
- 无网络、文件系统、进程、IO 调用（`grep -rnE "std::fs|std::net|std::process|File::|Command::|reqwest|std::io" crates/ct-format/src` 无命中）。

### 2.3 unsafe / panic 扫描

- `unsafe`：`src` 内仅见 `#![forbid(unsafe_code)]`（`lib.rs:12`）；两个集成测试文件顶部各有 `#![forbid(unsafe_code)]`。无 `unsafe` 块。
- `src` 生产代码无 `unwrap`/`expect`/`panic!`/`todo!`/`unreachable!`：
  - `markup.rs:233` `strip_prefix('+').unwrap_or(raw)` 有回退值，非解包；
  - `link.rs:63` `split(' ').next().unwrap_or("")` 有回退值；
  - `markup.rs:409` 的 `.expect` 位于 `#[cfg(test)] mod tests` 内，非生产路径。
- 测试代码中的 `expect`/`panic!`/`unreachable!` 不属生产 panic 路径，门禁 unsafe 守卫与 clippy `-D warnings` 均通过（见 §3.1）。

## 3. 必跑验收结果

| # | 命令 | exit 码 | 结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-format --offline --locked` | 0 | 单测 18 passed / 0 failed；集成 `fixture_roundtrip` 4 passed；`token_table` 5 passed；doc-tests 0。共 **27 passed, 0 failed** |
| 2 | `bash scripts/check.sh` | 0 | `[check] all checks passed`；依赖守卫 OK、unsafe 守卫 OK、`cargo fmt --check` OK、`cargo clippy -D warnings` OK、`cargo test --workspace` 全绿 |
| 3 | `cargo test -p ct-storage ctd_read --offline --locked` | 0 | **11 passed / 0 failed**（8 filtered），T1.3 无回归 |
| 4 | `cargo run -q -p ct-testkit --offline --locked -- compare --fixture test_документ.ctd` | 0 | `exact=true`，`difference_count=0`，`differences=[]` |
| 5 | 同上 `test_pdf_unicode_link.ctd` | 0 | `exact=true`，`difference_count=0` |
| 6 | 同上 `MULTI_NODE_TEST_FIXTURE.ctd` | 0 | `exact=true`，`difference_count=0` |

workspace 全量测试（独立 `cargo test --workspace --offline --locked`）：`ct-core` 35、`ct-format` 18、`ct-storage` 19、`ct-testkit` 9 单测，全部 0 failed（其余 crate 0 测试）。

## 4. 独立真值复核（Python 标准库 + 独立 Rust 探针，不复用 B1 代码）

### 4.1 方法

- Python 侧：`xml.etree.ElementTree` 独立解析三份 ctd，按规格 §1.3/§5.1 语义跳过 `codebox`/`table`/`encoded_png`/`row`/`cell`/`grid`/`image`/嵌套 `node` 子树，逐节点收集 `rich_text` 文本流、字符数、UTF-8 字节数、`link` 原始串；link 分类在 Python 内按规格 §7 自行实现（标准库 `base64`），不复用 Rust 实现。
- Rust 侧：临时探针 `crates/ct-format/examples/av_probe.rs`（验完已删），自带独立 quick-xml 遍历提取节点子树，调用 `parse_node_markup`/`render_node_markup`，逐节点比对 `plain_text()`、字符/字节数、parse→render→parse 的 IR 相等性、render 稳定性、`anchors` 数量与 link 分类。两侧按 `unique_id` 对齐后逐项断言。

### 4.2 复核数字（与规格 §8 矩阵交叉核对）

| Fixture | 节点数 | 总字符 | 总字节 | rich_text 槽数（规格 §8.1） | 空槽（规格 §8.1） | link 数 | link 分类（Python 真值 = Rust 实测） |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| test_документ.ctd | 10 | 467 | 485 | 68（规格 68 ✓） | 7（规格 7 ✓） | 5 | Webs 1 / Node 2 / Fold 1 / File 1 |
| test_pdf_unicode_link.ctd | 1 | 87 | 93 | 7（规格 7 ✓） | 0（规格 0 ✓） | 4 | File 3 / Fold 1 |
| MULTI_NODE_TEST_FIXTURE.ctd | 46 | 31256 | 31260 | 47（规格 47 ✓） | 0（规格 0 ✓） | 3 | File 3 |

- 逐节点对齐：57 个节点全部 `plain_match=true`、`ir_roundtrip=true`、`render_stable=true`、`anchors=0`；字符数、字节数、name、link 分类与 payload 与 Python 真值逐一相等。
- 关键节点文本（与规格 §8.2 逐字一致）：
  - node2（`unique_id=2`）：36 槽，86 字符 / 86 字节，`ciao rich\nfore\nback\nbold\nitalic\nunder\nstrike\nh1\nh2\nh3\nh4\nh5\nh6\nsmall\nasuper\nasub\nmono\n` ✓
  - node5（`unique_id=5`）：25 槽，201 字符 / 209 字节，`anchored widgets:\n\ncodebox:\n\n\nanchor:\n\n\ntable:\n \n\nimage:\n\n\nembedded file:\n\n\nlatex equation:\n\n\nlink to web ansa.it\nlink to node ‘d’\nlink to node ‘e’ + anchor\nlink to folder /etc\nlink to file /etc/fstab\n` ✓
  - MULTI node2：37 字符 / 37 字节，`only A\n\nCode box:\n\n\nTable:\n\n\nImage:\n\n` ✓；node45 21/21；node46 47/51 ✓
- link payload 实测：
  - 文档：`Webs("http://www.ansa.it")`、`Node(4, None)`、`Node(5, "йцукенгшщз")`、`Fold(b"/etc")`、`File(b"/etc/fstab")` ✓
  - PDF：`File("D:\\foo\\bar (résumé).txt")`、`File("C:\\foo\\bar (résumé).txt")`、`File("C:\\foo\\a#b&c'd%.txt")`、`Fold("relative\\résumé.txt")` ✓
  - MULTI：`File("D:\\foo\\bar (test).txt")`、`File("D:\\foo\\bar (résumé).txt")`、`File("C:\\foo\\bar (résumé).txt")` ✓

### 4.3 上游 token 顺序抽查（`git show origin/master:src/ct/ct_const.h`）

- 上游 `TAG_PROPERTIES`（ct_const.h:238–250）顺序：`weight, foreground, background, style, underline, strikethrough, scale, invisible, family, justification, link, indent`，与 `ct_format::TAG_PROPERTIES`（`token.rs:12-25`）**逐字节一致**。
- 上游取值常量：`heavy`/`italic`/`monospace`/`single`/`small`/`true`/`h1..h6`/`sup`/`sub`/`left`/`center`/`right`/`fill`；`token_table()`（`token.rs:49-100`）枚举覆盖与之一致，自由型 `foreground`/`background`/`indent`/`link` 的 `values` 为空。
- 上游 link 声明顺序为 `webs/file/fold/node`（ct_const.h:42–45）；实现 `LINK_TYPES = ["webs","node","fold","file"]`（`token.rs:29`），与任务卡 API 顺序一致，规格 §9.3 已记录该清单顺序差异（仅作清单，判定按前缀精确匹配）。
- 上游 `ct_misc_utils.cc:367-405`：webs 取第二段 token 并剥离 `<0x20` 控制字符；file/fold base64；node `stol` 解析 id、anchor 取第二空格之后完整串——与 `link.rs` 实现口径一致（实现对缺负载/非法 id/解码失败做了更严格的 `Unknown` 兜底，上游 `stol`/`link_vec[1]` 会越界或抛异常，见 §7.4/§9.4 边界）。

## 5. 规格-实现对照抽查

| # | 规格条款（richtext-markup.md v1.0） | 预期 | 实现位置 | 实测 | 结论 |
| --- | --- | --- | --- | --- | --- |
| 1 | §7.2 webs：只取前缀后第二段 token，剥 `<0x20` 控制字符，空→Unknown | `webs http://x/\n\t` → `Webs("http://x/")`；`webs ` 空负载 → `Unknown` | `link.rs:61-70` | 探针/单测通过；`0x7F` 及以上保留 | PASS |
| 2 | §7.2 file/fold：先剥 ASCII 空白，再严格标准 base64，非法/空→Unknown | URL-safe `-`/`_`、缺 `=`、非法串 → `Unknown`；空白可剥离 | `link.rs:85-100` | 探针 `av15` 通过；`STANDARD` 引擎严格解码，不补 padding、不做 URL-safe 兼容 | PASS |
| 3 | §7.2 node：有符号十进制 id，anchor 取第二空格之后完整串可含空格；非法/溢出→Unknown | `node 5 a b` → `Node(5,"a b")`；`node 99999999999999999999` → `Unknown` | `link.rs:71-84` | 探针 `av13` 通过；负 id 接受 | PASS |
| 4 | §1.3 未知元素透明包装；codebox/table/encoded_png/嵌套 node 子树整体跳过 | 未知 wrapper 内 rich_text 收集；跳过元素内部 rich_text 丢弃 | `markup.rs:23-32`（SKIP_NAMES）、`markup.rs:91-96` | 单测 `non_rich_text_subtrees_are_skipped_even_with_inner_rich_text`、探针 `av08`/`av16` 通过 | PASS |
| 5 | §6.1 空内容 render 为 `<?xml version="1.0" encoding="UTF-8"?>\n<node></node>` | 空 `NodeContent` 渲染该字串 | `markup.rs:163-171` | 单测 `parses_plain_text_and_empty_content` 通过 | PASS |
| 6 | §6.4 属性转义 `& < > "` + `\n \r \t` 数字引用；文本只转义 `& < >` | 属性 `"`→`&quot;`、`\n`→`&#10;`、`\r`→`&#13;`、`\t`→`&#9;` | `markup.rs:372-401` | 探针 `av17` 往返通过；文本中 tab/换行原样保留 | PASS |
| 7 | §6.3 justification 每槽重复写出（含 `Some(Left)`） | 块内每个 span 槽都带 `justification="<j>"` | `markup.rs:351-353`、`markup.rs:167` | 单测 `render_emits_attributes_in_property_order_and_escapes` 含 `justification="left"` 通过 | PASS |
| 8 | §5.5 同一 block 内相邻同样式 span 合并；跨 block 不合并 | 相邻同风格 span 文本拼接 | `markup.rs:307-319` | 单测 `adjacent_equal_style_spans_are_merged_within_block`、探针 `av18` 通过（降级为 None 的多槽合并为一个默认 span） | PASS |
| 9 | §5.1.2 空槽跳过，其 justification 不传播 | 空槽 `justification="left"` 不产生 Block、不赋块对齐 | `markup.rs:279-281`、`markup.rs:283-285` | 探针 `av19`：空槽后块 `justification=None` | PASS |
| 10 | §5.6 XML 语法错误返回 `Err` 不 panic | 未闭合/错配/非法实体 → `FormatError::Xml` | `markup.rs:75,107,124,129,141`；`error.rs:7-13` | 单测 `malformed_xml_errors_instead_of_panicking`、探针 `av01/02/03` 通过 | PASS |
| 11 | §5.4 indent：可选 `+` 非负十进制 u32；负/溢出/非法→None | `+2`→Some(2)；`-1`/`abc`/`99999999999999999999`→None | `markup.rs:232-236` | 单测 `indent_boundaries`、探针 `av18` 通过 | PASS |
| 12 | §5.4 strikethrough/invisible：`true`/`1` 大小写不敏感→真；invisible 另接受 `h1..h6`；其他→false | `TRUE`/`True`/`1` 真；`h7`/`small`/`2`/`false` 假 | `markup.rs:220-228` | 单测 `strikethrough_and_invisible_truthy_values` 通过 | PASS |
| 13 | §5.1.3 槽文本按 `\n` inclusive 拆分，换行留在片段末尾 | `a\nb` 拆两段，片段尾 `\n` 关闭块 | `markup.rs:282-290` | 探针 `av20`：`a\nbc\nd`、3 个块 通过 | PASS |
| 14 | §5.3 块内首个显式合法 justification 胜出，后续不覆盖；跨块重置 | 同块后出现的 `center` 不覆盖先到的 `right`；新块 `None` | `markup.rs:283-285`、`markup.rs:293-303` | 单测 `justification_first_explicit_value_wins_per_block_and_resets_across_blocks` 通过 | PASS |
| 15 | §2.1 属性顺序：渲染严格按 `TAG_PROPERTIES` 顺序，仅写非缺省项 | 渲染属性顺序 = weight/foreground/background/style/underline/strikethrough/scale/invisible/family/justification/link/indent | `markup.rs:323-359` | 单测渲染顺序断言通过；与上游 unordered_map 落盘顺序不同（规格 §9.3 已记录，解析侧顺序不敏感） | PASS |
| 16 | §7.5 `SpanStyle.link` 保留原始串；渲染不做结构化重编码/补 `http://` | render 直接写出原始 link 串；Unknown 原样回写 | `markup.rs:354-356`、`link.rs:124` | 探针 `av17` 往返通过；`to_raw` 不对 Unknown 重编码 | PASS |
| 17 | §1.1 接受四种包装形态：node.txt 文档 / `<node>` / `<root><slot>` / 裸 rich_text 片段 | 均可解析 | `markup.rs:77-97` | 探针 `av05`（裸多片段）、`av10`（空）、`av_probe2`（root/slot）通过 | PASS |
| 18 | §5.4 未知属性名忽略；未知取值宽容降级，合法 token 语义不降级 | `unknown_prop`、`weight=light`、`scale=h7` 等不报错 | `markup.rs:238-271` | 单测 `unknown_property_and_value_are_tolerated` 通过 | PASS |

## 6. 对抗性补充用例（AV 自拟，临时测试，验完已删）

临时文件 `crates/ct-format/tests/av_adversarial.rs`（20 例），全部 exit 0、0 panic、0 失败：

| # | 对抗用例 | 输入要点 | 期望/实测 | 结论 |
| --- | --- | --- | --- | --- |
| av01 | 未闭合标签 | `<node><rich_text>unclosed` | `Err`（不 panic） | PASS |
| av02 | 错配标签 | `<node><rich_text>a</bogus></node>` | `Err` | PASS |
| av03 | 非法命名实体 | `<rich_text>&bogus;</rich_text>` | `Err` | PASS |
| av04 | 自闭合槽 / 空槽 / 空节点 | `<rich_text/>`、`<rich_text></rich_text>`、`<node></node>` | 空槽跳过；空内容 blocks 为空；空渲染字串符合 §6.1 | PASS |
| av05 | 多顶层 rich_text 片段（无包装） | `<rich_text>a</rich_text><rich_text>b</rich_text>` | 解析为纯文本 `ab`，往返 IR/字串稳定 | PASS |
| av06 | CDATA 内含 `< > &` | `<![CDATA[a < b > c & d]]>` | 文本保真；render 后实体转义往返一致 | PASS |
| av07 | 超长文本 1 MB | 1,000,000 字符单槽 | 不 panic；plain_text 长度保持；往返 IR/字串相等 | PASS |
| av08 | 深层未知包装 200 层 | 200 层 `<wrapper>` 内 rich_text | 内层文本被收集，不溢出栈 | PASS |
| av09 | 重复属性 | `link="a" link="b"` | XML 重复属性属 ill-formed，返回 `Err`（规格 §5.6 口径），不 panic | PASS |
| av10 | 空文档（零字节） | `""` | `Ok`，空 content，不 panic | PASS |
| av11 | 前导 BOM（U+FEFF） | `\u{feff}<node>...` | BOM 不泄漏进 plain_text（quick-xml 剥离） | PASS |
| av12 | 数值实体越界 | `&#9999999999;` | `Err`（ill-formed character reference），不 panic | PASS |
| av13 | node id 溢出 / 非法 | `node 99999999999999999999`、`node -abc` | `Unknown(raw)` | PASS |
| av14 | webs 控制字符 / 空负载 | `webs http://x/\n\t`、`webs \n`、`webs` | 控制字符剥离；空负载 `Unknown` | PASS |
| av15 | file base64 严格性 | URL-safe `-`/`_`、缺 padding、非法串；空白夹带 | 非标准/缺 padding → `Unknown`；空白先剥离后解码成功 | PASS |
| av16 | 嵌套 node 子树 | 外层 rich_text 后跟内嵌 `<node><rich_text>hidden` | 内嵌子树跳过，plain 仅 `outer` | PASS |
| av17 | 属性实体往返 | `link="node 5 a&quot;b&amp;c"`、`foreground="#a&lt;b"` | 转义往返后 IR 相等，原始 `"`/`&`/`<` 保留 | PASS |
| av18 | indent 边界 | `+2` / `-1` / `abc` / u32 溢出 | `[Some(2), None]`（降级默认槽按 §5.5 合并） | PASS |
| av19 | 空槽 justification 不传播 | 空槽 `justification="left"` 后接纯文本槽 | 块 `justification=None`，文本 `after` | PASS |
| av20 | 换行断块 | `a\nb` + `c\n` + `d` | plain `a\nbc\nd`，3 个块 | PASS |

补充探针 `av_probe2.rs` 另确认：root/slot 包装可解析；裸纯文本（无 XML 标签）解析为空 content 不 panic；文本内 tab 原样保留。

## 7. Findings

### Blocker
无。

### Major
无。

### Minor
1. **B1 交付文档 / 状态未随提交落盘（流程项，不影响代码正确性）**：任务卡 §27 交付物含 `docs/rust/plan/handoff/T1.4.md` 与 `docs/rust/reports/T1.4.md`。提交 `4e1d7305` 的 committed tree 中两份均不存在（`git ls-files` 无记录）；主工作树现有这两份的未跟踪副本（B1 待提交），`docs/rust/plan/status.json` 仍为 `state=in_progress`、`au_spent=0`、`last_check=null`（基线提交 5dedcc6d 即该状态）。对比 T1.1/T1.2/T1.3 均已有已落盘的 handoff + 自审报告。属 A0 合并落盘动作范畴，非代码 Blocker/Major；建议合并时随本任务把两份文档与 status（done、AU、last_check）一并提交。位置：`docs/rust/plan/handoff/T1.4.md`、`docs/rust/reports/T1.4.md`、`docs/rust/plan/status.json`。
2. **~~token_table 中 `invisible` 的 `values` 列入 `h1..h6`（文档口径备注）~~ —— 已由 `4e1d7305` 闭环**：规格 §2.2 枚举表中 invisible 合法 token 为 `true`，`h1..h6` 仅为解析侧额外接受值。`4e1d7305` 在 `token.rs` 的 `TokenDef` 文档注释中明确标注「`values` 为上游规范枚举 token；解析侧额外容忍 `1` 与大小写不敏感 `true`，`invisible` 另接受 `h1..h6`；表外 token 并非非法，宽松降级到缺省」，消除了口径歧义；无运行时行为变更。
3. **~~B1 自审夹具统计把锚定对象上的 link 也计入 rich_text 链接列表~~ —— 已由 `4e1d7305` 闭环**：`tests/fixture_roundtrip.rs` 的 `link_values` 遍历所有 Start 元素，把 `encoded_png` 上携带的第二条 `webs http://www.ansa.it` 也算入（文档 fixture 实测 rich_text 槽 link 5 条，B1 断言列表 6 条）。`4e1d7305` 在该函数注释中明确说明：收集范围覆盖整个节点子树（含 `encoded_png` 锚定对象），第六条 webs 来自锚定元素而非 `<rich_text>` 槽，属有意行为、非解析缺陷。实现侧 `parse_span_style` 只消费 rich_text 属性，锚定对象 link 不进入 `SpanStyle`，符合规格 §1.3。

## 8. 残余风险与边界

- **core 型号冻结导致的信息损失（规格 §9.1，已知）**：`invisible` 为 bool，上游 `invisible="h1".."h6"` 携带的折叠标题层级在往返中丢失，render 固定写 `invisible="true"`；`underline` bool 仅承载 `single`。归后续 core 型号升级，不属 T1.4。
- **link 回写不补 `http://`（规格 §7.4）**：`to_raw` 不像上游 `get_link_property_from_entry` 那样给裸域名前置 `http://`；补全属 UI/导入层。
- **编码与损坏容错（规格 §9.4）**：解析器输入为 `&str`，非 UTF-8 拒绝由存储层（T1.3/T1.2）负责；损坏 XML 的容错恢复、超长文本/槽数资源上限、悬空 node_id 校验不在本任务范围。
- **锚定对象与 offset**：`parse_node_markup` 固定输出 `anchors: vec![]`；锚点对象解析、offset 归一化归 T1.3/T1.7；`.ctb` SQLite 读写归 T1.2/T2.1。本次仅抽样确认 `test_документ.ctb` rich 节点（2/4/5）`node.txt` 为 `<?xml...?><node><rich_text...` 形态，纯文本节点为裸文本，与规格 §8.3 一致。
- **导入语法**：Markdown/HTML/纯文本及其他 12 类导入器 token 仅归档于规格 §4，实现归 T3.5。
- **上游行为差异（规格 §9.3 已记录）**：属性落盘顺序上游由 unordered_map 哈希迭代决定，本实现规范化渲染固定按 `TAG_PROPERTIES` 顺序；`LINK_TYPES` 数组顺序与上游声明顺序不同；strikethrough 额外接受大小写不敏感的 `1`（上游 GUI 仅识别精确 `true`）。

## 9. 复现步骤

```bash
export PATH="$HOME/.cargo/bin:$PATH"
rm -rf /tmp/av-t14 /tmp/av-t14-target
git clone --no-hardlinks /home/user/Doubao/chats/38461984709403650/cherrytree /tmp/av-t14
cd /tmp/av-t14
git checkout --detach 4e1d7305df272dba2717b8547b4799bb37975500   # 首轮为 132d8b377ae846eb4fd0d0c02a05d016bdbb072e
git rev-parse HEAD            # 应为 4e1d7305df272dba2717b8547b4799bb37975500
git status --porcelain        # 应为空
export CARGO_TARGET_DIR=/tmp/av-t14-target CARGO_NET_OFFLINE=true

cargo test -p ct-format --offline --locked
bash scripts/check.sh
cargo test -p ct-storage ctd_read --offline --locked
cargo run -q -p ct-testkit --offline --locked -- compare --fixture test_документ.ctd
cargo run -q -p ct-testkit --offline --locked -- compare --fixture test_pdf_unicode_link.ctd
cargo run -q -p ct-testkit --offline --locked -- compare --fixture MULTI_NODE_TEST_FIXTURE.ctd
cargo tree -p ct-format --offline
git diff --name-only 5dedcc6d..4e1d7305   # 首轮基准为 132d8b37
```

独立真值复核：Python 标准库 `xml.etree.ElementTree` 按 §1.3/§5.1 跳过非文本子树，逐节点提取 rich_text 文本流/字符/字节/link 串并自行分类；Rust 探针（临时，验完删除）在 clone 内独立遍历节点子树后调用 `parse_node_markup`/`render_node_markup`，两侧按 `unique_id` 对齐比对 plain_text、IR 往返、render 稳定性与 anchors=0。

## 10. 复核产物

- 本报告：`docs/rust/reports/verify-T1.4.md`（本次复核唯一新增文件，未 git commit）。
- 临时探针/用例：已从 `/tmp/av-t14` 移除；未修改主仓库除本报告外的任何文件，未执行 commit/push。

## 11. 复审：`4e1d7305`（第二轮 AV）

> 触发：C1 审查与首轮 AV 均 PASS、无 Blocker/Major；B1 针对 C1 M1/M2 追加提交 `4e1d7305df272dba2717b8547b4799bb37975500`（`test(T1.4): tighten token mapping assertions and document token table tolerance`）。第二轮 AV 在干净 clone 上 detached 到该提交重做验收与独立复核。

### 11.1 delta 范围核对（`git diff --name-only 132d8b37..4e1d7305`）

```
crates/ct-format/src/token.rs
crates/ct-format/tests/fixture_roundtrip.rs
crates/ct-format/tests/token_table.rs
```

- 仅上述 3 个文件，与任务说明一致；未触碰 `ct-core`/`ct-storage`/`ct-testkit`/门禁脚本/fixtures/其他 crate；`Cargo.lock`、根 `Cargo.toml` 无变更。
- 行为代码核对：
  - `crates/ct-format/src/markup.rs`、`src/link.rs`、`src/error.rs` 在两轮提交间 **零 diff**（`git diff` 行数 0）；
  - `src/token.rs` 的 delta 全部为文档注释（`TokenDef` 与 `values` 字段 doc），无 `fn`/`let`/`const`/`match`/`if` 等逻辑行变更；
  - `tests/token_table.rs`：测试断言从「字段非缺省」收紧为「精确字段取值」（`weight → Some(Heavy)`、`scale → TextScale::parse(value)`、`family → Some(Monospace)`、`justification → Justification::parse(value)` 等）；`invisible` 因 bool 型号仍断言为真；属测试加强，不改生产行为；
  - `tests/fixture_roundtrip.rs`：仅补 `link_values` 收集范围注释。

### 11.2 重跑验收（干净 clone，`CARGO_TARGET_DIR=/tmp/av-t14-target`，`--offline --locked`）

| 命令 | exit 码 | 结果（`4e1d7305`） |
| --- | --- | --- |
| `cargo test -p ct-format --offline --locked` | 0 | 单测 18 + 集成 4 + token 5 = **27 passed / 0 failed**（与首轮一致） |
| `bash scripts/check.sh` | 0 | `[check] all checks passed`：依赖守卫 OK、unsafe 守卫 OK、`fmt --check` OK、`clippy -D warnings` OK、全 workspace 测试全绿 |
| `cargo test -p ct-storage ctd_read --offline --locked` | 0 | **11 passed / 0 failed**（8 filtered），无回归 |
| `compare --fixture test_документ.ctd` | 0 | `exact=true`，`difference_count=0` |
| `compare --fixture test_pdf_unicode_link.ctd` | 0 | `exact=true`，`difference_count=0` |
| `compare --fixture MULTI_NODE_TEST_FIXTURE.ctd` | 0 | `exact=true`，`difference_count=0` |

### 11.3 独立探针复核（IR 无变化）

复用首轮同一套独立探针（Python 标准库真值 + 独立 quick-xml Rust 探针，不复用 B1 代码），在 `4e1d7305` 上对三份 fixture 全量 57 节点复核：

| Fixture | 节点数 | 总字符 | 总字节 | mismatches | 结论 |
| --- | ---: | ---: | ---: | ---: | --- |
| test_документ.ctd | 10 | 467 | 485 | 0 | plain_text 逐字节一致、IR 往返相等、render 稳定、anchors=0、link 分类/payload 与首轮一致 |
| test_pdf_unicode_link.ctd | 1 | 87 | 93 | 0 | 同上 |
| MULTI_NODE_TEST_FIXTURE.ctd | 46 | 31256 | 31260 | 0 | 同上 |

- 与首轮真值按 `unique_id` 逐项对齐：字符数/字节数、`plain_match`/`ir_roundtrip`/`render_stable`/`anchors=0`、link 分类与 payload 全部一致；唯一表面差异为 JSON 序列化时 `Node` 空 anchor 省略为 `["Node", 4]` 而非 `["Node", 4, null]`，语义等价（None），非行为差异。
- 生产解析/渲染路径（`markup.rs`/`link.rs`/`error.rs`）字节级未变，IR 行为不可能发生变化；探针结果与代码级核对结论一致。

### 11.4 复审结论

- **VERDICT：PASS，保持不变**。`4e1d7305` 相对 `132d8b37` 仅收紧测试断言与补充文档注释，无生产行为变更；首轮全部验收、真值、对抗用例结论继续成立。
- Findings 状态：原 Minor 2、Minor 3 已由本提交闭环（见 §7）；Minor 1 仍为开放流程项——B1 handoff/自审文档在主工作树已有未跟踪副本、但未随 `4e1d7305` 落盘，`status.json` 仍 in_progress，属 A0 合并落盘动作，不构成代码 Blocker/Major。
- 复核后 `/tmp/av-t14` 内临时探针文件已删除，`git status --porcelain` 为空。
