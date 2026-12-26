//! Structured parsing / serialization of the `link` property value.
//!
//! Upstream semantics follow `CtMiscUtil::get_link_entry_from_property` /
//! `get_link_property_from_entry` (`src/ct/ct_misc_utils.cc`, 367–440):
//! the value starts with one of four prefixes (`webs`, `node`, `fold`, `file`),
//! separated from the payload by a single space. Unrecognised, incomplete or
//! malformed values fall back to [`LinkTarget::Unknown`] without panicking.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;

/// A resolved link target stored in a span's `link` attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// Web URL (`webs <url>`); only the second space-separated token is kept
    /// (up to the next ASCII space), and control characters below `0x20` are
    /// stripped.
    Webs {
        /// URL with control characters below `0x20` removed.
        url: String,
    },
    /// Internal node link (`node <id>[ <anchor…>]`); the anchor may contain
    /// spaces and is `None` when absent or empty.
    Node {
        /// Signed decimal node id.
        node_id: i64,
        /// Optional anchor name verbatim from the markup.
        anchor: Option<String>,
    },
    /// Embedded file link (`file <base64>`); ASCII whitespace in the payload
    /// is stripped before standard base64 decoding.
    File {
        /// Decoded path bytes (UTF-8 text on upstream platforms).
        path: Vec<u8>,
    },
    /// Folder link (`fold <base64>`); ASCII whitespace in the payload is
    /// stripped before standard base64 decoding.
    Fold {
        /// Decoded folder path bytes.
        path: Vec<u8>,
    },
    /// Any value that does not match a known prefix or failed to parse; the
    /// original raw string is preserved unchanged.
    Unknown(String),
}

impl LinkTarget {
    /// Parse a raw link property value into a structured target.
    ///
    /// Classification is case-sensitive on the prefix. A missing space, an
    /// unknown prefix, a non-numeric node id, or a malformed base64 payload
    /// all yield [`LinkTarget::Unknown`] carrying the original `raw`.
    pub fn parse(raw: &str) -> Self {
        let Some(space) = raw.find(' ') else {
            return Self::Unknown(raw.to_owned());
        };
        let prefix = &raw[..space];
        let payload = raw[space + 1..].to_owned();

        match prefix {
            "webs" => {
                // Upstream keeps only the second space-separated token.
                let first_token = payload.split(' ').next().unwrap_or("");
                let cleaned: String = first_token.chars().filter(|ch| *ch >= '\u{20}').collect();
                if cleaned.is_empty() {
                    Self::Unknown(raw.to_owned())
                } else {
                    Self::Webs { url: cleaned }
                }
            }
            "node" => {
                let mut fields = payload.splitn(2, ' ');
                let Some(id_field) = fields.next() else {
                    return Self::Unknown(raw.to_owned());
                };
                let Ok(node_id) = id_field.parse::<i64>() else {
                    return Self::Unknown(raw.to_owned());
                };
                let anchor = match fields.next() {
                    Some(anchor) if !anchor.is_empty() => Some(anchor.to_owned()),
                    _ => None,
                };
                Self::Node { node_id, anchor }
            }
            "file" | "fold" => {
                // Upstream decodes the payload verbatim; be liberal about ASCII
                // whitespace (e.g. line wraps) by stripping it before decoding.
                let stripped: String = payload
                    .chars()
                    .filter(|ch| !ch.is_ascii_whitespace())
                    .collect();
                let decoded = BASE64_STANDARD
                    .decode(stripped.as_bytes())
                    .ok()
                    .filter(|bytes| !bytes.is_empty());
                match decoded {
                    Some(path) if prefix == "file" => Self::File { path },
                    Some(path) => Self::Fold { path },
                    None => Self::Unknown(raw.to_owned()),
                }
            }
            _ => Self::Unknown(raw.to_owned()),
        }
    }

    /// Serialize the target back into the canonical markup property value.
    ///
    /// [`LinkTarget::Unknown`] returns the original raw string verbatim;
    /// known variants are emitted as `<prefix> <payload>` with the file/fold
    /// payload encoded with standard base64 (padding included).
    pub fn to_raw(&self) -> String {
        match self {
            Self::Webs { url } => format!("webs {url}"),
            Self::Node { node_id, anchor } => match anchor {
                Some(anchor) => format!("node {node_id} {anchor}"),
                None => format!("node {node_id}"),
            },
            Self::File { path } => {
                format!("file {}", BASE64_STANDARD.encode(path))
            }
            Self::Fold { path } => {
                format!("fold {}", BASE64_STANDARD.encode(path))
            }
            Self::Unknown(raw) => raw.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LinkTarget;

    #[test]
    fn parses_webs_url_and_strips_control_chars() {
        let target = LinkTarget::parse("webs http://www.ansa.it");
        assert_eq!(
            target,
            LinkTarget::Webs {
                url: "http://www.ansa.it".to_owned()
            }
        );

        // Only the second space-separated token is kept.
        let target = LinkTarget::parse("webs http://example.com/a b");
        assert_eq!(
            target,
            LinkTarget::Webs {
                url: "http://example.com/a".to_owned()
            }
        );

        // Trailing control characters are stripped.
        let target = LinkTarget::parse("webs http://example.com/\n\t");
        assert_eq!(
            target,
            LinkTarget::Webs {
                url: "http://example.com/".to_owned()
            }
        );

        // Empty payload (whitespace only) falls back to Unknown.
        assert_eq!(
            LinkTarget::parse("webs \n"),
            LinkTarget::Unknown("webs \n".to_owned())
        );
        assert_eq!(
            LinkTarget::parse("webs   "),
            LinkTarget::Unknown("webs   ".to_owned())
        );
    }

    #[test]
    fn parses_node_links_with_and_without_anchor() {
        assert_eq!(
            LinkTarget::parse("node 4"),
            LinkTarget::Node {
                node_id: 4,
                anchor: None,
            }
        );
        assert_eq!(
            LinkTarget::parse("node 5 йцукенгшщз"),
            LinkTarget::Node {
                node_id: 5,
                anchor: Some("йцукенгшщз".to_owned()),
            }
        );
        // Anchor may contain spaces; only the first space separates the id.
        assert_eq!(
            LinkTarget::parse("node 12 a b c"),
            LinkTarget::Node {
                node_id: 12,
                anchor: Some("a b c".to_owned()),
            }
        );
        // Negative ids are accepted as signed decimal.
        assert_eq!(
            LinkTarget::parse("node -7"),
            LinkTarget::Node {
                node_id: -7,
                anchor: None,
            }
        );
        assert_eq!(
            LinkTarget::parse("node abc"),
            LinkTarget::Unknown("node abc".to_owned())
        );
        assert_eq!(
            LinkTarget::parse("node"),
            LinkTarget::Unknown("node".to_owned())
        );
    }

    #[test]
    fn parses_file_and_fold_base64() {
        assert_eq!(
            LinkTarget::parse("fold L2V0Yw=="),
            LinkTarget::Fold {
                path: b"/etc".to_vec()
            }
        );
        assert_eq!(
            LinkTarget::parse("file L2V0Yy9mc3RhYg=="),
            LinkTarget::File {
                path: b"/etc/fstab".to_vec()
            }
        );
        // ASCII whitespace inside the payload is stripped before decoding.
        assert_eq!(
            LinkTarget::parse("file L2V0\nYy9mc3RhYg=="),
            LinkTarget::File {
                path: b"/etc/fstab".to_vec()
            }
        );
        // Malformed base64 falls back to Unknown.
        assert_eq!(
            LinkTarget::parse("file !!!not-base64!!!"),
            LinkTarget::Unknown("file !!!not-base64!!!".to_owned())
        );
        // Empty or whitespace-only payload falls back to Unknown.
        assert_eq!(
            LinkTarget::parse("file "),
            LinkTarget::Unknown("file ".to_owned())
        );
        assert_eq!(
            LinkTarget::parse("file   \n\t"),
            LinkTarget::Unknown("file   \n\t".to_owned())
        );
        assert_eq!(
            LinkTarget::parse("fold"),
            LinkTarget::Unknown("fold".to_owned())
        );
    }

    #[test]
    fn unknown_prefixes_and_malformed_values_are_preserved() {
        assert_eq!(
            LinkTarget::parse("nod 4"),
            LinkTarget::Unknown("nod 4".to_owned())
        );
        assert_eq!(
            LinkTarget::parse("Webs http://x"),
            LinkTarget::Unknown("Webs http://x".to_owned())
        );
        assert_eq!(
            LinkTarget::parse("just a plain string"),
            LinkTarget::Unknown("just a plain string".to_owned())
        );
        assert_eq!(LinkTarget::parse(""), LinkTarget::Unknown(String::new()));
    }

    #[test]
    fn to_raw_round_trips_known_targets() {
        for raw in [
            "webs http://www.ansa.it",
            "node 4",
            "node 5 йцукенгшщз",
            "node 12 a b c",
            "fold L2V0Yw==",
            "file L2V0Yy9mc3RhYg==",
        ] {
            let target = LinkTarget::parse(raw);
            assert_eq!(target.to_raw(), raw);
        }
        assert_eq!(
            LinkTarget::Unknown("whatever we had".to_owned()).to_raw(),
            "whatever we had"
        );
    }
}
