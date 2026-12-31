//! Helper for naming interactive GPUI elements.
//!
//! GPUI only allocates per-element state (and therefore only wires
//! `on_click`, `on_drag` and tooltip listeners) when the element carries an
//! [`ElementId`]. Clickable widgets built from anonymous `div()`s must be
//! given a stable id; otherwise mouse input is dispatched and hit-tested but
//! the click handlers never fire.

use gpui_kit::{Div, ElementId, InteractiveElement};

/// Attach a stable [`ElementId`] to a `Div` without leaving the plain `Div`
/// builder type, so existing render helpers keep their signatures.
pub(crate) fn clickable(mut element: Div, id: impl Into<ElementId>) -> Div {
    element.interactivity().element_id = Some(id.into());
    element
}
