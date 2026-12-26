//! Read-only CherryTree encrypted container loader (T1.5).

pub mod read;

pub use read::{
    CryptContainerKind, CryptError, CryptLoadResult, ExtractedCrypt, MAX_DECODER_MEMORY_KIB,
    MAX_EXTRACTED_BYTES, container_kind_for_path, extract_encrypted, load_encrypted,
};
