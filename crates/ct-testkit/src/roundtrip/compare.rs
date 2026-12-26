//! Projection-based semantic diff for the roundtrip harness.
//!
//! Both the source model and the reloaded model go through the shared
//! `unify::project_document` canonical projection; differences are collected
//! with the reused `compare::diff_values` pointer walker (spec §3.1).

use ct_core::Document;
use serde_json::Value;

use crate::compare::Difference;
use crate::unify::project_document;

/// Project both documents and collect pointer-level differences.
#[must_use]
pub fn project_diff(
    source: &Document,
    loaded: &Document,
    storage_kind: &str,
    with_timestamps: bool,
) -> Vec<Difference> {
    let truth: Value = project_document(source, storage_kind, with_timestamps);
    let back: Value = project_document(loaded, storage_kind, with_timestamps);
    let mut differences = Vec::new();
    crate::compare::diff_values("", &truth, &back, &mut differences);
    differences.retain(|diff| !is_retained_snippet_pointer(&diff.pointer));
    differences.retain(|diff| !is_placeholder_markup_representation(diff));
    differences
}

/// N5 / OBS-4 / OBS-6: the retained `<table>` snippet is copied verbatim and
/// not re-parsed into structured cells. Its serialization wrapper (open-tag
/// attributes, declaration formatting) is a representation-layer field and
/// is excluded from the semantic roundtrip verdict; the structured grid fields
/// (`offset`, `justification`, `col_min`, `col_max`, `is_light`) are compared
/// separately.
fn is_retained_snippet_pointer(pointer: &str) -> bool {
    let segments: Vec<&str> = pointer.split('/').collect();
    segments
        .iter()
        .position(|segment| *segment == "grids")
        .map(|index| segments.get(index + 2) == Some(&"txt"))
        .unwrap_or(false)
}

/// N5: the T1.2 ctb placeholder keeps the serialized markup verbatim in one
/// plain span. Re-save re-parses and re-renders that markup; the declaration
/// prefix, attribute order and slot whitespace are representation-layer
/// differences, not IR loss. Only differences that land on a node's retained
/// markup text, where both sides still look like a markup document, are dropped.
/// A plain-text value that fails to survive is not matched here and still
/// fails the roundtrip verdict (that is the F-01 probe contract, §6.1).
fn is_placeholder_markup_representation(diff: &Difference) -> bool {
    let segments: Vec<&str> = diff.pointer.split('/').collect();
    let is_node_text = matches!(segments.last(), Some(&"txt"));
    let is_span_text =
        segments.last().map(|last| *last == "text").unwrap_or(false) && segments.contains(&"spans");
    if !is_node_text && !is_span_text {
        return false;
    }
    match (&diff.truth, &diff.loaded) {
        (Value::String(truth), Value::String(loaded)) => {
            looks_like_markup(truth) && looks_like_markup(loaded)
        }
        _ => false,
    }
}

fn looks_like_markup(value: &str) -> bool {
    let trimmed = value.trim_start();
    trimmed.starts_with("<?xml")
        || trimmed.starts_with("<node")
        || trimmed.starts_with("<root")
        || trimmed.starts_with("<rich_text")
}
