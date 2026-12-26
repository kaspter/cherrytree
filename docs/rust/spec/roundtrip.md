# 往返属性测试与 `ct-testkit roundtrip` 规格（T2.4，v1.0，A 阶段冻结）

> 状态：**spec v1.0（A 阶段定稿，供 B 实现）**。本文件只冻结往返 harness 的 CLI、JSON 汇总 schema、语义比较口径、生成器覆盖、fixture 矩阵、前置风险处置、H-01/H-02/H-03 加固、离线依赖门、验收矩阵与写域边界；不含实现代码。
> 基线：reimpl `d9fe0039`（已合并 T2.1 `save_ctb`、T2.2 `render_ctd/save_ctd`、T2.3 `save_encrypted/save_multifile`、T2.5 `backup`、T2.6 `config`）。
> 上游基线：`giuspen/cherrytree` `master @ 1d4923ea`（v1.7.4 时代）。共享契约：`core-model.md` v1.0、`canonical-dump.md` v1.0、`ctb-write.md` v1.0、`ctd-write.md` v1.0、`encrypted-multifile-write.md` v1.0、`known-diffs.md`。
> 本任务不修改任何产品读/写业务实现、`ct-core`、`ct-format`、fixtures、门禁脚本、`status.json`、`known-diffs.md`；发现问题按 stop-the-line 报 A0，不越界修。

## 0. 范围、证据等级与边界

### 0.1 范围

- **两条往返回路**：
  1. **Property 回路（随机文档）**：仓内手写确定性 PRNG 生成满足 core 不变量的随机 `Document`，保存到目标格式后读回，与源文档 canonical 投影语义相等（`read(save(doc)) == doc`），≥100 例，固定 seed 可复现（§5、§8）。
  2. **Fixture 回路（既有文档）**：对可往返的 fixtures 执行 `load → save(同格式) → load`，前后两份模型 canonical 投影语义相等；不做原始字节比对，不用同一函数自证。
- **加固项**：H-01（单 fixture 错误产出带 `error` 字段的 JSON）、H-02（负向真值/篡改检出单测补齐）、H-03（`.ctb` 真值 `is_light` 接受 `"true"`、`justification` 缺省归 `"left"`）。
- **CLI**：`ct-testkit roundtrip` 子命令，与既有 `compare` 子命令并存，不破坏 `compare` 既有行为与输出。

### 0.2 不在范围

- 不实现备份/轮转（T2.5）、配置往返（T2.6）、导出 diff（L2）、操作回放（L3）。
- 不修改读侧错误契约、写侧序列化/校验逻辑；不扩展 `ct-core` 模型字段。
- 不做原版 oracle CLI 互读的新实现（沿用 T2.1/T2.2/T2.3 已留存证据；本任务以 Rust 读回语义等价为验收口径）。
- 不对 KD-05/06 等 core v1.0 不可表达信息做往返相等断言（§3.3）。

### 0.3 证据等级

| 标记 | 含义 |
| --- | --- |
| [H] | 既有规格：`core-model.md`、`canonical-dump.md`、三份写规格、`known-diffs.md` KD/H 编号、任务卡 `T2.4.md` |
| [T] | fixtures 实测：`crates/ct-testkit/fixtures/` 10 个存储 fixture；T1.7 既有 10 fixtures exact 0 diff |
| [R] | 规格推理或实现约定，尚无独立运行期证据 |
| [C] | T2.1/T2.2/T2.3 独立 C 审查登记项（F-01/F-02、OBS-3/4/5/6、MINOR-1/2） |

## 1. 冻结 CLI

### 1.1 命令与子命令

冻结入口（在 workspace 根目录执行）：

```bash
cargo run -p ct-testkit --offline --locked -- roundtrip --all
```

既有 `compare` 子命令保持不变；`roundtrip` 为新增子命令。可选参数（沿用 `compare` 风格，尽量简洁）：

| 参数 | 类型 | 默认 | 含义 |
| --- | --- | --- | --- |
| `--all` | flag | — | 跑全部可往返 fixture + property 回路。与 `--fixture` 互斥。 |
| `--fixture <name>` | 字符串 | — | 单 fixture 模式：按 fixtures 目录名或显式路径解析（复用 `resolve_fixture`）；只跑该 fixture 的往返回路，输出单条报告 JSON。 |
| `--format <ctb|ctd|ctx|ctz|multifile>` | 枚举 | 按路径推断 | 限定 fixture 回路的目标格式；显式指定时校验与源格式相容。 |
| `--seed <u64>` | 整数 | `20261227` | property 回路随机种子；同一 seed + 同一 cases 必须得到同一用例序列；`0` 合法，非 u64 解析失败即退出非 0。 |
| `--cases <usize>` | 整数 | `100` | property 回路用例数；下限 `100`（acceptance L1 阈值），上限在生成器规模上界内固化（§5.2.1）；越界即报错退出，不静默截断。 |
| `--with-timestamps` | flag | 关 | 与 `compare` 对齐：保留原始时间戳原值；默认时间戳归一化为 `<TS>`（§3.2）。 |

### 1.2 退出码

- **全部通过**：`failed = 0` 且 `errors = []` → exit `0`。
- **任一 fixture 失败、property 失败或顶层 harness 错误** → exit 非 `0`（与 `compare` 单 fixture 非零退出口径一致）。
- 解析失败（路径缺失、格式不支持、口令缺失等）属于失败条目，进入 JSON `error`/`errors`，不得只向 stderr 吐裸串（H-01）。

### 1.3 既有行为不回归

- `cargo run -p ct-testkit --offline --locked -- compare` 与 `--compare --with-timestamps` 的 JSON 字段、计数、退出码保持 T1.7 冻结口径；本任务只允许在 `compare` 加固范围内补齐 H-01/H-02/H-03，不重排既有字段。

## 2. 冻结 JSON 汇总 schema

### 2.1 全量模式（`--all`）

字段顺序固定如下（serde 序列化顺序即本顺序），`schema_version = 1`：

```json
{
  "schema_version": 1,
  "mode": "all",
  "fixture_count": 9,
  "excluded_count": 1,
  "passed": 9,
  "failed": 0,
  "exact": true,
  "property": {
    "seed": 20261227,
    "cases": 100,
    "passed": 100,
    "failed": 0,
    "generator": "splitmix64-v1",
    "coverage": {
      "nodes_total": 0,
      "anchors_total": 0,
      "shared_count": 0,
      "images_png": 0,
      "images_anchor": 0,
      "images_latex": 0,
      "images_embfile": 0,
      "rich_text_span_count": 0,
      "tables": 0,
      "codeboxes": 0,
      "embedded_files": 0,
      "bookmarks": 0,
      "unicode_cases": 0,
      "empty_docs": 0
    },
    "failures": []
  },
  "fixtures": [
    {
      "fixture": "test_документ.ctb",
      "storage_kind": "ctb",
      "status": "passed",
      "exact": true,
      "difference_count": 0,
      "differences": [],
      "error": null,
      "note": null
    }
  ],
  "errors": []
}
```

| 字段 | 类型 | 含义 |
| --- | --- | --- |
| `schema_version` | u32 | 汇总 schema 版本，固定 `1`。 |
| `mode` | string | `all`（全量）或 `fixture`（单 fixture）。 |
| `fixture_count` | usize | 纳入回路的 fixture 总数（不含 excluded）。 |
| `excluded_count` | usize | 明确排除、不参与 passed/failed 计数的 fixture 数（§4.2）。 |
| `passed` | usize | `status == "passed"` 条目数。 |
| `failed` | usize | `status == "failed"` 条目数；property 失败另计于 `property.failed`。 |
| `exact` | bool | 全部在回路 fixture 且 property 全部通过时为 `true`；任一失败/错误为 `false`。 |
| `property.seed` | u64 | property 回路实际使用的种子。 |
| `property.cases` | usize | property 回路实际用例数（≥100）。 |
| `property.passed` | usize | property 通过用例数。 |
| `property.failed` | usize | property 失败用例数；失败条目带 case 序号与重现参数（§5.2.1）。 |
| `property.generator` | string | 生成器/PRNG 算法版本标识，固定 `splitmix64-v1`（§5.2.1）；字段存在即表明仓内手写 PRNG，无外部随机依赖。 |
| `property.coverage` | object | 全量用例分类计数（§5.2.2），字段顺序冻结；用于核验 ≥100 例覆盖不流于形式。 |
| `property.failures` | Vec<PropertyFailure> | 失败用例明细（§5.2.1），全过时为空数组；每项含 `case`、`seed`、`target`、`storage_kind`、`differences[]`（逐 Pointer 差异），供 `--seed/--cases` 复跑定位。 |
| `fixtures[]` | Vec | 各 fixture 报告（§2.2），稳定字节序。 |
| `errors[]` | Vec<string> | 顶层 harness 错误（发现/装配/临时目录失败等）；不与单 fixture `error` 重复。 |

### 2.2 单 fixture 报告对象（`fixtures[]` 元素与 `--fixture` 模式主体）

| 字段 | 类型 | 含义 |
| --- | --- | --- |
| `fixture` | string | 调用方传入名或相对 fixtures 路径（POSIX `/` 分隔）。 |
| `storage_kind` | string | `ctb|ctd|ctx|ctz|multifile` token（`FixtureKind::as_str` 同口径）。 |
| `status` | string | `passed` / `failed` / `excluded`。 |
| `exact` | bool | 投影语义是否完全相等；excluded 条目为 `false`。 |
| `difference_count` | usize | 语义差异条数；失败/错误条目可为 `0`。 |
| `differences[]` | Vec<Difference> | 复用既有 `compare::Difference`（`pointer`/`truth`/`loaded`）；exact 时为空。 |
| `error` | string|null | 加载/保存/读回错误诊断（节点 id/路径/阶段；不含口令、整段正文、blob 字节）。 |
| `note` | string|null | 排除原因、豁免口径或备注（如 `KD-15 header-only fallback, not roundtrippable`）。 |

### 2.3 序列化规则

- 输出 `serde_json::to_string_pretty` + 尾随换行；与 `CompareReport` 风格一致。
- `error`/`note` 为 `null` 时按 `Option::is_none` 省略或序列化为 `null` 二选一，B 实现择一并在 `reports/T2.4.md` 固化；两种形态解析侧都接受。
- 错误 JSON 必须稳定可解析：不得在 JSON 外混入裸串；stderr 可保留诊断上下文，但 stdout 只出 JSON。

## 3. 往返口径与语义比较

### 3.1 两条回路的比较口径

- **Property 回路**：`doc`（生成）→ `save_<fmt>(temp, doc)` → `load_<fmt>(temp)` 得到 `back`。两侧分别经 `unify::project_document` 投影为 canonical JSON 后逐 Pointer 比较（复用 `compare::diff_values`）。比较的是**模型语义投影**，不比较保存产物字节。
- **Fixture 回路**：`src = load(path)` → `save_<fmt>(temp, src.document)` → `back = load_<fmt>(temp)`。比较 `project_document(src.document, …)` 与 `project_document(back.document, …)`。原始文件字节只用于定位 fixture，不参与相等性判定。
- **禁止自证**：比较不得把保存侧序列化结果直接喂回自身解析器即判相等；至少核对：节点树（id/父子/兄弟顺序）、书签（id/顺序）、锚定对象类别与归一化 offset、富文本 blocks/spans/style、blob（sha256 + len）、文件名/链接/时间字段。
- **口径基线**：与 `canonical-dump.md` v1.0 投影一致；真值独立性由既有 `compare` 模块保证，往返 harness 复用其投影，不复用其 truth walker 作为往返基准。

### 3.2 归一化项（两侧比较前统一执行）

| # | 归一化 | 规则 | 依据 |
| --- | --- | --- | --- |
| N1 | 时间戳 | 默认 `ts_creation`/`ts_last_save`/embfile `time` 归一化为 `<TS>`；`--with-timestamps` 保留原值。写侧不刷新时间戳，原值应往返保留。 | `canonical-dump.md` §4.1 |
| N2 | `storage_kind` | 投影 token 与目标格式 token 对齐比较；读回文档的 `storage_kind` 由 loader 标记（Ctb/Ctx/…），不要求等于源文档标记。 | `core-model.md` §6 |
| N3 | 共享克隆 | 共享条目自身 `data`/`content` 不落盘；投影层共享条目不进 `nodes`，只进 `children`（既有 `project_document` 口径）。两侧按同一投影比较，不比较共享条目被忽略的私有字段。 | `ctb-write.md` §3.3、`ctd-write.md` §3.3、`canonical-dump.md` §2.7 |
| N4 | Blob | PNG/embfile/LaTeX 统一比较 `blob_sha256`（小写 hex）+ `blob_len`，不比较原始字节或 base64 串。 | `canonical-dump.md` §2.6 |
| N5 | 富文本表示层 | 不比较属性落盘顺序、块/槽序列化排列、XML 实体字面形态；只比较 IR（blocks/spans/style 字段值）。 | KD-08、`ctd-write.md` §4.1 |
| N6 | `master_id` NULL/0 | 模型层不区分 NULL 与 0（H-08）；投影两侧都为 0，不触发 NULL 差异。 | H-08、`ctb-write.md` §3.4 |
| N7 | 文件名消毒 | `ImageEmbFile.file_name` 原样往返，存储层不做 basename 消毒（KD-04）；比较原始串。 | KD-04 |

### 3.3 明确豁免（不作为往返相等断言）

- **KD-05**：`underline` 为 bool，不承载 `double`；生成器不得产出 double 语义，往返只保证 single 保真。
- **KD-06**：`invisible` 为 bool，不承载 `h1..h6` 折叠层级；生成器不产出层级值，往返只保留 bool。
- **KD-09**：脚注 `[^...]` 未结构化，按普通文本处理；不做结构化链接相等断言。
- **KD-15**：header-only `PARSING ERROR` 兜底坏节点不进入生成集；对应 fixture 走 §4.2 排除。
- **KD-18**：旧格式无 `sha256sum` 的嵌入文件不在生成集；产物一律走哈希外置。
- 生成器不得构造 transient `AnchoredObject::Link`（不落盘，出现即 `Unsupported`）；越界构造属于负向用例（§7.2）。

### 3.4 不通过的处置

- 任一投影差异记录 `pointer/truth/loaded`，进入 `differences`；CLI 输出完整 JSON 后非零退出。
- Property 失败：记录失败 case 序号、seed、目标格式、关键字段（树/锚点/文本摘要）；不打印整段 blob；提供 `--seed` + `--cases` 复跑路径（§5.2.1）。
- 暴露的产品侧缺陷（丢字、offset 漂移、Markup 错误、非法 XML 等）按 §6 登记 stop-the-line 项，**不在测试内过滤、重写用例或强制 `storage_kind` 规避**。

## 4. Fixture 覆盖矩阵与排除项

### 4.1 既有存储 fixtures 清单（10 个，按字节序）

fixture 发现规则沿用 `unify::discover_fixtures`：扩展名 `ctb|ctd|ctx|ctz` 或目录内含 `subnodes.lst`。A 阶段实测（`crates/ct-testkit/fixtures/`）：

| # | Fixture | `storage_kind` | 往返目标格式 | 口令 | 回路判定 | 要点 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `7zr.ctz` | `ctz` | `.ctz` | `7zr` | 纳入 | 无明文 `.ctd` 对应物；内层为加密 XML；比较读回模型语义。 |
| 2 | `MULTI_NODE_TEST_FIXTURE.ctd` | `ctd` | `.ctd` | — | 纳入 | 共享节点 node9（`master_id=2`）；克隆内容往返；书签保序。 |
| 3 | `SourCherry` | `multifile` | — | — | **排除** | KD-15：node113 为坏 XML，读侧 header-only 兜底为 `PARSING ERROR`，原始坏节点 XML 在模型层已丢失；写侧无法复现原文件。标记 `status=excluded`，原因记入 `note`，不静默 skip。 |
| 4 | `mimetype_ctb.ctb` | `ctb` | `.ctb` | — | 纳入 | 旧 schema；REAL 时间戳经读侧截断为 i64；`children` 4 列、`image.time` INTEGER 当前 schema 往返。 |
| 5 | `test_pdf_unicode_link.ctd` | `ctd` | `.ctd` | — | 纳入 | Unicode 链接文本往返。 |
| 6 | `test_документ.ctb` | `ctb` | `.ctb` | — | 纳入 | 主 fixture：共享 10↔5；node5 七锚点（codebox/anchor/grid/png/embfile/latex/grid）；blob 字节与书签。 |
| 7 | `test_документ.ctd` | `ctd` | `.ctd` | — | 纳入 | 主 fixture XML 形态；前序树/书签/锚点。 |
| 8 | `test_документ.ctx` | `ctx` | `.ctx` | `7zr` | 纳入 | 内层 `.ctb`；写侧 `save_encrypted` 后 `load_encrypted` 读回。 |
| 9 | `test_документ.ctz` | `ctz` | `.ctz` | `7zr` | 纳入 | 内层 `.ctd`；写侧 `save_encrypted` 后 `load_encrypted` 读回。 |
| 10 | `test_папка` | `multifile` | multifile 目录 | — | 纳入 | 10 节点；前序 `1,2[3,6[8,9],7],4,10,5`；书签 `[1,2]`；共享 10↔5；两 blob 哈希。 |

- 纳入回路：9 个；排除：1 个（`SourCherry`）。`fixture_count = 9`，`excluded_count = 1`。
- 口令只使用测试常量 `TEST_PASSWORD = "7zr"`（`unify.rs` 既有）；口令不进入报告 JSON、不落盘、不写进生产 API 默认。
- 其他导入素材（`KeepNote`/`ZimWiki`/`leo_test.leo`/各类 `bom_*.txt`/图片/`md`/`html` 等）不是 CherryTree 存储 fixture，不在本任务回路。

### 4.2 排除口径

- 被排除 fixture 仍出现在 `fixtures[]`，`status="excluded"`，`note` 写明依据（KD 编号或原因）；不计入 `passed`/`failed`，也不计入 `difference_count`。
- 后续若新增无法往返的只读/损坏 fixture，按同样方式显式登记排除；禁止从清单中静默删除。

### 4.3 Fixture 回路断言要点

- 树：节点数、前序顺序、父子/兄弟关系、`master_id` 引用一致。
- 书签：条目 id 序列与文件序（投影层已排序，按 `(node_id, sequence)` 比较）。
- 锚点：类别、归一化 offset、justification、各载荷字段；同 offset 多对象稳定序。
- 富文本：blocks/spans/style（weight/italic/underline/strike/scale/indent/family/foreground/background/invisible/link）。
- 表：`col_min/col_max`、`is_light` 变体、`table.text` 片段保真（N5 不做良构解析）。
- Blob：sha256 + len；embfile `file_name`/`time`；PNG `link`；anchor 名与 state。

## 5. Property 生成器与覆盖矩阵

### 5.1 不变量前置（生成器必须保证）

生成的 `Document` 必须满足 `core-model.md` §2.3/§4/§5 不变量，否则写侧会拒绝，不应计为 property 失败：

1. 节点 id 为正整数且树内唯一；`NodeId::ROOT` 不插入。
2. 共享引用 `Some(master)` 指向树内存在节点；无共享链环（含自指）。
3. 所有持久化锚点 `char_offset <= content.char_len()`；anchors 按归一化 offset 非降序，同 offset 保源序。
4. 表片段必须含至少一个 `<row>` 且含 `<cell>`（通过写侧 `InvalidTable` 校验）；生成器只产生合法片段。
5. 持久化锚点集合内不含 transient `Link`；不含写侧未知变体。
6. 落盘文本/属性中不含 XML 1.0 非法 C0 控制字符（`U+0000..U+0008`、`U+000B`、`U+000C`、`U+000E..U+001F`、`U+007F`）；非法 C0 归 §7.2 负向用例。
7. 不构造 KD-05/06 不可表达语义（§3.3）。

### 5.2 生成器覆盖项（B 必须逐条落地）

| # | 类别 | 覆盖要求 |
| --- | --- | --- |
| G1 | 树结构 | 空文档（零节点、零书签）；空内容节点；多层嵌套深度；兄弟分支；单节点文档。 |
| G2 | 文本/Unicode | 俄文/中文/emoji/多字节字符；纯文本节点；富文本节点；词间空格与换行。 |
| G3 | 特殊字符 | span/文本含 `&`、`<`、`>`、`"`；合法 C0 控制字符 `\t`/`\n`/`\r`；文件名/标签串含 `;`、单引号、空格（对齐 T2.1 探针 P5 口径）。 |
| G4 | 富文本样式 | 全部可表达字段：`weight`、`italic`、`underline`、`strikethrough`、`scale`（h1..h6/small/sup/sub）、`indent`、`family=Monospace`、`foreground`/`background` 原始串、`invisible`、`link` 原始串；块级 justification（含 `Some(Left)` 显式）。 |
| G5 | 锚定对象 | CodeBox（多 syntax/尺寸/三 bool/justification）；`TableHeavy`/`TableLight`；四类图片：`ImagePng`（含 link）、`ImageAnchor`（Collapsed/Expanded/None 三态 + 非 header 名）、`ImageLatex`、`ImageEmbFile`（非 ASCII 文件名/空 blob/`time=0`）。 |
| G6 | 同 offset 多锚点 | 同一节点内 codebox/grid/image 平票同 offset；验证逆变换 `R_k = O_k + k` 与稳定 tie-break。 |
| G7 | 共享节点 | master 在前/在后（forward ref）、链式共享、共享条目带子节点；共享锚点只落主节点。 |
| G8 | 书签 | 多条书签；悬空书签 id；空书签列表。 |
| G9 | 多字节偏移 | 锚点 offset 落在多字节字符边界前后；offset=0；offset=char_len()。 |
| G10 | 目标格式轮换 | 生成文档按轮换取目标格式 `.ctb`/`.ctd`/`.ctx`/`.ctz`/multifile；加密回路用 `7zr`。 |
| G11 | 跨来源（F-02） | 文档 `storage_kind` 分别取 Ctb/Ctd/Ctx/Ctz/MultiFile/None，与目标格式组合出「同来源同格式」与「跨来源写目标格式」两组（§6.2）。 |

### 5.2.1 确定性 PRNG 与可复现性

- **PRNG 选型（冻结）**：仓内自实现确定性 PRNG，算法固定为 **SplitMix64**（`generator` 标识 `splitmix64-v1`）：64 位状态，固定黄金分割倍增器 `0x9E3779B97F4A7C15` 与混合常量；不引入 `rand`/`proptest` 或任何外部随机 crate。
- **种子派生**：根 seed 来自 CLI `--seed`（默认 `20261227`）；第 `i` 个 case（0 起）的 PRNG 状态由 `mix(seed, i)` 派生（SplitMix64 一次暖机 + case 序号混合），用例内各取值（节点数/类型/offset/文本/样式等）顺序消耗 PRNG 流。同一 seed、同一 cases、同一代码基线必须复现同一用例序列与同一结论。
- **用例规模上界（冻结）**：节点数、锚点数、文本长度、Blob 大小、嵌套深度均设上界（对齐 T2.2 OBS-5：递归深度与 offset+k 不得无界）；生成器不在测试路径做 OOM 式缓冲。`--cases` 下限 100，上限随规模上界固化，CLI 越界校验报错。
- **失败可复现**：无需 shrink（不做反例最小化）；失败条目记录 `seed`、case 序号、目标格式与 `storage_kind`；复跑命令 `roundtrip --all --seed <seed> --cases <cases>`（单 case 定位可用后续 `--case <index>` 扩展，B 实现时一并登记；未实现前以 seed+cases 全量复跑为准）。
- **测试侧一致性**：ct-testkit CLI、ct-testkit 单测、ct-storage 集成测试复用同一 PRNG 算法与同一派生规则；不依赖系统熵源（`rand`/`getrandom`/时间）。

### 5.2.2 覆盖统计口径（`property.coverage`）

全量用例跑完后聚合分类计数写入 `property.coverage`，字段顺序冻结如下；计数为累计值（非占比），空集允许为 0，但各 G 类（§5.2）在默认 seed=20261227/cases=100 下应被实际触达，C 审查据此核验随机性不流于形式：

| 字段 | 口径 |
| --- | --- |
| `nodes_total` | 全部用例节点数累计（含根以外节点）。 |
| `anchors_total` | 全部用例锚定对象数累计（CodeBox/Table/四类图片合计）。 |
| `shared_count` | 共享条目（`master_id` 非空）累计数。 |
| `images_png` / `images_anchor` / `images_latex` / `images_embfile` | 四类图片锚点各自累计数（G5）。 |
| `rich_text_span_count` | 富文本 span 累计数（G4）。 |
| `tables` | `TableHeavy`/`TableLight` 累计数。 |
| `codeboxes` | CodeBox 累计数。 |
| `embedded_files` | `ImageEmbFile` 累计数。 |
| `bookmarks` | 书签条目累计数（G8）。 |
| `unicode_cases` | 含非 ASCII（俄文/中文/emoji 等多字节）文本的用例数（G2）。 |
| `empty_docs` | 零节点/零书签空文档用例数（G1）。 |

B 在 `reports/T2.4.md` 记录默认 seed 下各计数实测值；若某 G 类计数为 0，须说明原因或调整生成策略，不得靠删用例让覆盖表好看。

### 5.3 回路驱动位置

- 仓内手写 PRNG 与 `Document` 生成器放 `ct-testkit` 内（允许写域 `crates/ct-testkit/**`），经公开模块供 CLI 与 ct-testkit 单测复用；ct-core 公共 API 构造 `Document`。
- Rust 集成测试 `crates/ct-storage/tests/roundtrip.rs`（及 `roundtrip_*.rs`）承载 fixture 回路语义断言与负向契约测试，调用 ct-storage 公开读/写 API；如该测试文件内需要构造随机用例，使用同一 SplitMix64 派生规则的测试侧实现，不引入外部随机 crate（§8）。
- 集成测试文件必须带 `#![forbid(unsafe_code)]`（`scripts/check.sh` unsafe 守卫扫描 `tests/` 目录）。

## 6. T2.1/T2.2/T2.3 前置风险处置（必须显式覆盖，不得静默跳过）

### 6.1 T2.1 F-01：`.ctb` markup 占位启发式误判（C 探针 P1/P2）

- **风险**：`save_ctb` 把「首块恰好 1 个 plain span」的形态识别为 T1.2 读取器占位再 parse/render；真实 IR 富文本节点恰好单 plain span 时会被误判：自然纯文本丢字（P1），含 `< & "` 时转 `Markup` 错误（P2）。当前管线仅 T1.2 读取器独占产出，既有 fixtures 未命中。
- **本任务处置（规格冻结）**：
  1. 生成器必须包含：单 span 富文本节点、纯文本节点、含 `& < > "` 的文本节点（G3/G4），目标格式覆盖 `.ctb`（回路与跨格式各一次）。
  2. 若 `save_ctb` 复现丢字、`Markup` 错误或语义漂移：**stop-the-line 升级 A0（blocker）**，登记为独立 blocker 条目；不得在测试内跳过该用例、过滤文本、或临时改 `syntax` 规避。
  3. 报告中登记读取器后续 provenance 修正项：改用显式 provenance 标记取代形态猜测，或仅在 markup 外观（前导 `<?xml`/`<node`/`<root`/`<rich_text`）时走解析桥接；根治随读取器 markup 解析加固任务撤销桥接。
  4. 既不修改 `ctb/write.rs` 产品逻辑，也不修改读取器；B 只负责暴露并如实记录。

### 6.2 T2.1 F-02：offset 桥接依赖 `storage_kind == Ctb`（C 探针 P4/P8）

- **风险**：`.ctb` 写侧以 `document.storage_kind == Some(Ctb)` 判断 offset 是否未归一化：Ctb 来源原样回写、跳过 `O_k <= char_len()` 校验；其余来源走 `R_k = O_k + k`。该判据把「offset 是否已归一化」的语义事实挂在来源 provenance 上，二者不等价。
- **本任务处置**：
  1. 生成器/测试覆盖 G11：`storage_kind ∈ {Ctb, Ctd, Ctx, Ctz, MultiFile, None}` × 目标格式 {`.ctb`, `.ctd`, multifile/加密按可行性}，含同来源同格式与跨来源写目标格式。
  2. 断言：读回锚点归一化 offset 不重复偏移（未被二次加 k）、不漏偏移（未被漏加 k）；越界 offset 在非桥接路径被拒绝（对齐探针 P8）。
  3. 暴露问题登记升级 A0；**不得通过强制设置 `storage_kind` 或跳过校验来回避**。
  4. 登记撤销项：读取器补齐 offset 归一化后，F-01/F-02 两处过渡桥接一并移除；过渡期建议保留 raw 越界防御校验（归属后续加固任务，不在本任务写域）。

### 6.3 T2.2 OBS-3/4/5/6

| 编号 | 风险 | T2.4 处置 |
| --- | --- | --- |
| OBS-3 | rename/sync 系统级故障未做故障注入；清理依赖 tempfile drop 语义 | 本任务不在 ct-storage 写侧补故障注入（属 T2.2 硬化域）；roundtrip harness 不依赖系统级故障注入；verify 登记该覆盖边界仍开放。 |
| OBS-4 | 畸形保留表格片段逐字复制、不二次良构解析，极端构造下可能产出非法 XML | 生成器只产生合法表片段（§5.1-4）；畸形片段归负向用例（§7.2）与后续硬化，不进入 property 通过集。 |
| OBS-5 | 递归深度、`offset + k` 无界 | 生成器规模上界（§5.2.1）；报告记录规模边界。 |
| OBS-6 | 表格片段仅 row/cell 子串检查，不做 XML 良构解析 | 沿用设计口径；verify 记录覆盖边界；本任务不新增良构解析。 |

### 6.4 T2.3 MINOR-1/2

- **MINOR-1**：multifile 复刻了一套 ctd 渲染/校验原语，存在漂移风险。roundtrip 语义比较必须能反映两侧等价；本任务不上提共享原语（单独任务）；在 verify 记录当前等价性证据与漂移风险。
- **MINOR-2**：multifile `node.xml` 槽位行带 4 空格前缀，与 ctd 单文件行首空白不一致。roundtrip **不要求跨 writer 字节相等**；语义相等口径以投影为准（N5）；行首空白差异登记在 verify，不在本任务改产品写逻辑。
- **T2.3 格式覆盖**：`roundtrip --all` 必须覆盖 `.ctx`/`.ctz`/多文件目录（§4.1）；加密回路口令固定 `7zr`。T2.6 config 往返不属本任务，不触碰 `config`/备份写逻辑。

## 7. H-01 / H-02 / H-03 加固

### 7.1 H-01：单 fixture 错误产出结构化 JSON

- **现状**：`compare` 单 fixture 模式在格式不支持/文件缺失/加载解析错误时仅 stderr 裸串，未构造带 `error` 字段的 `CompareReport` JSON。
- **本任务处置**：
  1. `roundtrip` 单 fixture 模式任何错误都产出 §2.2 报告对象 JSON，`error` 字段带稳定诊断串；顶层 harness 错误进 `errors[]`。
  2. 既有 `compare` 单 fixture 模式按同一口径加固：错误路径构造带 `error` 的报告 JSON（在 ct-testkit 允许写域内）；错误文案稳定、可被解析，不含口令/正文/blob。
  3. 补测试：单 fixture 缺失路径、不支持扩展名、加载失败三类路径的 JSON 形态断言。

### 7.2 H-02：负向单测补齐（真值独立性固化）

既有单测仅固化 `/name` 篡改；本任务补齐以下负向检出点（可用测试模块/文件组织），真值侧必须能检出篡改：

| # | 负向点 | 断言 |
| --- | --- | --- |
| N1 | Blob 哈希/长度篡改 | 篡改 PNG/embfile blob 后差异指针落在 `/images/*/blob_sha256` 或 `/blob_len`。 |
| N2 | Offset 篡改 | 篡改锚点 offset 后差异检出（归一化 offset 路径）。 |
| N3 | `is_light` | 轻量表标记篡改可检出（配合 H-03 新口径）。 |
| N4 | 书签缺失/篡改 | 删除或改书签 id 后检出 `/bookmarks` 差异。 |
| N5 | 共享 clone | 共享条目主从关系篡改（master_id）可检出。 |
| N6 | `.ctd` 篡改 | XML 节点属性/文本篡改可检出。 |
| N7 | `.ctx`/`.ctz` 篡改 | 内层容器/字节篡改可检出（错口令或坏字节走读侧错误契约）。 |
| N8 | 负向写入契约（ct-storage 集成测试） | 悬空 master、共享环、越界锚点 offset、空表、transient `Link`、非法 C0 → 命中对应写侧错误变体，不 panic。 |

### 7.3 H-03：`.ctb` 真值 `is_light` / `justification` 归一化

- **`is_light`**：真值侧 `table_is_light` 当前仅识别 `"1"`；按 `known-diffs.md` H-03 与规格 §2.4–§2.6，接受 `"1"` 与 `"true"`（大小写不敏感，对齐读侧 `is_str_true` 口径），单/双引号兼容；其他值（含 `"0"`/缺省）→ `false`。
- **`justification`**：真值侧 codebox/grid/image 的 justification 字段，空串、缺省、未知 token 统一归一为 `"left"`（对齐读侧 `Justification::Left` 缺省口径与 `core-model.md` §7.2）。
- **回归测试**：`is_light="true"`/`'True'`/`"1"`/`"0"`/缺省；justification 空/缺省/`center`/未知串各向量。
- 若该项因范围或稳定性无法完成，必须报 A0 并在 verify 记录原因，不得悄悄略过。

### 7.4 加固边界

- H-04（路径归一化 `<TMP>`/`<ABS>`）、H-05（折叠 anchor `state:coll`）、H-06（目录哈希信封）、H-07（旧 CLI 子命令）、H-08（NULL/0 模型层限制）不在本任务关闭；沿用既有处置。

## 8. 离线依赖核查与 A0 R3 决策（冻结：无新增依赖）

### 8.1 A 阶段实测证据（2026-12-27，`CARGO_NET_OFFLINE=true`）

- 根 `Cargo.toml` `[workspace.dependencies]` 当前**未登记** `proptest`；`proptest = "=1.12.0"` 仅存在于 `[workspace.metadata.ct-dependency-baseline]` 基线清单。
- `Cargo.lock` 当前**不含** proptest 及其传递依赖条目（`grep proptest Cargo.lock` = 0）。
- 离线解析探针：在 `crates/ct-storage/Cargo.toml` 临时追加 `[dev-dependencies] proptest = { version = "=1.12.0" }` 后，`cargo metadata --offline --locked --format-version 1` → **exit 101**：

  ```text
  error: no matching package named `proptest` found
  location searched: crates.io index
  required by package `ct-storage v0.1.0 (/tmp/ct-t24/crates/ct-storage)`
  ```

- 本地 `~/.cargo/registry/cache` 与 `src` 缓存：未包含 proptest crate；已知可能缺失的传递 crate（以实际解析为准）包括 `rand_xorshift`、`unarray`、`wait-timeout`（dev）等；`bit-set 0.10.0`、`num-traits 0.2.19`、`quick-error 2.0.1`、`rand 0.8.8`/`rand 0.9.5`、`rand_chacha 0.3.1/0.9.0`、`regex 1.13.2`、`bitflags 2.13.2` 已在缓存。
- 探针改动已全部回滚，工作树干净，`Cargo.lock` 未入库变更。

### 8.2 已有可用依赖（无需新增）

- ct-testkit 现有依赖：`base64`、`clap`、`ct-core`、`ct-format`、`ct-storage`、`quick-xml`、`rusqlite`、`serde`、`serde_json`、`sha256`；dev 依赖 `tempfile`。
- ct-storage 现有依赖：`base64`、`ct-core`、`ct-format`、`quick-xml`、`rusqlite`、`sevenz-rust2`、`sha2`、`tempfile`、`thiserror`。
- Fixture 回路、负向契约测试与 property 生成器只使用上述既有依赖；不新增三方 crate。

### 8.3 A0 R3 决策（已冻结，B 不得绕过）

- **决策：采用方案②——去 proptest 化，仓内手写固定种子 PRNG 随机 `Document` 生成器**（§5.2.1）；不延期 property 回路。
- **依据**：
  1. 离线 `--offline --locked` 是硬约束；根 `[workspace.dependencies]` 未登记 proptest，`Cargo.lock` 与本地缓存均缺 proptest 树（§8.1 实测 exit 101）。
  2. 新增 proptest 依赖越出 T2.4 写域（§10），且需联网 `cargo fetch` 补齐缓存，与离线门禁冲突。
- **冻结的依赖边界**：
  - `crates/ct-storage/Cargo.toml` **零改动**：不写 proptest dev-dep，不新增任何 dev-dependency；如需 `tempfile` 等既有测试依赖，沿用现有边，不新增。
  - `crates/ct-testkit/Cargo.toml` **零改动**：仅使用既有 workspace 本地 path/依赖边；不新增依赖。
  - **`Cargo.lock` 零改动**（无新依赖边入库）。
  - 不执行联网 `cargo fetch`；不引入 `rand`/`getrandom`/`proptest`/`quickcheck` 等任何随机或测试框架 crate；不引入 `unsafe`。
- 若 B 实现中发现必须新增依赖才能满足回路，按 stop-the-line 报 A0，不得自行加边。

## 9. 测试矩阵与验收命令

### 9.1 验收命令（workspace 根目录，`export PATH="$HOME/.cargo/bin:$PATH" CARGO_NET_OFFLINE=true`）

| # | 命令 | 预期 exit | 预期结果 |
| --- | --- | --- | --- |
| 1 | `cargo test -p ct-storage roundtrip --offline --locked` | 0 | fixture 回路语义断言 + 负向契约测试全绿；无 panic；`ct-storage/Cargo.toml` 与 `Cargo.lock` 零改动。 |
| 2 | `cargo test -p ct-testkit --offline --locked` | 0 | 既有 17 测试 + 新增 H-01/H-02/H-03、SplitMix64 生成器与 roundtrip harness 测试全绿，0 failed。 |
| 3 | `cargo run -p ct-testkit --offline --locked -- compare` | 0 | 既有 10 fixtures 仍 `exact=true`，`difference_count=0`（不回归）。 |
| 4 | `cargo run -p ct-testkit --offline --locked -- compare --with-timestamps` | 0 | 10 fixtures exact，0 diff。 |
| 5 | `cargo run -p ct-testkit --offline --locked -- roundtrip --all` | 0 | `failed=0`、`errors=[]`；`excluded_count=1`；property `failed=0`、`generator="splitmix64-v1"`、`coverage` 各分类计数已填（seed/cases 与 §2.1 一致）。 |
| 6 | `cargo run -p ct-testkit --offline --locked -- roundtrip --fixture test_папка` | 0 | 单 fixture 报告 JSON，`status=passed`。 |
| 7 | `bash scripts/check.sh` | 0 | 依赖守卫、unsafe 守卫、fmt、clippy `-D warnings`、workspace 全量测试全绿。 |

### 9.2 计数与可复现性

- Property 默认 `seed=20261227`、`cases=100`（≥100 满足 acceptance L1 阈值）；`--seed`/`--cases` 可覆盖，越界校验报错。
- 同 seed、同 cases、同代码基线必须复现同一通过/失败结论；失败反例记录 case 序号与 seed/cases，按 §5.2.1 复跑；无 shrink 步骤。
- `property.coverage` 累计分类计数随默认 seed 跑一次写入报告（§5.2.2）。
- 既有 `compare` 计数基线：`fixture_count=10`、`exact=true`、`difference_count=0`（T1.7 冻结）。

### 9.3 报告留存

B 阶段 `reports/T2.4.md` 与 `verify-T2.4.md` 记录：各命令真实 exit、JSON 摘要（计数/seed/cases）、H 加固证据、F-01/F-02 探测结果、fixture 逐 fixture 结论、残余风险与未关闭 OBS/MINOR。

## 10. 写域隔离（冻结）

### 10.1 允许改动

- `crates/ct-storage/tests/roundtrip.rs`（及 `tests/roundtrip_*.rs`）。
- `crates/ct-testkit/**`：roundtrip 子命令、compare 加固、SplitMix64 生成器、相关单测。
- **`crates/ct-storage/Cargo.toml`：零改动**；**`crates/ct-testkit/Cargo.toml`：零改动**（仅沿用既有 workspace 本地 path/依赖边；如认为必须改，先报 A0，见 §8.3）。
- **`Cargo.lock`：零改动**（无新依赖边入库）。
- `docs/rust/spec/roundtrip.md`（A 规格）、`docs/rust/plan/handoff/T2.4.md`、`docs/rust/reports/T2.4.md`、`docs/rust/reports/verify-T2.4.md`。

### 10.2 禁止改动

- 产品写/读逻辑：`ctb/write*`、`ctd/write*`、`crypt/**`、`multifile/**`、`backup*`、`config*`、各 `read.rs`。
- `ct-core/**`、`ct-format/**`；fixtures；`scripts/**`；`status.json`；`known-diffs.md`。
- 不引入 `unsafe`；不引入 baseline 外三方依赖；不调用外部 7z/7za 子进程。
- 发现产品缺陷按 stop-the-line 报 A0，不越界修；不 push（A 阶段仅本地提交规格文件）。

### 10.3 A 阶段提交约束

- 本规格为 A 阶段唯一提交物；提交信息英文（如 `docs(T2.4): specify roundtrip harness and compare hardening`）。
- 不随规格提交代码、fixture、Cargo.* 变更；`git status` 在提交前后均不含上述禁止路径。

## 11. 给 B 的实现步骤（建议顺序）

1. **对齐规格**：核对 §1 CLI、§2 schema、§3 口径、§4 矩阵；确认 §8.3 A0 R3 决策（方案②：仓内手写 PRNG，无新增依赖）。
2. **依赖边界自检**：不改任何 `Cargo.toml`、不动 `Cargo.lock`；`cargo metadata --offline --locked` 与既有构建解析通过；不引入随机/测试框架 crate。
3. **Fixture 回路 harness**：在 ct-testkit 实现 `roundtrip` 子命令（`--all`/`--fixture`/`--format`/`--seed`/`--cases`/`--with-timestamps`）；复用 `resolve_fixture`、`project_document`、`diff_values`；加密回路用 `TEST_PASSWORD`；临时目录用既有 `tempfile`；实现 §2 JSON。
4. **ct-storage 集成测试**：`tests/roundtrip.rs` 写 fixture 回路语义断言（§4.3）与 §7.2 负向写入契约；文件带 `#![forbid(unsafe_code)]`。
5. **手写 PRNG 与生成器**：按 §5.2.1 落地 SplitMix64（`splitmix64-v1`）、seed/case 派生与规模上界；按 §5.1 不变量与 §5.2 覆盖项生成完整 `Document`；G1–G11 逐条有对应用例；按 §5.2.2 聚合计数填入 `property.coverage`；失败记录 case 序号与重现参数。
6. **F-01/F-02 探测**：G3/G4/G11 用例显式覆盖 §6.1/§6.2 场景；失败即登记 blocker，不绕过。
7. **H 加固**：§7.1 错误 JSON、§7.2 负向单测、§7.3 真值归一化与回归测试。
8. **门禁回归**：先跑 §9.1 第 1/2 项，再跑既有 compare（第 3/4 项），再 roundtrip（第 5/6 项），最后 `check.sh`；失败先于门禁阻断。
9. **文档**：`handoff/T2.4.md`、`reports/T2.4.md`、`verify-T2.4.md`（含 coverage 实测计数、Cargo.toml/Lock 零改动证据）；英文提交；按 A0 指令再 push。

### 11.1 文件/函数建议（B 可微调命名，语义不变）

- `crates/ct-testkit/src/roundtrip/mod.rs`：CLI 入口、fixture 回路编排、报告聚合。
- `crates/ct-testkit/src/roundtrip/generator.rs`：SplitMix64 PRNG、seed/case 派生与 `Document` 生成器（仓内手写，无外部随机依赖）。
- `crates/ct-testkit/src/roundtrip/compare.rs`：投影差异装配（复用 `compare::Difference`）。
- `crates/ct-storage/tests/roundtrip.rs`：fixture 回路 + 负向契约；调用 `ct_storage::ctb/ctd/crypt/multifile` 公开 API。
- 临时路径：`tempfile::tempdir()` 下按目标格式落盘；加密临时容器条目名/路径不泄漏到报告。

## 12. 给 C 的独立审查要点

- **CLI/schema**：子命令与 §1 参数一致；退出码口径正确；JSON 字段顺序/类型/空值形态符合 §2；既有 `compare` 行为与字段未回归。
- **比较口径**：回路为模型投影语义比较，未做字节比对；归一化 N1–N7 落实；豁免项（§3.3）未被误判为失败；未用同一函数自证。
- **Fixture 矩阵**：9 纳入 + 1 排除与 §4.1 一致；`SourCherry` 排除原因登记正确；口令未入报告/不落盘；其他导入素材未误入回路。
- **生成器**：§5.1 不变量全部保证；G1–G11 覆盖可追溯；规模上界存在；SplitMix64 seed/case 派生确定性可复现，无系统熵源依赖；`property.coverage` 计数与默认 seed 实测一致；不产生 KD-05/06 不可表达语义。
- **风险处置**：F-01 单 span/纯文本/特殊字符用例可达；F-02 跨来源×目标格式组合可达；暴露问题是否如实登记 blocker，无测试内绕过；OBS-3/4/5/6、MINOR-1/2 边界记录完整。
- **H 加固**：H-01 错误 JSON 结构化；H-02 负向点 N1–N8 有可检出断言；H-03 `is_light="true"` 与 justification 缺省归一化有回归向量。
- **离线依赖**：§8.1 证据与实际 Cargo.toml/Lock 一致；`ct-storage/Cargo.toml`、`ct-testkit/Cargo.toml`、`Cargo.lock` 零改动；无 baseline 外 crate、无 `rand`/随机框架、无 unsafe、无外部子进程。
- **写域合规**：§10.2 禁止路径零改动；`status.json`/`known-diffs.md`/fixtures/scripts 未变；报告计数与实测一致。

## 13. 未决项与风险

1. **R3 依赖门（已关闭）**：A0 决策方案②，仓内手写 SplitMix64 PRNG，无新增依赖、`Cargo.lock` 不变（§8.3）；property 回路不延期。
2. **F-01/F-02 latent 缺陷**：当前管线不可达，但生成器回路可达；一旦复现即升级 blocker，根治归后续读取器加固任务。
3. **MINOR-1 双份原语漂移**：multifile/ctd 渲染等价性依赖人工对照，后续需上提共享原语。
4. **表格片段良构性**：沿用子串检查口径；极端畸形片段不做良构解析（OBS-6）。
5. **Oracle 互读**：本任务以 Rust 读回语义等价为准；原版 CLI 互读证据沿用 T2.1/T2.2/T2.3 留存件，不新增导出 diff 断言。
6. **验收计数基线**：既有 17 个 ct-testkit 测试数在新增加固后增长；以 `cargo test` 实测为准，报告中记录前后对比。
