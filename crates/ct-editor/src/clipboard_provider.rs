//! System clipboard backend abstraction (T5.9).
//!
//! [`ClipboardProvider`] isolates the OS clipboard (X11 / Wayland selection
//! domains, Windows `CF_HDROP`, macOS `NSFilenamesPboardType` are handled inside
//! the backend, never in the editor layer).
//!
//! v1 ships only the [`NullProvider`] placeholder: the `arboard` dependency is
//! declared in the workspace baseline but was not approved into `Cargo.toml` /
//! `Cargo.lock` (`OBS-03`, `KD-CB-03`). No system clipboard I/O is wired until
//! A0 approves the backend. `[T5.1-ALIGN]`

#![forbid(unsafe_code)]

use crate::clipboard::{ClipboardError, CopyPayload};

/// Read/write boundary to the system clipboard.
///
/// Implementations must handle platform-specific target selection internally;
/// the editor layer only sees the neutral [`CopyPayload`].
pub trait ClipboardProvider {
    /// Read the current clipboard. `Ok(None)` means no supported target.
    fn read(&mut self) -> Result<Option<CopyPayload>, ClipboardError>;

    /// Write a payload to the clipboard.
    fn write(&mut self, payload: &CopyPayload) -> Result<(), ClipboardError>;
}

/// Placeholder backend (`KD-CB-03`): no system clipboard access.
///
/// Read reports [`ClipboardError::BackendUnavailable`]; write is a no-op that
/// also reports unavailable, so no caller can mistake the placeholder for a
/// working clipboard.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullProvider;

impl ClipboardProvider for NullProvider {
    fn read(&mut self) -> Result<Option<CopyPayload>, ClipboardError> {
        Err(ClipboardError::BackendUnavailable)
    }

    fn write(&mut self, _payload: &CopyPayload) -> Result<(), ClipboardError> {
        Err(ClipboardError::BackendUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_provider_is_unavailable() {
        let mut provider = NullProvider;
        assert!(matches!(
            provider.read(),
            Err(ClipboardError::BackendUnavailable)
        ));
        let payload = CopyPayload::default();
        assert!(matches!(
            provider.write(&payload),
            Err(ClipboardError::BackendUnavailable)
        ));
    }
}
