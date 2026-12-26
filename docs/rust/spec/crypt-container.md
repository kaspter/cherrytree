# 加密容器 `.ctx` / `.ctz` 契约（T1.5 v1.0）

> 状态：frozen（T1.5）  
> 范围：只读 7z AES 加密容器 `.ctx`（内层 `.ctb`）与 `.ctz`（内层 `.ctd`）的解包、校验与模型加载。  
> 证据等级：`[S]` 上游源码；`[T]` fixture 实测；`[H]` 任务卡/既有规格；`[R]` 依赖源码/本任务报告。

## 0. 证据与复现

- `[S]` `git show master:src/ct/ct_p7za_iface.cc`：`p7za_extract` 参数 `7za e -p<passwd> -bd -bso0 -bsp0 -y -o<out_dir> <input>`；`p7za_archive` 使用 `-t7z -m0=LZMA2:d64k:fb32 -ms=8m -mx=1`。
- `[S]` `git show master:src/ct/ct_storage_control.cc`：`_extract_file` 解包到临时目录，检查单文件与内层扩展名，`p7za_extract` 返回 `3` 表示非归档（`BAD_ARCHIVE`）；`_package_file` 写出时从临时明文打包回容器。
- `[S]` `git show master:src/ct/ct_widgets.cc`：`CtTmp::getHiddenFilePath` 将 `.ctx` 映射为 `.ctb`、`.ctz` 映射为 `.ctd`。
- `[S]` `git show master:tests/tests_common.h`：测试密码 `UT::testPassword = "7zr"`；`tests/tests_tmp_n_p7zip.cpp`：`7zr.ctz` 解出 `7zr.ctd`，XML 根 `cherrytree`，节点 `NodeName`、文本 `NodeContent`，错误密码返回非 0。
- `[T]` fixtures `7zr.ctz`、`test_документ.ctx`、`test_документ.ctz` 实测，见 §6 与 `docs/rust/spikes/sevenz-aes.md`。
- `[R]` `sevenz-rust2 0.30.0`：`ArchiveReader`、`Archive::files`、`Aes256Sha256Decoder`、`Password`（UTF-16LE 编码）。

复现命令：

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo test -p ct-storage crypt_read --offline --locked
```

## 1. 上游读写链

打开加密文档（`CtStorageControl::file_open` → `_extract_file`）：

1. 根据扩展名识别文档类型：`.ctx` = SQLite 加密、`.ctz` = XML 加密（`ct_const.h` `CTDOC_SQLITE_ENC` / `CTDOC_XML_ENC`）。
2. 需要密码时提示输入；空密码触发提示循环。
3. `7za e -p<password> -y -o<temp_dir> <encrypted_file>` 解包到每次打开独立的隐藏临时目录。
4. 成功（`retVal == 0`）后期望临时目录内正好有一个文件，扩展名匹配 `.ctb` / `.ctd`，移动到 `getHiddenFilePath` 生成的目标路径；返回 `3` 视为非归档并回传 `BAD_ARCHIVE`。
5. 明文解析结束后（或保存前）清理临时文件；保存时先写临时 `.ctb`/`.ctd`，再 `p7za_archive` 打包回 `.ctx`/`.ctz`。

Rust 读路径不落盘归档条目名，不调用外部 `7za`，用 `sevenz-rust2` 在内存完成解包。

## 2. 容器契约与文件命名

| 外层 | 容器 |内层落盘/解析格式|内层扩展名|核心 `StorageKind`（输入/输出）|
| --- | --- | --- | --- | --- |
| `.ctx` | 7z AES 单文件归档 | SQLite `.ctb` | `ctb` | `Ctx`；内层 `Ctb` |
| `.ctz` | 7z AES 单文件归档 | XML `.ctd` | `ctd` | `Ctz`；内层 `Ctd` |

- 外层扩展名识别：ASCII 大小写不敏感 `.ctx` / `.ctz`（无扩展名或其他扩展名 → `UnsupportedExtension`，在打开文件前拒绝）。
- 内层扩展名：取归档条目 basename 的扩展名，ASCII 大小写不敏感；必须等于容器期望值（`.ctx`→`ctb`，`.ctz`→`ctd`），否则 `InnerKindMismatch`。
- 归档必须恰好含 **1 个**条目（`archive.files.len() == 1`），且该条目必须是普通文件流（非目录、`has_stream()`）。不满足分别返回 `UnexpectedEntryCount` / `InvalidEntry`。
- 解包得到的 `entry_name` 仅作为诊断元数据保留，**绝不**拼接为磁盘路径；覆盖/路径穿越风险在接口层消除。
- `load_encrypted` 成功时将 `Document.storage_kind` 设为 `Some(StorageKind::Ctx)` 或 `Some(StorageKind::Ctz)`；内层读取器自身的 `Ctb`/`Ctd` 标记被外层容器种类覆盖。`CryptLoadResult.inner_kind` 另存内层类型。

## 3. 7z AES 加密资料（只读）

- 编码格式：7-Zip `7zAES`（`EncoderMethod::ID_AES256_SHA256`，0x06F10701）。
- 加密：AES-256-CBC；轮密钥/IV 由 `7zAES` 属性中的 salt 与工作因子 `num_cycles_power` 经 `2^num_cycles_power` 轮 SHA-256 派生；密码以 UTF-16LE 字节参与派生（`sevenz-rust2` `Password::from(&str)` / `encryption/aes.rs`）。
- 三份 fixture 均为“内容加密、头部未加密”：`ArchiveReader` 在只给错误密码时仍可读取条目名与声明大小，真正的密码/解压错误在读取条目流时出现。实现因此在流读取后检查长度，不返回部分字节。
- 错误密码与密文损坏在 7-Zip 层都可能表现为 `MaybeBadPassword`、`ChecksumVerificationFailed` 或 `NextHeaderCrcMismatch`，错误类合并为 `BadPasswordOrCorrupt`，不向调用方泄露底层密钥/密码字节。
- 空密码对加密归档返回 `PasswordRequired`；上游此时会交互式重新提示，Rust 层由调用方决定是否重试。
- `sevenz-rust2` 同时支持加密头部的归档；T1.5 只承诺遵守上述返回契约，不额外限制头部是否加密。

## 4. Rust API 与校验流程

公开符号（`ct_storage::crypt::read` 及 `crypt` 重导出）：

```rust
pub const MAX_DECODER_MEMORY_KIB: usize = 512 * 1024; // 512 MiB
pub const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024; // 512 MiB

pub enum CryptContainerKind { Ctx, Ctz }
impl CryptContainerKind {
    pub const fn as_str(self) -> &'static str;                 // "ctx" / "ctz"
    pub const fn expected_inner_extension(self) -> &'static str; // "ctb" / "ctd"
    pub const fn inner_storage_kind(self) -> StorageKind;      // Ctb / Ctd
    pub const fn storage_kind(self) -> StorageKind;            // Ctx / Ctz
}

pub struct ExtractedCrypt {
    pub container: CryptContainerKind,
    pub entry_name: String,
    pub bytes: Vec<u8>,
}

pub struct CryptLoadResult {
    pub container: CryptContainerKind,
    pub entry_name: String,
    pub inner_kind: StorageKind,
    pub document: Document,
}

pub fn container_kind_for_path(path: &Path) -> Option<CryptContainerKind>;
pub fn extract_encrypted(path: impl AsRef<Path>, password: &str)
    -> Result<ExtractedCrypt, CryptError>;
pub fn load_encrypted(path: impl AsRef<Path>, password: &str)
    -> Result<CryptLoadResult, CryptError>;
```

`extract_encrypted` 流程：

1. `container_kind_for_path` 判定容器；不合法直接返回 `UnsupportedExtension`（不触碰文件）。
2. `File::open` 失败 → `Io { path, source }`。
3. `ArchiveReader::new_with_memory_limit(file, Password::from(password), MAX_DECODER_MEMORY_KIB)` 解析头部；错误经 §5 映射。库默认内存上限为 `usize::MAX / 1024`（实际不限），本实现显式设为 512 MiB（头部分配与每个解码器字典分别受限）。
4. `validate_single_entry`：检查 `archive.files.len()==1`、非目录/有流、内层扩展名匹配、`entry.size() <= MAX_EXTRACTED_BYTES`。
5. `for_each_entries` 解码：条目读取包一层 `take(MAX_EXTRACTED_BYTES + 1)`；实际输出超过上限时中止并返回 `SizeLimitExceeded { size: 实际读到字节数 }`。错误密码/解压/CRC 错误经 `map_sevenz_error` 返回；不会产出 `ExtractedCrypt`。
6. 解码字节数必须等于条目声明大小，否则 `EntrySizeMismatch`。

`load_encrypted` 流程：

- 先调用 `extract_encrypted`。
- `.ctz`：`ctd::parse_ctd_bytes(&bytes)` 直接解析 XML（不写盘），错误变体 `CryptError::Ctd(CtdError)`。
- `.ctx`：将字节写入 `tempfile::NamedTempFile::new()`（匿名临时文件，不采用归档条目名），`write_all` + `flush` 后调用 `ctb::load_ctb(temp.path())`（SQLite `SQLITE_OPEN_READ_ONLY` + `quick_check`），错误变体 `CryptError::Ctb(StorageError)`；临时文件离开作用域即删除。
- 成功后设置 `document.storage_kind = Some(container.storage_kind())`，返回 `CryptLoadResult { container, entry_name, inner_kind, document }`。

## 5. 错误矩阵

| 触发条件 | `sevenz-rust2` 错误/状态 | `CryptError` |
| --- | --- | --- |
| 扩展名非 `.ctx/.ctz` | —（前置检查） | `UnsupportedExtension { path }` |
| 容器文件不存在/不可读 | `File::open` I/O | `Io { path, source }` |
| 非 7z 输入（错签名） | `BadSignature` | `NotArchive(String)` |
| 空密码且归档需要密码 | `PasswordRequired` | `PasswordRequired` |
| 错误密码、密文/流损坏、CRC 失败 | `MaybeBadPassword` / `ChecksumVerificationFailed` / `NextHeaderCrcMismatch` | `BadPasswordOrCorrupt(String)` |
| 不支持的 7z 版本/压缩方法/外部数据 | `UnsupportedVersion` / `UnsupportedCompressionMethod` / `Unsupported` / `ExternalUnsupported` | `UnsupportedArchive(String)` |
| 条目数 ≠ 1 | `archive.files.len()` | `UnexpectedEntryCount { found }` |
| 唯一条目为目录或无流 | `ArchiveEntry` 元数据 | `InvalidEntry { entry }` |
| 内层扩展名不匹配 | 条目名扩展名 | `InnerKindMismatch { entry, expected, actual }` |
| 声明大小或实际解码超过 512 MiB | 头部 `size()` 或 bounded read | `SizeLimitExceeded { entry, size, limit }` |
| 实际解码字节 ≠ 声明大小 | 流结束统计 | `EntrySizeMismatch { entry, declared, actual }` |
| 解码内存/条目数/总量上限 | `MaxMemLimited` / `EntryLimitExceeded` / `TotalSizeLimitExceeded` | `ResourceLimit(String)` |
| 其他 7z 解析/条目读取错误 | 其余 `Error`（含 `Io`、`FileOpen`、`Other` 等） | `Archive(String)` |
| 临时 `.ctb` 文件创建/写入失败 | `io::Error` | `TempIo(io::Error)`（`#[from]`） |
| 内层 SQLite 文档非法 | `StorageError` | `Ctb(StorageError)`（`#[from]`） |
| 内层 XML 文档非法 | `CtdError` | `Ctd(CtdError)`（`#[from]`） |

## 6. Fixture 实测证据

| fixture | 外层大小 | 唯一内层条目 | 解出大小 | 解出 SHA-256 | 语义核对 |
| --- | --- | --- | --- | --- | --- |
| `7zr.ctz` | 356 B | `7zr.ctd` | 290 B | `0dfe76f49fe284c9ac3d53fc41cc15abfb92c55d09d2367c3ba450d807a4756a` | `load_encrypted` 得 1 节点，`name=NodeName`、`plain_text=NodeContent`，无锚点，`storage_kind=Ctz`；与上游 `P7zaIfaceMisc` 断言一致 |
| `test_документ.ctx` | 5050 B | `test_документ.ctb` | 40960 B | `a409cff38371b79cbf3852822b6ae1d26f5174495ff82e6aef891214e10bcd21` | 与明文 `test_документ.ctb` 逐单元对比仅 `children.master_id` 8 行 `NULL` vs `0`（模型均归一为非共享），其余 6 表全部相同；加载后的 `Document`（覆盖 `storage_kind=Ctx`）与明文 `.ctb` 的 `Document` 完全相等 |
| `test_документ.ctz` | 4698 B | `test_документ.ctd` | 10544 B | `e5375123946f86df14462ff3b18e27ae65ac2692582c9c5aa7695eed3b42b1ec` | 解出字节与明文 `test_документ.ctd` 逐字节相同；加载后的 `Document`（覆盖 `storage_kind=Ctz`）与明文 `.ctd` 的 `Document` 完全相等 |

口令均为上游测试口令 `7zr`。错误口令 `wrongpassword` 对三份 fixture 均返回 `BadPasswordOrCorrupt`；空口令对 `7zr.ctz` 返回 `PasswordRequired`。

## 7. 安全与资源边界

- **不落盘条目路径**：解包只在内存进行；`.ctx` 仅把验证通过的单一内层字节写入 `NamedTempFile`，不采用归档条目名，避免 `../` 或绝对路径穿越。
- **单一内层文档**：拒绝多条目/目录条目，避免混合内容或额外载荷。
- **上限**：解码内存/字典 512 MiB（`MAX_DECODER_MEMORY_KIB`）；解压输出 512 MiB（`MAX_EXTRACTED_BYTES`），在声明大小与实际解码两端检查，且使用 `take(limit+1)` 防止头字段撒谎导致无限膨胀。
- **错误口径**：错误密码与密文损坏合并为 `BadPasswordOrCorrupt`，不承诺区分（与 7-Zip 行为一致）；不打印口令内容。
- **无 `unsafe`**：`ct-storage` 根 `#![forbid(unsafe_code)]`，本模块不引入不安全代码。
- **临时文件**：`NamedTempFile` 由 `tempfile 3.27.0` 创建在系统临时目录，句柄关闭即删除；解析失败同样自动清理。

## 8. 已知差异与下游约束

### 8.1 已知差异

- **扩展名大小写**：Rust 外层与内层扩展名匹配为 ASCII 大小写不敏感；上游 `CtDocType` 后缀判断基于固定小写常量。该差异只影响大写扩展名文件的接受度，读出的内容不变；记录为宽松兼容，不写 `known-diffs.md`（非逐字节格式差异）。
- **归档条目布局**：上游 `7za e` 会把目录条目的内容扁平化到临时目录再检查唯一文档；Rust 侧要求归档恰好一个普通文件条目，含额外目录/文件的归档返回 `UnexpectedEntryCount`。CherryTree 自身写出的容器始终是单文件，与上游实际可打开文件一致。
- **错误密码 vs 损坏**：上游 `p7za_exec` 返回码 `2`（错误）与 `3`（非归档）可区分，但密码错误与数据损坏均归为 `2`；Rust 同样合并为 `BadPasswordOrCorrupt`，非 7z 单独为 `NotArchive`。
- **输出字节**：T1.5 不重写/不修复解包后的 `.ctb`/`.ctd`；解密后的文档原样交给 T1.2/T1.3 只读加载器处理。

### 8.2 下游约束

- **T1.6**：多文件目录读取独立实现，不复用加密容器路径；`load_encrypted` 只接受 `.ctx/.ctz`。
- **T1.7**：全量 fixtures compare 可将 `.ctx/.ctz` 纳入；建议独立真值路径：外部 `7za`/独立解包结果（或 fixture 明文哈希表）对照 `extract_encrypted` 字节与 `load_encrypted` 文档；加密 fixture 的口令由测试常量 `7zr` 提供，不写进生产 API 默认值。
- **T2.3**：写路径复用 `sevenz-rust2` 时需启用 `compress` 特性并确认 `AesEncoderOptions`/LZMA2 参数与上游 `p7za_archive`（`-m0=LZMA2:d64k:fb32 -ms=8m`）互读；写出的容器必须为单条目、内层扩展名与容器匹配，并由原版 `cherrytree` CLI 打开验证（R3 决策门）。
- **T2.4**：往返测试需覆盖 `save(load_encrypted(...))` 语义一致；不得把 `extract_encrypted` 的内存字节直接视为已通过原版兼容验证。
- **UI 密码提示**：空密码/错误密码的重试与取消属于上层（CLI/UI）策略；`ct-storage` 每次调用只尝试一次密码，不缓存口令。

## 9. 验收测试清单

`cargo test -p ct-storage crypt_read --offline --locked` 覆盖：

1. `crypt_read_7zr_ctz_extracts_expected_document`：290 B、条目名、单节点语义与 `storage_kind=Ctz`。
2. `crypt_read_ctx_matches_plaintext_ctb_document`：`test_документ.ctx` 与明文 `.ctb` 的 `Document` 完全相等（`storage_kind=Ctx`）。
3. `crypt_read_ctz_matches_plaintext_ctd_document`：`test_документ.ctz` 解出字节与 `.ctd` 逐字节相同，`Document` 完全相等（`storage_kind=Ctz`）。
4. `crypt_read_wrong_password_fails_without_document`：三份 fixture 错误口令均 `BadPasswordOrCorrupt`。
5. `crypt_read_empty_password_requires_password`：空口令 → `PasswordRequired`。
6. `crypt_read_rejects_unsupported_extension_before_io`、`crypt_read_rejects_missing_file_as_io_error`、`crypt_read_rejects_non_archive_bytes`、`crypt_read_rejects_inner_extension_mismatch`、`crypt_read_container_kind_is_case_insensitive`：错误与边界契约。