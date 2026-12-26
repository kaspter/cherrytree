//! CherryTree `.ctd` XML loader (T1.3) and writer (T2.2).

pub mod read;
pub mod write;

mod write_anchors;

#[cfg(test)]
mod write_tests;

pub use read::{
    CtdError, CtdLoadResult, RawXmlAttribute, RawXmlDocument, RawXmlElement, RawXmlNode, load_ctd,
    parse_ctd_bytes, parse_ctd_str,
};
pub use write::{CtdWriteError, render_ctd, save_ctd};
