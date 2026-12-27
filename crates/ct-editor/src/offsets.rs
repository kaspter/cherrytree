//! Scalar ↔ UTF-16 code unit ↔ UTF-8 byte offset conversion (spec §2.2).
//!
//! Core addresses text by Unicode scalar (`char`) count; the gpui-rich view
//! layer exchanges ranges in UTF-16 code units. This module owns every conversion
//! on the editor side; `ct-core` keeps receiving scalar offsets only.
//!
//! Non-BMP characters (emoji, supplementary ideographs, ZWJ sequences) occupy two
//! UTF-16 code units. A UTF-16 index landing inside either half of a surrogate
//! pair snaps to the enclosing scalar boundary; conversions never report a
//! surrogate half as a valid scalar offset.

/// Number of Unicode scalars in `text`.
#[must_use]
pub fn scalar_len(text: &str) -> usize {
    text.chars().count()
}

/// Number of UTF-16 code units in `text`.
#[must_use]
pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// Convert a scalar offset to a UTF-16 code-unit offset.
///
/// Offsets outside `0..=scalar_len` clamp to the text length.
#[must_use]
pub fn scalar_to_utf16(text: &str, scalar: usize) -> usize {
    let mut units = 0usize;
    let mut remaining = scalar;
    for ch in text.chars() {
        if remaining == 0 {
            break;
        }
        units += ch.len_utf16();
        remaining -= 1;
    }
    units
}

/// Convert a UTF-16 code-unit offset to a scalar offset.
///
/// A code unit inside either half of a surrogate pair maps to the enclosing
/// scalar. Offsets outside `0..=utf16_len` clamp to the text length.
#[must_use]
pub fn utf16_to_scalar(text: &str, utf16: usize) -> usize {
    let mut units = 0usize;
    let mut scalar = 0usize;
    for ch in text.chars() {
        let ch_units = ch.len_utf16();
        if utf16 < units + ch_units {
            return scalar;
        }
        units += ch_units;
        scalar += 1;
    }
    scalar
}

/// Convert a scalar offset to a UTF-8 byte offset.
///
/// Offsets outside `0..=scalar_len` clamp to the text length.
#[must_use]
pub fn scalar_to_byte(text: &str, scalar: usize) -> usize {
    let mut bytes = 0usize;
    let mut remaining = scalar;
    for ch in text.chars() {
        if remaining == 0 {
            break;
        }
        bytes += ch.len_utf8();
        remaining -= 1;
    }
    bytes
}

/// Convert a UTF-8 byte offset to a scalar offset.
///
/// A byte offset inside a multi-byte character snaps to that character's
/// scalar boundary; offsets outside `0..=byte_len` clamp to the end.
#[must_use]
pub fn byte_to_scalar(text: &str, byte: usize) -> usize {
    let mut bytes = 0usize;
    let mut scalar = 0usize;
    for ch in text.chars() {
        let ch_bytes = ch.len_utf8();
        if byte <= bytes {
            break;
        }
        if byte < bytes + ch_bytes {
            return scalar;
        }
        bytes += ch_bytes;
        scalar += 1;
    }
    scalar
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_round_trips() {
        let text = "hello";
        for s in 0..=text.chars().count() {
            let u = scalar_to_utf16(text, s);
            assert_eq!(utf16_to_scalar(text, u), s);
            let b = scalar_to_byte(text, s);
            assert_eq!(byte_to_scalar(text, b), s);
        }
        assert_eq!(utf16_len(text), 5);
    }

    #[test]
    fn non_bmp_surrogate_pair_snaps_to_scalar() {
        // U+1F600 GRINNING FACE: two UTF-16 units, one scalar.
        let text = "a😀b";
        assert_eq!(scalar_len(text), 3);
        assert_eq!(utf16_len(text), 4);
        // Scalar 1 is the emoji; its two UTF-16 halves both map back to scalar 1.
        assert_eq!(scalar_to_utf16(text, 1), 1);
        assert_eq!(utf16_to_scalar(text, 1), 1);
        assert_eq!(utf16_to_scalar(text, 2), 1);
        assert_eq!(scalar_to_utf16(text, 2), 3);
        assert_eq!(utf16_to_scalar(text, 3), 2);
        // Byte round trip: emoji is 4 UTF-8 bytes starting at byte 1.
        assert_eq!(scalar_to_byte(text, 1), 1);
        assert_eq!(byte_to_scalar(text, 1), 1);
        assert_eq!(byte_to_scalar(text, 3), 1);
    }

    #[test]
    fn supplementary_ideograph_round_trips() {
        // U+20000 (扩展汉字), outside the BMP.
        let text = "x𠀀y";
        assert_eq!(scalar_len(text), 3);
        assert_eq!(utf16_len(text), 4);
        let u = scalar_to_utf16(text, 1);
        assert!(u == 1 || u == 2);
        assert_eq!(utf16_to_scalar(text, u), 1);
        assert_eq!(utf16_to_scalar(text, 2), 1);
    }

    #[test]
    fn offsets_clamp_to_length() {
        let text = "ab";
        assert_eq!(scalar_to_utf16(text, 99), 2);
        assert_eq!(utf16_to_scalar(text, 99), 2);
        assert_eq!(scalar_to_byte(text, 99), 2);
        assert_eq!(byte_to_scalar(text, 99), 2);
    }
}
