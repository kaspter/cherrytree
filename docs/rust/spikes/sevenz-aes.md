# Spike：`.ctx` / `.ctz` 7z AES 解包候选库

- 日期：2026-12-27
- 结论：采用 **`sevenz-rust2 = "=0.30.0"`**，启用 `default-features = false, features = ["aes256"]`；不采用 `sevenz-rust 0.6.1`。
- 关联任务：T1.5（读取）、T2.3（写出阶段再评估压缩特性与上游互读）

## 1. 目标与判据

验证纯 Rust 7z 实现对 CherryTree 加密容器（上游 `CtP7zaIface::p7za_extract` 使用 7-Zip `7zAES` 加密、LZMA2 压缩）的支持能力，判据：

1. 能以密码 `7zr` 解包三份上游加密 fixture：`7zr.ctz`、`test_документ.ctx`、`test_документ.ctz`；
2. 错误密码失败且不产出文件/不 panic；
3. 候选依赖可在工作区 Rust 1.101.0、`edition 2024`、`#![forbid(unsafe_code)]` 下编译，许可证兼容 GPL-3.0；
4. 能覆盖后续 T2.3 写出的候选路径（本 spike 只做只读验证）。

## 2. 候选版本与许可

| crate | 版本 | 许可证 | MSRV | 默认特性 | AES 特性 |
| --- | --- | --- | --- | --- | --- |
| `sevenz-rust` | 0.6.1 | Apache-2.0 | 1.70.0 | `compress` | `aes`、`aes256`、`cbc`、`rand` |
| `sevenz-rust2` | 0.30.0 | Apache-2.0 | 1.93 | `aes256,bzip2,compress,ppmd,util` | `aes256 = [aes, cbc, getrandom, sha2]` |

两者均为 Apache-2.0，与本项目 GPL-3.0-or-later 兼容；`sevenz-rust2` 是 `sevenz-rust` 的持续维护 fork（crate 描述与仓库）。`sevenz-rust2 0.30.0` 使用 `sha2 0.11`，与工作区已锁定的 `sha2 = 0.11.3` 同一 major；`sevenz-rust 0.6.1` 依赖 `sha2 0.10`，会在 `Cargo.lock` 引入重复的 `sha2 0.10.9`。

## 3. 复现命令

在 gitignored 的 `out/t15-spike/` 临时工程中分别以依赖别名引入两个 crate（不改仓库 `Cargo.toml`/`Cargo.lock`）：

```toml
sevenz_rust_old = { package = "sevenz-rust", version = "=0.6.1", features = ["aes256"] }
sevenz_rust2 = { package = "sevenz-rust2", version = "=0.30.0", default-features = false, features = ["aes256"] }
```

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd out/t15-spike && cargo run --release
```

测试数据：`crates/ct-testkit/fixtures/{7zr.ctz,test_документ.ctx,test_документ.ctz}`；密码来自上游 `tests/tests_common.h` 的 `UT::testPassword = "7zr"`；错误密码为 `wrongpassword`。

## 4. 实测结果

### 4.1 编译与特性门

- `sevenz-rust 0.6.1` 设 `default-features = false, features = ["aes256"]`：**编译失败**（`error[E0432]`）：
  - `src/aes256sha256.rs:7` 无条件 `use lzma_rust::CountingWriter;`，该符号仅在 `compress`（`lzma-rust/encoder`）特性开启时存在；
  - `src/method_options.rs:5` 无条件 `use crate::aes256sha256::AesEncoderOptions;`，同样受 `compress` 门控。
  - 即只读场景也必须开启默认 `compress` 才能编译。
- `sevenz-rust 0.6.1` 开启 `compress` + `aes256`：编译通过，三份 fixture 正确密码均解包成功。
- `sevenz-rust2 0.30.0` 仅 `default-features = false, features = ["aes256"]`：编译通过，三份 fixture 正确密码均解包成功；只读不需要 `util`/`compress`/`bzip2`/`ppmd`。

### 4.2 三份加密 fixture（正确密码 `7zr`）

归档均由 `ArchiveReader::open` + `for_each_entries` 读取，条目数与声明大小在解包前可见：

| 容器 | 条目（唯一） | 声明/解出字节 | 解出 SHA-256 | 与明文 fixture 关系 |
| --- | --- | --- | --- | --- |
| `7zr.ctz`（356 B） | `7zr.ctd` | 290 | `0dfe76f49fe284c9ac3d53fc41cc15abfb92c55d09d2367c3ba450d807a4756a` | 无同名明文 fixture；XML 为 `<cherrytree>` + 单节点 `NodeName` / `NodeContent`（上游 `P7zaIfaceMisc` 断言） |
| `test_документ.ctx`（5050 B） | `test_документ.ctb` | 40960 | `a409cff38371b79cbf3852822b6ae1d26f5174495ff82e6aef891214e10bcd21` | 与明文 `test_документ.ctb`（45056 B，SHA-256 `12f3984816cfbe7a11289960c444c34002b4c996fb29d042ecd0b57037e37351`）**语义一致**：逐表逐单元对比仅 `children.master_id` 8 行为 SQL `NULL` vs `0`，其余 `node` 9 行、`children` 10 行、`bookmark` 2 行、`codebox` 1 行、`grid` 2 行、`image` 4 行完全相同；模型映射中 `NULL`/`0` 均归一为“非共享” |
| `test_документ.ctz`（4698 B） | `test_документ.ctd` | 10544 | `e5375123946f86df14462ff3b18e27ae65ac2692582c9c5aa7695eed3b42b1ec` | 与明文 `test_документ.ctd`（10544 B，同 SHA-256）**逐字节相同** |

两个候选库在正确密码下解出的条目字节、长度与 SHA-256 完全一致。

### 4.3 错误密码行为

| 容器 | `sevenz-rust 0.6.1` | `sevenz-rust2 0.30.0` |
| --- | --- | --- |
| `7zr.ctz` | `MaybeBadPassword(Custom { kind: InvalidInput, error: "range decoder first byte is 0" })` | `MaybeBadPassword(Custom { kind: InvalidInput, error: "range decoder first byte is not zero" })` |
| `test_документ.ctx` | `MaybeBadPassword(Custom { kind: InvalidInput, error: "Corrupted input data (LZMA2:4)" })` | `MaybeBadPassword(Error { kind: UnexpectedEof, message: "failed to fill whole buffer" })` |
| `test_документ.ctz` | `MaybeBadPassword(Custom { kind: InvalidInput, error: "Corrupted input data (LZMA2:0)" })` | `MaybeBadPassword(Custom { kind: InvalidData, error: "invalid LZMA2 control byte: 17" })` |

错误密码在读取条目流时失败，错误类型均为 `MaybeBadPassword`（与归档损坏/校验失败共用，无法仅凭错误可靠区分密码错误与密文损坏）；`ArchiveReader::open` 对这三份“仅内容加密、头部未加密”的归档仍可读出条目元数据，因此实现必须在读流阶段捕获错误且不得返回部分数据。`for_each_entries` 回调读入内存可避免任何磁盘临时文件残留。

### 4.4 其他能力核对

- `sevenz-rust2 0.30.0` 公开 `ArchiveReader::open` / `new_with_memory_limit`、`for_each_entries`、`Archive::files`、`Archive::is_file_encrypted`；默认解码内存上限为 `usize::MAX / 1024`（实际不限），实现应显式设置内存上限与解压输出上限。
- 写侧：`sevenz-rust2` 有 `encoder` / `encoder_options` / `AesEncoderOptions`（需要后续启用 `compress` 特性）；与上游 `7za` 的互读兼容性未在本 spike 验证，留待 T2.3 通过原版 CLI 实测，不在 T1.5 启用压缩特性。

## 5. 决策

1. **采用 `sevenz-rust2 = "=0.30.0"`，features 仅 `aes256`**：正确解包三份 fixture、错误密码安全失败、依赖较新且 `sha2` 与工作区统一、只读构建面最小。
2. **不采用 `sevenz-rust 0.6.1`**：仅开 `aes256` 无法编译，必须拖入写侧 `compress` 依赖；且 `sha2 0.10` 造成重复依赖。
3. **T1.5 实现约束**：`ArchiveReader` 内存解包（不落盘条目路径）、只接受单一普通文件条目、校验内层扩展名、设置解码内存与输出上限；`.ctx` 的 `ctb` 解析通过 `tempfile::NamedTempFile` 短暂落盘到匿名临时文件（自动清理），`.ctz` 直接 `parse_ctd_bytes`。
4. **风险（转 T2.3）**：`sevenz-rust2` 写出的 LZMA2/AES 归档是否被上游 `7za` 接受，需在 T2.3 用原版 CLI 打开测试；若失败按 R3 决策门评估备选，不影响本任务只读结论。