//! T11.5 headless assertions for the seven object property dialogs.
//!
//! Exercises the display-free state machines: construction, validation,
//! successful result projection, cancel / Escape and the numeric boundary
//! ranges. The GPUI views are constructed here without a window; real
//! interaction and 1280×800 screenshots are collected by the T11.7 Xvfb
//! run.
//!
//! `lib.rs` does not register `dialogs::object_dialogs` yet (write-domain:
//! T11.7 wires the module declaration); the module is included by path below,
//! and the local shim modules re-export the public `ct-ui` items the state
//! layer references.

#![forbid(unsafe_code)]

#[path = "../src/dialogs/object_dialogs.rs"]
mod object_dialogs;

pub(crate) mod dialogs {
    pub(crate) mod frame {
        pub(crate) use ct_ui::dialogs::frame::*;
    }
}
pub(crate) mod i18n {
    pub(crate) use ct_ui::i18n::I18n;
}
pub(crate) mod theme {
    pub(crate) use ct_ui::theme::{Color, ShellColors};
}

use ct_core::AnchorExpandedState;
use ct_format::LinkTarget;
use ct_ui::i18n::{I18n, StdEnv};
use ct_ui::theme::ShellColors;
use object_dialogs::{
    AnchorPropsDialog, AnchorPropsOutcome, AnchorPropsState, CodeBoxPropsDialog,
    CodeBoxPropsOutcome, CodeBoxPropsState, CodeBoxWidthUnit, EmbFilePropsDialog,
    EmbFilePropsOutcome, EmbFilePropsState, ImagePropsDialog, ImagePropsOutcome, ImagePropsState,
    LatexPropsDialog, LatexPropsOutcome, LatexPropsState, LinkPropsDialog, LinkPropsOutcome,
    LinkPropsState, LinkStyle, LinkTargetKind, TablePropsDialog, TablePropsOutcome,
    TablePropsState,
};

fn i18n() -> I18n {
    I18n::new(None, &StdEnv).expect("i18n catalog resolves")
}

fn colors() -> ShellColors {
    ShellColors::default()
}

fn key(name: &str) -> crate::dialogs::frame::DialogKey {
    crate::dialogs::frame::DialogKey::new(name, None)
}

// ---------------------------------------------------------------------------
// Link
// ---------------------------------------------------------------------------

#[test]
fn link_web_valid_confirms_target_and_label() {
    let mut state = LinkPropsState::new(
        LinkTargetKind::Web,
        "https://example.com",
        "Example",
        LinkStyle::Bold,
    );
    let outcome = state.confirm().expect("valid web link confirms");
    match outcome {
        LinkPropsOutcome::Confirmed(result) => {
            assert_eq!(
                result.target,
                LinkTarget::Webs {
                    url: "https://example.com".to_owned(),
                }
            );
            assert_eq!(result.label, "Example");
            assert_eq!(result.style, LinkStyle::Bold);
        }
        LinkPropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn link_web_empty_address_rejected() {
    let mut state = LinkPropsState::new(LinkTargetKind::Web, "   ", "Label", LinkStyle::Normal);
    assert!(state.validate().iter().any(|e| e.field == "Address"));
    assert!(state.confirm().is_none());
    assert!(state.is_open());
}

#[test]
fn link_node_requires_numeric_id() {
    let mut bad = LinkPropsState::new(
        LinkTargetKind::Node,
        "not-a-number",
        "Label",
        LinkStyle::Normal,
    );
    assert!(bad.confirm().is_none());
    assert!(bad.is_open());

    let mut good = LinkPropsState::new(
        LinkTargetKind::Node,
        "42 anchor-name",
        "Label",
        LinkStyle::Normal,
    );
    let outcome = good.confirm().expect("numeric node id confirms");
    match outcome {
        LinkPropsOutcome::Confirmed(result) => {
            assert_eq!(
                result.target,
                LinkTarget::Node {
                    node_id: 42,
                    anchor: Some("anchor-name".to_owned()),
                }
            );
        }
        LinkPropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn link_file_and_fold_require_path() {
    let mut empty_file = LinkPropsState::new(LinkTargetKind::File, "", "Label", LinkStyle::Normal);
    assert!(empty_file.confirm().is_none());

    let mut file = LinkPropsState::new(
        LinkTargetKind::File,
        "/etc/fstab",
        "Label",
        LinkStyle::Normal,
    );
    let outcome = file.confirm().expect("file path confirms");
    match outcome {
        LinkPropsOutcome::Confirmed(result) => {
            assert_eq!(
                result.target,
                LinkTarget::File {
                    path: b"/etc/fstab".to_vec(),
                }
            );
        }
        LinkPropsOutcome::Cancelled => panic!("expected confirmed"),
    }

    let mut fold = LinkPropsState::new(LinkTargetKind::Fold, "/etc", "Label", LinkStyle::Normal);
    let outcome = fold.confirm().expect("folder path confirms");
    match outcome {
        LinkPropsOutcome::Confirmed(result) => {
            assert_eq!(
                result.target,
                LinkTarget::Fold {
                    path: b"/etc".to_vec(),
                }
            );
        }
        LinkPropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn link_empty_label_falls_back_to_address() {
    let mut state = LinkPropsState::new(
        LinkTargetKind::Web,
        "https://example.com",
        "",
        LinkStyle::Normal,
    );
    let outcome = state.confirm().expect("confirms");
    match outcome {
        LinkPropsOutcome::Confirmed(result) => assert_eq!(result.label, "https://example.com"),
        LinkPropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn link_cancel_and_escape() {
    let mut state = LinkPropsState::new(
        LinkTargetKind::Web,
        "https://example.com",
        "Label",
        LinkStyle::Normal,
    );
    state.cancel();
    assert!(matches!(state.outcome(), Some(LinkPropsOutcome::Cancelled)));

    let mut escaped = LinkPropsState::new(
        LinkTargetKind::Web,
        "https://example.com",
        "Label",
        LinkStyle::Normal,
    );
    let outcome = escaped.apply_key(&key("escape"));
    assert!(matches!(outcome, Some(LinkPropsOutcome::Cancelled)));
}

#[test]
fn link_view_constructs_without_window() {
    let state = LinkPropsState::new(
        LinkTargetKind::Web,
        "https://example.com",
        "Label",
        LinkStyle::Normal,
    );
    let _view = LinkPropsDialog::new(state, colors(), i18n());
}

// ---------------------------------------------------------------------------
// Anchor
// ---------------------------------------------------------------------------

#[test]
fn anchor_valid_confirms_name_and_state() {
    let mut state = AnchorPropsState::new("h1-1", AnchorExpandedState::Expanded);
    let outcome = state.confirm().expect("valid anchor confirms");
    match outcome {
        AnchorPropsOutcome::Confirmed(result) => {
            assert_eq!(result.name, "h1-1");
            assert_eq!(result.state, AnchorExpandedState::Expanded);
        }
        AnchorPropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn anchor_empty_name_rejected() {
    let mut state = AnchorPropsState::new("   ", AnchorExpandedState::None);
    assert!(state.confirm().is_none());
    assert!(state.is_open());
}

#[test]
fn anchor_cancel_and_escape() {
    let mut state = AnchorPropsState::new("h1-1", AnchorExpandedState::Collapsed);
    state.cancel();
    assert!(matches!(
        state.outcome(),
        Some(AnchorPropsOutcome::Cancelled)
    ));

    let mut escaped = AnchorPropsState::new("h1-1", AnchorExpandedState::None);
    let outcome = escaped.apply_key(&key("escape"));
    assert!(matches!(outcome, Some(AnchorPropsOutcome::Cancelled)));
}

#[test]
fn anchor_view_constructs_without_window() {
    let state = AnchorPropsState::new("h1-1", AnchorExpandedState::None);
    let _view = AnchorPropsDialog::new(state, colors(), i18n());
}

// ---------------------------------------------------------------------------
// Embedded file
// ---------------------------------------------------------------------------

#[test]
fn embfile_valid_confirms_name_without_save_as() {
    let mut state = EmbFilePropsState::new("notes.txt", "/tmp/notes.txt", Some(128));
    let outcome = state.confirm().expect("valid embfile confirms");
    match outcome {
        EmbFilePropsOutcome::Confirmed(result) => {
            assert_eq!(result.name, "notes.txt");
            assert_eq!(result.save_as, None);
        }
        EmbFilePropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn embfile_empty_name_rejected() {
    let mut state = EmbFilePropsState::new("", "/tmp/notes.txt", Some(128));
    assert!(state.confirm().is_none());
    assert!(state.is_open());
}

#[test]
fn embfile_blank_save_as_rejected_then_cleared() {
    let mut state = EmbFilePropsState::new("notes.txt", "/tmp/notes.txt", Some(128));
    state.set_save_as(Some("   "));
    assert!(state.confirm().is_none());

    state.set_save_as(None);
    assert!(state.confirm().is_some());
}

#[test]
fn embfile_save_as_path_kept() {
    let mut state = EmbFilePropsState::new("notes.txt", "/tmp/notes.txt", None);
    state.set_save_as(Some("/home/user/notes.txt"));
    let outcome = state.confirm().expect("confirms");
    match outcome {
        EmbFilePropsOutcome::Confirmed(result) => {
            assert_eq!(result.save_as, Some("/home/user/notes.txt".to_owned()));
        }
        EmbFilePropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn embfile_cancel() {
    let mut state = EmbFilePropsState::new("notes.txt", "/tmp/notes.txt", Some(128));
    state.cancel();
    assert!(matches!(
        state.outcome(),
        Some(EmbFilePropsOutcome::Cancelled)
    ));
}

#[test]
fn embfile_view_constructs_without_window() {
    let state = EmbFilePropsState::new("notes.txt", "/tmp/notes.txt", Some(128));
    let _view = EmbFilePropsDialog::new(state, colors(), i18n());
}

// ---------------------------------------------------------------------------
// LaTeX
// ---------------------------------------------------------------------------

#[test]
fn latex_valid_confirms_source() {
    let mut state = LatexPropsState::new("\\frac{a}{b}");
    let outcome = state.confirm().expect("valid latex confirms");
    match outcome {
        LatexPropsOutcome::Confirmed(result) => assert_eq!(result.source, "\\frac{a}{b}"),
        LatexPropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn latex_empty_source_rejected() {
    let mut state = LatexPropsState::new("   ");
    assert!(state.confirm().is_none());
    assert!(state.is_open());
}

#[test]
fn latex_enter_inserts_newline_escape_cancels() {
    let mut state = LatexPropsState::new("\\frac{a}{b}");
    let outcome = state.apply_key(&key("enter"));
    assert!(outcome.is_none());
    assert!(state.source().contains('\n'));

    let escaped = state.apply_key(&key("escape"));
    assert!(matches!(escaped, Some(LatexPropsOutcome::Cancelled)));
}

#[test]
fn latex_view_constructs_without_window() {
    let state = LatexPropsState::new("\\frac{a}{b}");
    let _view = LatexPropsDialog::new(state, colors(), i18n());
}

// ---------------------------------------------------------------------------
// Image
// ---------------------------------------------------------------------------

#[test]
fn image_valid_confirms_size_alignment_link() {
    let mut state = ImagePropsState::new(
        "320",
        "240",
        true,
        ct_core::Justification::Center,
        "https://example.com/img",
        "Sunset",
    );
    let outcome = state.confirm().expect("valid image confirms");
    match outcome {
        ImagePropsOutcome::Confirmed(result) => {
            assert_eq!(result.width_pt, 320);
            assert_eq!(result.height_pt, 240);
            assert!(result.keep_ratio);
            assert_eq!(result.alignment, ct_core::Justification::Center);
            assert_eq!(result.link, Some("https://example.com/img".to_owned()));
            assert_eq!(result.alt, "Sunset");
        }
        ImagePropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn image_zero_and_out_of_range_rejected() {
    let mut zero = ImagePropsState::new("0", "240", true, ct_core::Justification::Left, "", "");
    assert!(zero.confirm().is_none());

    let mut too_tall =
        ImagePropsState::new("320", "10001", true, ct_core::Justification::Left, "", "");
    assert!(too_tall.confirm().is_none());

    let mut non_numeric =
        ImagePropsState::new("abc", "240", true, ct_core::Justification::Left, "", "");
    assert!(non_numeric.confirm().is_none());
}

#[test]
fn image_boundary_sides_accepted() {
    let mut min = ImagePropsState::new("1", "1", false, ct_core::Justification::Left, "", "");
    assert!(min.confirm().is_some());

    let mut max = ImagePropsState::new(
        "10000",
        "10000",
        false,
        ct_core::Justification::Left,
        "",
        "",
    );
    assert!(max.confirm().is_some());
}

#[test]
fn image_empty_link_cleared() {
    let mut state =
        ImagePropsState::new("320", "240", true, ct_core::Justification::Left, "  ", "");
    let outcome = state.confirm().expect("confirms");
    match outcome {
        ImagePropsOutcome::Confirmed(result) => assert_eq!(result.link, None),
        ImagePropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn image_cancel() {
    let mut state = ImagePropsState::new("320", "240", true, ct_core::Justification::Left, "", "");
    state.cancel();
    assert!(matches!(
        state.outcome(),
        Some(ImagePropsOutcome::Cancelled)
    ));
}

#[test]
fn image_view_constructs_without_window() {
    let state = ImagePropsState::new("320", "240", true, ct_core::Justification::Left, "", "");
    let _view = ImagePropsDialog::new(state, colors(), i18n());
}

// ---------------------------------------------------------------------------
// Code box
// ---------------------------------------------------------------------------

#[test]
fn codebox_pixel_valid_confirms() {
    let mut state =
        CodeBoxPropsState::new("python", "500", "120", CodeBoxWidthUnit::Pixels, true, true);
    let outcome = state.confirm().expect("valid codebox confirms");
    match outcome {
        CodeBoxPropsOutcome::Confirmed(result) => {
            assert_eq!(result.syntax, "python");
            assert_eq!(result.width, 500);
            assert_eq!(result.height, 120);
            assert!(result.width_in_pixels);
            assert!(result.show_line_numbers);
            assert!(result.highlight_brackets);
            assert_eq!(result.font_size, None);
            assert_eq!(result.load_path, None);
            assert_eq!(result.save_path, None);
        }
        CodeBoxPropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn codebox_percent_width_bounds() {
    let mut ok = CodeBoxPropsState::new("sh", "50", "120", CodeBoxWidthUnit::Percent, false, false);
    assert!(ok.confirm().is_some());

    let mut too_small =
        CodeBoxPropsState::new("sh", "5", "120", CodeBoxWidthUnit::Percent, false, false);
    assert!(too_small.confirm().is_none());

    let mut too_large =
        CodeBoxPropsState::new("sh", "101", "120", CodeBoxWidthUnit::Percent, false, false);
    assert!(too_large.confirm().is_none());
}

#[test]
fn codebox_pixel_and_height_minima() {
    let mut narrow =
        CodeBoxPropsState::new("sh", "30", "120", CodeBoxWidthUnit::Pixels, false, false);
    assert!(narrow.confirm().is_none());

    let mut short =
        CodeBoxPropsState::new("sh", "40", "20", CodeBoxWidthUnit::Pixels, false, false);
    assert!(short.confirm().is_none());
}

#[test]
fn codebox_font_size_optional_and_bounded() {
    let mut ok = CodeBoxPropsState::new("sh", "400", "120", CodeBoxWidthUnit::Pixels, false, false);
    ok.set_font_size(Some("12"));
    let outcome = ok.confirm().expect("confirms");
    match outcome {
        CodeBoxPropsOutcome::Confirmed(result) => assert_eq!(result.font_size, Some(12)),
        CodeBoxPropsOutcome::Cancelled => panic!("expected confirmed"),
    }

    let mut bad =
        CodeBoxPropsState::new("sh", "400", "120", CodeBoxWidthUnit::Pixels, false, false);
    bad.set_font_size(Some("3"));
    assert!(bad.confirm().is_none());
}

#[test]
fn codebox_load_save_paths_blank_rejected() {
    let mut state =
        CodeBoxPropsState::new("sh", "400", "120", CodeBoxWidthUnit::Pixels, false, false);
    state.set_load_path(Some("   "));
    assert!(state.confirm().is_none());

    state.set_load_path(None);
    state.set_save_path(Some("   "));
    assert!(state.confirm().is_none());

    state.set_save_path(None);
    assert!(state.confirm().is_some());
}

#[test]
fn codebox_cancel() {
    let mut state =
        CodeBoxPropsState::new("sh", "400", "120", CodeBoxWidthUnit::Pixels, false, false);
    state.cancel();
    assert!(matches!(
        state.outcome(),
        Some(CodeBoxPropsOutcome::Cancelled)
    ));
}

#[test]
fn codebox_view_constructs_without_window() {
    let state = CodeBoxPropsState::new("sh", "400", "120", CodeBoxWidthUnit::Pixels, false, false);
    let _view = CodeBoxPropsDialog::new(state, colors(), i18n());
}

// ---------------------------------------------------------------------------
// Table
// ---------------------------------------------------------------------------

#[test]
fn table_valid_confirms_grid_and_widths() {
    let mut state = TablePropsState::new(3, 2, true, false, vec![120, 0]);
    let outcome = state.confirm().expect("valid table confirms");
    match outcome {
        TablePropsOutcome::Confirmed(result) => {
            assert_eq!(result.rows, 3);
            assert_eq!(result.cols, 2);
            assert!(result.header);
            assert!(!result.light_table);
            assert_eq!(result.col_widths, vec![120, 0]);
        }
        TablePropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn table_dimensions_bounded() {
    let mut zero_rows = TablePropsState::new(0, 2, true, false, vec![0, 0]);
    assert!(zero_rows.confirm().is_none());

    let mut too_many_cols = TablePropsState::new(3, 1001, true, false, vec![]);
    assert!(too_many_cols.confirm().is_none());
}

#[test]
fn table_negative_width_rejected() {
    let mut state = TablePropsState::new(3, 2, true, false, vec![-1, 0]);
    assert!(state.confirm().is_none());
}

#[test]
fn table_col_count_change_realigns_widths() {
    let mut state = TablePropsState::new(3, 2, true, false, vec![120, 80]);
    state.set_cols(3);
    assert_eq!(state.col_widths().len(), 3);
    let outcome = state.confirm().expect("realigned widths confirm");
    match outcome {
        TablePropsOutcome::Confirmed(result) => assert_eq!(result.col_widths, vec![120, 80, 0]),
        TablePropsOutcome::Cancelled => panic!("expected confirmed"),
    }
}

#[test]
fn table_cancel() {
    let mut state = TablePropsState::new(3, 2, true, false, vec![120, 0]);
    state.cancel();
    assert!(matches!(
        state.outcome(),
        Some(TablePropsOutcome::Cancelled)
    ));
}

#[test]
fn table_view_constructs_without_window() {
    let state = TablePropsState::new(3, 2, true, false, vec![120, 0]);
    let _view = TablePropsDialog::new(state, colors(), i18n());
}
