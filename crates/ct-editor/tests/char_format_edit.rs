//! Integration tests for the T5.4 character-format service.
//!
//! Covers spec matrix F-01 .. F-20 at the service/core level: toggle and
//! override semantics, mixed selection, range gates, scale mutex, link
//! round-trip, clear-formatting scope, color fidelity, empty-change dedup and
//! read-only / highlighting refusal. The transaction grouping (one Atomic step
//! per explicit format action) is owned by the T5.2 layer; this file only
//! verifies the service reports a real change or an equivalent empty change.

#![forbid(unsafe_code)]

use ct_core::{Block, FontFamily, NodeContent, SpanStyle, TextScale, TextSpan, Weight};
use ct_editor::{
    CharFormatEditor, CharFormatError, CharFormatOp, CharFormatService, DocRange, FormatProp,
    FormatState,
};

fn plain(text: &str) -> NodeContent {
    NodeContent::from_plain_text(text)
}

fn two_blocks(first: &str, second: &str) -> NodeContent {
    NodeContent::from_parts(
        vec![
            Block::new(None, vec![TextSpan::plain(first)]),
            Block::new(None, vec![TextSpan::plain(second)]),
        ],
        Vec::new(),
    )
}

fn styles(content: &NodeContent) -> Vec<SpanStyle> {
    content
        .blocks
        .iter()
        .flat_map(|b| b.spans.iter().map(|s| s.style.clone()))
        .collect()
}

fn first_style(content: &NodeContent) -> SpanStyle {
    styles(content).into_iter().next().unwrap_or_default()
}

fn svc() -> CharFormatService {
    CharFormatService::new(false, false)
}

/// F-01: bold toggles on, then off.
#[test]
fn f01_bold_toggle_on_off() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::ToggleWeight)
            .unwrap()
    );
    assert_eq!(first_style(&c).weight, Some(Weight::Heavy));

    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::ToggleWeight)
            .unwrap()
    );
    assert_eq!(first_style(&c).weight, None);
    assert_eq!(
        svc().format_state(&c, range, FormatProp::Weight),
        FormatState::Off
    );
}

/// F-02: italic round-trip.
#[test]
fn f02_italic_toggle_round_trip() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::ToggleItalic)
            .unwrap()
    );
    assert!(first_style(&c).italic);
    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::ToggleItalic)
            .unwrap()
    );
    assert!(!first_style(&c).italic);
}

/// F-03: underline toggles on; no double-underline path exists.
#[test]
fn f03_underline_toggle_on() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::ToggleUnderline)
            .unwrap()
    );
    assert!(first_style(&c).underline);
}

/// F-04: strikethrough toggles on.
#[test]
fn f04_strikethrough_toggle_on() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::ToggleStrikethrough)
            .unwrap()
    );
    assert!(first_style(&c).strikethrough);
}

/// F-05: foreground color lands and clears on `None`.
#[test]
fn f05_foreground_set_and_clear() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    assert!(
        svc()
            .apply_format(
                &mut c,
                range,
                CharFormatOp::Foreground(Some("#ffff00000000".to_owned()))
            )
            .unwrap()
    );
    assert_eq!(first_style(&c).foreground, Some("#ffff00000000".to_owned()));

    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::Foreground(None))
            .unwrap()
    );
    assert_eq!(first_style(&c).foreground, None);
}

/// F-06: background color lands and clears on `None`.
#[test]
fn f06_background_set_and_clear() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    assert!(
        svc()
            .apply_format(
                &mut c,
                range,
                CharFormatOp::Background(Some("#e6e6e6e6fafa".to_owned()))
            )
            .unwrap()
    );
    assert_eq!(first_style(&c).background, Some("#e6e6e6e6fafa".to_owned()));

    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::Background(None))
            .unwrap()
    );
    assert_eq!(first_style(&c).background, None);
}

/// F-07: mixed selection applies the target value, no full inversion.
#[test]
fn f07_mixed_selection_does_not_invert() {
    let mut c = plain("ab");
    let bold_first = DocRange::new(0, 1);
    let whole = DocRange::new(0, 2);

    svc()
        .apply_format(&mut c, bold_first, CharFormatOp::ToggleWeight)
        .unwrap();
    assert_eq!(
        svc().format_state(&c, whole, FormatProp::Weight),
        FormatState::Mixed
    );

    svc()
        .apply_format(&mut c, whole, CharFormatOp::ToggleWeight)
        .unwrap();
    assert_eq!(
        svc().format_state(&c, whole, FormatProp::Weight),
        FormatState::On
    );
    assert_eq!(styles(&c).len(), 1);
    assert_eq!(styles(&c)[0].weight, Some(Weight::Heavy));
}

/// F-08: fully-on selection toggles off.
#[test]
fn f08_all_on_toggles_off() {
    let mut c = plain("ab");
    let whole = DocRange::new(0, 2);

    svc()
        .apply_format(&mut c, whole, CharFormatOp::ToggleWeight)
        .unwrap();
    assert_eq!(
        svc().format_state(&c, whole, FormatProp::Weight),
        FormatState::On
    );

    svc()
        .apply_format(&mut c, whole, CharFormatOp::ToggleWeight)
        .unwrap();
    assert_eq!(
        svc().format_state(&c, whole, FormatProp::Weight),
        FormatState::Off
    );
}

/// F-09: empty selection with no automatic bounds leaves the document unchanged.
#[test]
fn f09_empty_selection_no_change() {
    let mut c = plain("ab");
    let before = styles(&c);

    let changed = svc()
        .apply_format(&mut c, DocRange::new(1, 1), CharFormatOp::ToggleWeight)
        .unwrap();
    assert!(!changed);
    assert_eq!(styles(&c), before);
}

/// F-10: scale levels are mutually exclusive; `sup` replaces old `h2`.
#[test]
fn f10_scale_mutex_replaces_old_level() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    svc()
        .apply_format(&mut c, range, CharFormatOp::Scale(Some(TextScale::H2)))
        .unwrap();
    assert_eq!(first_style(&c).scale, Some(TextScale::H2));

    svc()
        .apply_format(&mut c, range, CharFormatOp::Scale(Some(TextScale::Sup)))
        .unwrap();
    assert_eq!(first_style(&c).scale, Some(TextScale::Sup));
}

/// F-11: heading scale applies to the paragraph range; text outside is untouched.
#[test]
fn f11_heading_scope_stays_in_paragraph() {
    let mut c = two_blocks("alpha", "beta");
    let first = DocRange::new(0, 5);

    svc()
        .apply_format(&mut c, first, CharFormatOp::Scale(Some(TextScale::H1)))
        .unwrap();

    assert_eq!(c.blocks[0].spans[0].style.scale, Some(TextScale::H1));
    assert_eq!(c.blocks[1].spans[0].style.scale, None);
}

/// F-12: monospace toggles on and off.
#[test]
fn f12_monospace_toggle_round_trip() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::ToggleMonospace)
            .unwrap()
    );
    assert_eq!(first_style(&c).family, Some(FontFamily::Monospace));

    assert!(
        svc()
            .apply_format(&mut c, range, CharFormatOp::ToggleMonospace)
            .unwrap()
    );
    assert_eq!(first_style(&c).family, None);
}

/// F-13: link lands for all four structured types and the Unknown fallback.
#[test]
fn f13_link_targets_round_trip() {
    let cases = [
        "webs http://example.com",
        "node 5 йцукенгшщз",
        "file L2V0Yy9mc3RhYg==",
        "fold L2V0Yw==",
        "just a plain string",
    ];
    for raw in cases {
        let mut c = plain("abc");
        let range = DocRange::new(0, 3);
        svc()
            .apply_format(&mut c, range, CharFormatOp::Link(Some(raw.to_owned())))
            .unwrap();
        assert_eq!(first_style(&c).link, Some(raw.to_owned()), "raw = {raw}");
    }
}

/// F-14: dismiss-link clears only the link; other attributes are kept.
#[test]
fn f14_dismiss_link_clears_only_link() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    svc()
        .apply_format(&mut c, range, CharFormatOp::ToggleWeight)
        .unwrap();
    svc()
        .apply_format(
            &mut c,
            range,
            CharFormatOp::Link(Some("webs http://example.com".to_owned())),
        )
        .unwrap();

    svc()
        .apply_format(
            &mut c,
            range,
            CharFormatOp::ClearFormatting { dismiss_link: true },
        )
        .unwrap();

    let style = first_style(&c);
    assert_eq!(style.link, None);
    assert_eq!(style.weight, Some(Weight::Heavy));
}

/// F-15: full clear removes every non-link attribute; text and link survive.
#[test]
fn f15_full_clear_keeps_text_and_link() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    svc()
        .apply_format(&mut c, range, CharFormatOp::ToggleWeight)
        .unwrap();
    svc()
        .apply_format(&mut c, range, CharFormatOp::ToggleItalic)
        .unwrap();
    svc()
        .apply_format(
            &mut c,
            range,
            CharFormatOp::Foreground(Some("#ffff00000000".to_owned())),
        )
        .unwrap();
    svc()
        .apply_format(&mut c, range, CharFormatOp::Link(Some("node 4".to_owned())))
        .unwrap();

    svc()
        .apply_format(
            &mut c,
            range,
            CharFormatOp::ClearFormatting {
                dismiss_link: false,
            },
        )
        .unwrap();

    let style = first_style(&c);
    assert_eq!(style.weight, None);
    assert!(!style.italic);
    assert_eq!(style.foreground, None);
    assert_eq!(style.link, Some("node 4".to_owned()));
    assert_eq!(ct_core::NodeContent::plain_text(&c), "abc");
}

/// F-16: read-only and syntax-highlighting nodes refuse the action; document
/// and (caller-side) stack are untouched.
#[test]
fn f16_read_only_and_highlighted_refuse() {
    let mut c = plain("ab");
    let range = DocRange::new(0, 2);

    let mut ro = CharFormatService::new(true, false);
    assert_eq!(
        ro.apply_format(&mut c, range, CharFormatOp::ToggleItalic),
        Err(CharFormatError::ReadOnly)
    );

    let mut hl = CharFormatService::new(false, true);
    assert_eq!(
        hl.apply_format(&mut c, range, CharFormatOp::ToggleItalic),
        Err(CharFormatError::Highlighted)
    );

    assert!(!first_style(&c).italic);
}

/// F-17: 12-hex-digit color raw string is preserved verbatim, not truncated.
#[test]
fn f17_color_raw_string_preserved() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);
    let raw = "#ffff00000000";

    svc()
        .apply_format(
            &mut c,
            range,
            CharFormatOp::Foreground(Some(raw.to_owned())),
        )
        .unwrap();
    assert_eq!(first_style(&c).foreground, Some(raw.to_owned()));
}

/// F-18: two consecutive explicit actions are two independent changes; the
/// Atomic grouping and `break_coalescing()` belong to the T5.2 layer.
#[test]
fn f18_two_actions_are_independent_changes() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    let first = svc()
        .apply_format(&mut c, range, CharFormatOp::ToggleWeight)
        .unwrap();
    let second = svc()
        .apply_format(
            &mut c,
            range,
            CharFormatOp::Foreground(Some("#ffff00000000".to_owned())),
        )
        .unwrap();
    assert!(first);
    assert!(second);
    let style = first_style(&c);
    assert_eq!(style.weight, Some(Weight::Heavy));
    assert_eq!(style.foreground, Some("#ffff00000000".to_owned()));
}

/// F-19: an equivalent empty change reports `false` (caller must not push it).
#[test]
fn f19_equivalent_empty_change_is_deduped() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);
    let color = "#ffff00000000".to_owned();

    svc()
        .apply_format(&mut c, range, CharFormatOp::Foreground(Some(color.clone())))
        .unwrap();
    // Re-applying the same color is an equivalent empty change.
    let changed = svc()
        .apply_format(&mut c, range, CharFormatOp::Foreground(Some(color)))
        .unwrap();
    assert!(!changed);
}

/// F-20: latest-tag reuse is OBS-03 (deferred); the service exposes no
/// `latestTagProp/latestTagVal` cache in v1.
#[test]
fn f20_latest_tag_reuse_deferred_obs03() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);
    svc()
        .apply_format(&mut c, range, CharFormatOp::ToggleWeight)
        .unwrap();
    // No replay/duplicate action API exists yet; document the deferred state.
    assert_eq!(first_style(&c).weight, Some(Weight::Heavy));
}

/// Empty / whitespace color input inherits the default (`None`), no panic.
#[test]
fn empty_color_string_inherits_none() {
    let mut c = plain("abc");
    let range = DocRange::new(0, 3);

    svc()
        .apply_format(
            &mut c,
            range,
            CharFormatOp::Foreground(Some("   ".to_owned())),
        )
        .unwrap();
    assert_eq!(first_style(&c).foreground, None);
}
