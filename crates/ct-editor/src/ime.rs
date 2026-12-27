//! IME adapter boundary (spec §5, §6).
//!
//! gpui-pre opens the only Linux IME backend it supports: XIM through
//! `zed-xim` (`xim_handler.rs`). Connection failures are swallowed there and
//! fall back to direct character entry; this crate does not open an X
//! connection, does not link an IME client and does not speak ibus/dbus or
//! fcitx5 dbus-frontend.
//!
//! The headless adapter below reports the unavailable state and returns no
//! caret bounds. The real bounds query and preedit/commit callbacks are wired
//! by the future pane/bridge adapter through [`TextInputHost`]; anything not
//! verified in this sandbox is tracked as OBS, never fabricated.

use super::selection::TextSelection;
use super::text_input::InputRange;

/// Availability of an IME backend for the hosted view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ImeStatus {
    /// No usable IME backend (sandbox default): direct character entry only.
    #[default]
    Unavailable,
    /// A XIM backend is connected; real preedit/commit flow is exercised by
    /// the pane adapter.
    XimConnected,
}

/// Screen-space rectangle used to position the system candidate window.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ScreenRect {
    /// X origin in pixels.
    pub x: f32,
    /// Y origin in pixels.
    pub y: f32,
    /// Width in pixels.
    pub width: f32,
    /// Height in pixels.
    pub height: f32,
}

/// Future pane/bridge adapter boundary: the view supplies the current
/// selection and caret/selection bounds; the pure service layer never queries
/// screen geometry itself.
pub trait TextInputHost {
    /// Current selection, if the view has one.
    fn selection(&self) -> Option<TextSelection>;

    /// Screen bounds for the given scalar range; `None` when layout is
    /// unavailable (headless, hidden view, or IME backend down).
    fn bounds_for_range(&self, range: &InputRange) -> Option<ScreenRect>;
}

/// Headless IME adapter: no backend, no bounds. Used by tests and by any host
/// that has not wired a live view yet.
#[derive(Clone, Copy, Debug, Default)]
pub struct HeadlessIme {
    status: ImeStatus,
}

impl HeadlessIme {
    /// Create the default unavailable adapter.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Backend status reported to the input layer.
    #[must_use]
    pub fn status(&self) -> ImeStatus {
        self.status
    }
}

impl TextInputHost for HeadlessIme {
    fn selection(&self) -> Option<TextSelection> {
        None
    }

    fn bounds_for_range(&self, _range: &InputRange) -> Option<ScreenRect> {
        None
    }
}
