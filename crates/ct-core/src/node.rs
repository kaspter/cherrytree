//! Node metadata shared by SQLite and XML storage formats.

use crate::bits::{IsRichtxtBits, IsRoBits, LevelBits, Rgb24};

/// Syntax identifier used by CherryTree for rich-text nodes.
pub const RICH_TEXT_SYNTAX: &str = "custom-colors";
/// Syntax identifier used by CherryTree for plain-text nodes.
pub const PLAIN_TEXT_SYNTAX: &str = "plain-text";

/// Semantic node metadata, independent of its storage encoding.
///
/// These are the 14 semantic metadata fields corresponding to the upstream
/// `CtNodeData` fields and the SQLite `node` columns after decoding the three
/// bitfields (`is_ro`, `is_richtxt`, `level`). The node id is the map key in
/// [`crate::NodeTree`], shared-master placement is stored on
/// [`crate::NodeEntry`], and node text/anchored objects live in
/// [`crate::NodeContent`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeData {
    /// Node title (`node.name` / XML `name`).
    pub name: String,
    /// Syntax highlighting language (`node.syntax` / XML `prog_lang`).
    pub syntax: String,
    /// Comma-separated tag string (`node.tags` / XML `tags`).
    pub tags: String,
    /// `is_ro` bit 0 / XML `readonly`.
    pub is_readonly: bool,
    /// `is_ro >> 1` / XML `custom_icon_id`; `0` means no custom icon.
    pub custom_icon_id: u32,
    /// `is_richtxt` bit 1 / XML `is_bold`.
    pub is_bold: bool,
    /// `is_richtxt` bit 27 / XML `is_italic`.
    pub is_italic: bool,
    /// `is_richtxt` bit 28 / XML `is_underline`.
    pub is_underline: bool,
    /// `is_richtxt` bit 29 / XML `is_strikethrough`.
    pub is_strikethrough: bool,
    /// `level` bit 0 / XML `nosearch_me`.
    pub exclude_me_from_search: bool,
    /// `level` bit 1 / XML `nosearch_ch`.
    pub exclude_children_from_search: bool,
    /// `is_richtxt` bits 2..27 (`foreground_set` + RGB24) / XML `foreground`.
    ///
    /// `None` means the foreground-set bit is clear; `Some(Rgb24(0))` is an
    /// explicitly selected black foreground.
    pub foreground_rgb24: Option<Rgb24>,
    /// Creation time, Unix seconds (`node.ts_creation` / XML `ts_creation`).
    pub ts_creation: i64,
    /// Last-save time, Unix seconds (`node.ts_lastsave` / XML `ts_lastsave`).
    pub ts_last_save: i64,
}

impl NodeData {
    /// Create metadata with all fields at defaults and the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Whether the node uses rich-text syntax (`custom-colors`).
    pub fn is_rich_text(&self) -> bool {
        self.syntax == RICH_TEXT_SYNTAX
    }

    /// Encode the `node.is_ro` bitfield.
    pub fn is_ro_bits(&self) -> IsRoBits {
        IsRoBits::from_parts(self.is_readonly, self.custom_icon_id)
    }

    /// Encode the `node.is_richtxt` bitfield.
    pub fn is_richtxt_bits(&self) -> IsRichtxtBits {
        IsRichtxtBits::from_parts(
            self.is_rich_text(),
            self.is_bold,
            self.foreground_rgb24,
            self.is_italic,
            self.is_underline,
            self.is_strikethrough,
        )
    }

    /// Encode the `node.level` bitfield.
    pub fn level_bits(&self) -> LevelBits {
        LevelBits::from_parts(
            self.exclude_me_from_search,
            self.exclude_children_from_search,
        )
    }

    /// Decode and apply the `node.is_ro` bitfield.
    pub fn apply_is_ro_bits(&mut self, bits: IsRoBits) {
        self.is_readonly = bits.is_readonly();
        self.custom_icon_id = bits.custom_icon_id();
    }

    /// Decode and apply the `node.is_richtxt` bitfield.
    ///
    /// `syntax` is not modified: the rich bit is derived from `syntax ==
    /// "custom-colors"` when encoding, so storage readers must set `syntax`
    /// and then apply the decoded flags.
    pub fn apply_is_richtxt_bits(&mut self, bits: IsRichtxtBits) {
        self.is_bold = bits.is_bold();
        self.foreground_rgb24 = bits.foreground_rgb24();
        self.is_italic = bits.is_italic();
        self.is_underline = bits.is_underline();
        self.is_strikethrough = bits.is_strikethrough();
    }

    /// Decode and apply the `node.level` bitfield.
    pub fn apply_level_bits(&mut self, bits: LevelBits) {
        self.exclude_me_from_search = bits.exclude_me_from_search();
        self.exclude_children_from_search = bits.exclude_children_from_search();
    }
}

#[cfg(test)]
mod tests {
    use super::{NodeData, PLAIN_TEXT_SYNTAX, RICH_TEXT_SYNTAX};
    use crate::bits::{IsRichtxtBits, IsRoBits, LevelBits, Rgb24};

    #[test]
    fn new_sets_name_and_defaults() {
        let data = NodeData::new("Node 1");
        assert_eq!(data.name, "Node 1");
        assert_eq!(data.syntax, "");
        assert_eq!(data.tags, "");
        assert!(!data.is_readonly);
        assert_eq!(data.custom_icon_id, 0);
        assert!(!data.is_bold);
        assert!(!data.is_italic);
        assert!(!data.is_underline);
        assert!(!data.is_strikethrough);
        assert!(!data.exclude_me_from_search);
        assert!(!data.exclude_children_from_search);
        assert_eq!(data.foreground_rgb24, None);
        assert_eq!(data.ts_creation, 0);
        assert_eq!(data.ts_last_save, 0);
        assert!(!data.is_rich_text());
    }

    #[test]
    fn is_rich_text_tracks_syntax_identifier() {
        let mut data = NodeData::new("n");
        assert!(!data.is_rich_text());
        data.syntax = RICH_TEXT_SYNTAX.to_owned();
        assert!(data.is_rich_text());
        assert_eq!(
            data.is_richtxt_bits().bits() & IsRichtxtBits::IS_RICH.bits(),
            1
        );
        data.syntax = PLAIN_TEXT_SYNTAX.to_owned();
        assert!(!data.is_rich_text());
        assert_eq!(
            data.is_richtxt_bits().bits() & IsRichtxtBits::IS_RICH.bits(),
            0
        );
    }

    #[test]
    fn fixture_node4_bits_roundtrip() {
        let mut data = NodeData::new("node4");
        data.syntax = RICH_TEXT_SYNTAX.to_owned();
        data.is_bold = true;
        data.foreground_rgb24 = Some(Rgb24::from_masked(0xFF_0000));
        assert_eq!(data.is_richtxt_bits().bits(), 133_693_447);

        let mut decoded = NodeData::new("node4");
        decoded.syntax = RICH_TEXT_SYNTAX.to_owned();
        decoded.apply_is_ro_bits(IsRoBits::from_bits_retain(91));
        decoded.apply_is_richtxt_bits(IsRichtxtBits::from_bits_retain(133_693_447));
        assert!(decoded.is_readonly);
        assert_eq!(decoded.custom_icon_id, 45);
        assert!(decoded.is_bold);
        assert_eq!(
            decoded.foreground_rgb24,
            Some(Rgb24::from_masked(0xFF_0000))
        );
        assert!(!decoded.is_italic);
        assert_eq!(decoded.is_ro_bits().bits(), 91);
        assert_eq!(decoded.is_richtxt_bits().bits(), 133_693_447);
    }

    #[test]
    fn level_bits_roundtrip() {
        let mut data = NodeData::new("n");
        data.exclude_me_from_search = true;
        data.exclude_children_from_search = true;
        assert_eq!(data.level_bits().bits(), 3);
        let mut decoded = NodeData::new("n");
        decoded.apply_level_bits(LevelBits::from_bits_retain(2));
        assert!(!decoded.exclude_me_from_search);
        assert!(decoded.exclude_children_from_search);
        assert_eq!(decoded.level_bits().bits(), 2);
    }

    #[test]
    fn rich_flag_is_derived_only_from_syntax() {
        let bits = IsRichtxtBits::from_bits_retain(1);
        let mut data = NodeData::new("n");
        data.syntax = PLAIN_TEXT_SYNTAX.to_owned();
        data.apply_is_richtxt_bits(bits);
        assert!(!data.is_rich_text());
        assert_eq!(data.is_richtxt_bits().bits() & 1, 0);
    }
}
