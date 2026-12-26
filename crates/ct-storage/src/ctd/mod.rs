//! Read-only CherryTree `.ctd` XML loader (T1.3).

pub mod read;

pub use read::{
    CtdError, CtdLoadResult, RawXmlAttribute, RawXmlDocument, RawXmlElement, RawXmlNode, load_ctd,
    parse_ctd_bytes, parse_ctd_str,
};
