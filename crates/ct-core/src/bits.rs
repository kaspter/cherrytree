//! Bitfield codecs used by upstream SQLite columns and XML attributes.
//!
//! The layouts are frozen by `docs/rust/spec/core-model.md`. Unknown/reserved
//! bits are preserved by `from_bits_retain`/`bits()` round-trips.

use bitflags::bitflags;

/// 24-bit RGB color as stored in `is_richtxt[3..27]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rgb24(u32);

impl Rgb24 {
    /// Largest valid 24-bit RGB value (`0x00FF_FFFF`).
    pub const MAX: u32 = 0x00FF_FFFF;

    /// Create an RGB24 value if `value` fits in 24 bits.
    pub const fn from_rgb24(value: u32) -> Option<Self> {
        if value <= Self::MAX {
            Some(Self(value))
        } else {
            None
        }
    }

    /// Create an RGB24 value after masking to 24 bits.
    pub const fn from_masked(value: u32) -> Self {
        Self(value & Self::MAX)
    }

    /// Return the packed `0xRRGGBB` value.
    pub const fn value(self) -> u32 {
        self.0
    }

    /// Format as lowercase `#rrggbb`.
    pub fn to_hex_string(self) -> String {
        format!("#{:06x}", self.0)
    }
}

impl From<Rgb24> for u32 {
    fn from(rgb: Rgb24) -> Self {
        rgb.value()
    }
}

bitflags! {
    /// `node.is_ro` bitfield: `[ custom_icon_id | is_readonly ]`.
    ///
    /// - bit 0: `is_readonly`
    /// - bits 1..: `custom_icon_id` (`raw >> 1`, truncated to `u32` as upstream
    ///   stores it in `guint32`)
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub struct IsRoBits: u64 {
        /// Bit 0: the node is read-only.
        const IS_READONLY = 1 << 0;
    }
}

impl IsRoBits {
    /// Encode `is_readonly` and `custom_icon_id` into the SQLite/XML value.
    pub fn from_parts(is_readonly: bool, custom_icon_id: u32) -> Self {
        let raw = (u64::from(custom_icon_id) << 1) | u64::from(is_readonly);
        Self::from_bits_retain(raw)
    }

    /// Decode bit 0.
    pub fn is_readonly(self) -> bool {
        self.contains(Self::IS_READONLY)
    }

    /// Decode `custom_icon_id = raw >> 1`.
    pub fn custom_icon_id(self) -> u32 {
        (self.bits() >> 1) as u32
    }
}

bitflags! {
    /// `node.is_richtxt` bitfield:
    /// `[ is_strikethrough | is_underline | is_italic | foreground_rgb24 |
    ///    foreground_set | is_bold | is_rich ]`.
    ///
    /// - bit 0: `is_rich` (`syntax == "custom-colors"`)
    /// - bit 1: `is_bold`
    /// - bit 2: `foreground_set`
    /// - bits 3..27: `foreground_rgb24` (`(raw >> 3) & 0x00FF_FFFF`)
    /// - bit 27: `is_italic`
    /// - bit 28: `is_underline`
    /// - bit 29: `is_strikethrough`
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub struct IsRichtxtBits: u32 {
        /// Bit 0: rich-text syntax (`custom-colors`).
        const IS_RICH = 1 << 0;
        /// Bit 1: node-level bold.
        const IS_BOLD = 1 << 1;
        /// Bit 2: foreground color is set.
        const FOREGROUND_SET = 1 << 2;
        /// Bit 27: node-level italic.
        const IS_ITALIC = 1 << 27;
        /// Bit 28: node-level underline.
        const IS_UNDERLINE = 1 << 28;
        /// Bit 29: node-level strikethrough.
        const IS_STRIKETHROUGH = 1 << 29;
    }
}

impl IsRichtxtBits {
    /// Encode node-level rich-text flags and foreground color.
    pub fn from_parts(
        is_rich: bool,
        is_bold: bool,
        foreground_rgb24: Option<Rgb24>,
        is_italic: bool,
        is_underline: bool,
        is_strikethrough: bool,
    ) -> Self {
        let mut bits = Self::empty();
        bits.set(Self::IS_RICH, is_rich);
        bits.set(Self::IS_BOLD, is_bold);
        bits.set(Self::IS_ITALIC, is_italic);
        bits.set(Self::IS_UNDERLINE, is_underline);
        bits.set(Self::IS_STRIKETHROUGH, is_strikethrough);
        if let Some(rgb) = foreground_rgb24 {
            bits.insert(Self::FOREGROUND_SET);
            bits.insert(Self::from_bits_retain(rgb.value() << 3));
        }
        bits
    }

    /// Decode bit 0 (`syntax == "custom-colors"`).
    pub fn is_rich(self) -> bool {
        self.contains(Self::IS_RICH)
    }

    /// Decode bit 1.
    pub fn is_bold(self) -> bool {
        self.contains(Self::IS_BOLD)
    }

    /// Decode bit 2 and bits 3..27.
    pub fn foreground_rgb24(self) -> Option<Rgb24> {
        if self.contains(Self::FOREGROUND_SET) {
            Some(Rgb24::from_masked((self.bits() >> 3) & Rgb24::MAX))
        } else {
            None
        }
    }

    /// Decode bit 27.
    pub fn is_italic(self) -> bool {
        self.contains(Self::IS_ITALIC)
    }

    /// Decode bit 28.
    pub fn is_underline(self) -> bool {
        self.contains(Self::IS_UNDERLINE)
    }

    /// Decode bit 29.
    pub fn is_strikethrough(self) -> bool {
        self.contains(Self::IS_STRIKETHROUGH)
    }
}

bitflags! {
    /// `node.level` bitfield: `[ ... | exclude_child_from_search | exclude_me_from_search ]`.
    ///
    /// - bit 0: `exclude_me_from_search`
    /// - bit 1: `exclude_children_from_search`
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub struct LevelBits: u32 {
        /// Bit 0: exclude this node from search.
        const EXCLUDE_ME_FROM_SEARCH = 1 << 0;
        /// Bit 1: exclude this node's children from search.
        const EXCLUDE_CHILDREN_FROM_SEARCH = 1 << 1;
    }
}

impl LevelBits {
    /// Encode both search-exclusion flags.
    pub fn from_parts(exclude_me_from_search: bool, exclude_children_from_search: bool) -> Self {
        let mut bits = Self::empty();
        bits.set(Self::EXCLUDE_ME_FROM_SEARCH, exclude_me_from_search);
        bits.set(
            Self::EXCLUDE_CHILDREN_FROM_SEARCH,
            exclude_children_from_search,
        );
        bits
    }

    /// Decode bit 0.
    pub fn exclude_me_from_search(self) -> bool {
        self.contains(Self::EXCLUDE_ME_FROM_SEARCH)
    }

    /// Decode bit 1.
    pub fn exclude_children_from_search(self) -> bool {
        self.contains(Self::EXCLUDE_CHILDREN_FROM_SEARCH)
    }
}

#[cfg(test)]
mod tests {
    use super::{IsRichtxtBits, IsRoBits, LevelBits, Rgb24};

    #[test]
    fn rgb24_validates_and_formats() {
        assert_eq!(Rgb24::from_rgb24(0xFF_FF_FF).unwrap().value(), 0xFF_FF_FF);
        assert_eq!(Rgb24::from_rgb24(0x100_0000), None);
        assert_eq!(Rgb24::from_masked(0x1FF_0000).value(), 0xFF_0000);
        assert_eq!(
            Rgb24::from_rgb24(0x00_12_ab).unwrap().to_hex_string(),
            "#0012ab"
        );
    }

    #[test]
    fn is_ro_decodes_fixture_node4() {
        // fixture test_документ.ctb node 4: is_ro = 91 -> readonly + icon 45
        let bits = IsRoBits::from_bits_retain(91);
        assert!(bits.is_readonly());
        assert_eq!(bits.custom_icon_id(), 45);
        assert_eq!(bits.bits(), 91);
        assert_eq!(IsRoBits::from_parts(true, 45).bits(), 91);
    }

    #[test]
    fn is_ro_preserves_high_bits_and_zero() {
        let raw = (0xDEAD_BEEF_u64 << 1) | 1;
        let bits = IsRoBits::from_bits_retain(raw);
        assert!(bits.is_readonly());
        assert_eq!(bits.custom_icon_id(), 0xDEAD_BEEF);
        assert_eq!(bits.bits(), raw);

        let zero = IsRoBits::from_bits_retain(0);
        assert!(!zero.is_readonly());
        assert_eq!(zero.custom_icon_id(), 0);
        assert_eq!(zero.bits(), 0);
    }

    #[test]
    fn is_richtxt_decodes_fixture_node4() {
        // fixture test_документ.ctb node 4: is_richtxt = 133_693_447
        // = 0x07F80007 -> rich, bold, foreground_set, rgb24 0xff0000
        let bits = IsRichtxtBits::from_bits_retain(133_693_447);
        assert!(bits.is_rich());
        assert!(bits.is_bold());
        assert!(!bits.is_italic());
        assert!(!bits.is_underline());
        assert!(!bits.is_strikethrough());
        assert_eq!(bits.foreground_rgb24(), Some(Rgb24::from_masked(0xFF_0000)));
        assert_eq!(bits.bits(), 133_693_447);

        let rebuilt = IsRichtxtBits::from_parts(
            true,
            true,
            Some(Rgb24::from_masked(0xFF_0000)),
            false,
            false,
            false,
        );
        assert_eq!(rebuilt.bits(), 133_693_447);
    }

    #[test]
    fn is_richtxt_encodes_flags_without_foreground() {
        let bits = IsRichtxtBits::from_parts(false, false, None, true, true, true);
        assert_eq!(bits.bits(), (1 << 27) | (1 << 28) | (1 << 29));
        assert!(!bits.is_rich());
        assert!(!bits.is_bold());
        assert_eq!(bits.foreground_rgb24(), None);
        assert!(bits.is_italic());
        assert!(bits.is_underline());
        assert!(bits.is_strikethrough());
    }

    #[test]
    fn is_richtxt_foreground_black_differs_from_unset() {
        let unset = IsRichtxtBits::from_bits_retain(0);
        assert_eq!(unset.foreground_rgb24(), None);

        let black = IsRichtxtBits::from_parts(
            true,
            false,
            Some(Rgb24::from_masked(0)),
            false,
            false,
            false,
        );
        assert_eq!(black.bits(), (1 << 0) | (1 << 2));
        assert_eq!(black.foreground_rgb24(), Some(Rgb24::from_masked(0)));
    }

    #[test]
    fn is_richtxt_retains_unknown_bits() {
        let raw = 0xFFFF_FFFF_u32;
        let bits = IsRichtxtBits::from_bits_retain(raw);
        assert_eq!(bits.bits(), raw);
        assert!(bits.is_rich());
        assert!(bits.is_bold());
        assert!(bits.is_italic());
        assert!(bits.is_underline());
        assert!(bits.is_strikethrough());
    }

    #[test]
    fn level_decodes_fixture_values_and_roundtrips() {
        assert_eq!(LevelBits::from_bits_retain(3).bits(), 3);
        assert!(LevelBits::from_bits_retain(3).exclude_me_from_search());
        assert!(LevelBits::from_bits_retain(3).exclude_children_from_search());

        let only_me = LevelBits::from_bits_retain(1);
        assert!(only_me.exclude_me_from_search());
        assert!(!only_me.exclude_children_from_search());

        let only_children = LevelBits::from_bits_retain(2);
        assert!(!only_children.exclude_me_from_search());
        assert!(only_children.exclude_children_from_search());

        assert_eq!(LevelBits::from_parts(true, true).bits(), 3);
        assert_eq!(LevelBits::from_parts(true, false).bits(), 1);
        assert_eq!(LevelBits::from_parts(false, true).bits(), 2);
        assert_eq!(
            LevelBits::from_parts(true, true),
            LevelBits::from_bits_retain(3)
        );
    }

    #[test]
    fn level_retains_unknown_bits() {
        let raw = 0x8000_0003_u32;
        let bits = LevelBits::from_bits_retain(raw);
        assert_eq!(bits.bits(), raw);
        assert!(bits.exclude_me_from_search());
        assert!(bits.exclude_children_from_search());
    }
}
