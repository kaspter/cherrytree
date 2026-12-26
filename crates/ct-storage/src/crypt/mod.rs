//! CherryTree encrypted `.ctx` / `.ctz` container support (T1.5 reader, T2.3 writer).

pub mod read;
pub mod write;

pub use read::{
    CryptContainerKind, CryptError, CryptLoadResult, ExtractedCrypt, MAX_DECODER_MEMORY_KIB,
    MAX_EXTRACTED_BYTES, container_kind_for_path, extract_encrypted, load_encrypted,
};
pub use write::{CryptWriteError, save_encrypted};
