#![forbid(unsafe_code)]

//! Node and content search and replace (spec `docs/rust/spec/search.md`).
//!
//! Pure in-memory headless library: inputs a `ct_core::Document`, returns
//! matches or applies replacements; no filesystem, clock, network, GUI, or
//! `unsafe` code.

mod matching;
mod options;
mod replace;
#[cfg(test)]
mod tests;

pub use matching::{
    MatchField, MatchLocation, SearchError, SearchMatch, count_matches, find_matches,
};
pub use options::SearchOptions;
pub use replace::{ReplaceReport, replace_all, replace_one};
