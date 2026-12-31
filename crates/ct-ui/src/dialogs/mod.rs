//! M11 wave 1: reusable modal dialog frame and the base dialogs (T11.2).
//!
//! This module is the shared foundation consumed by the later M11 dialog
//! waves (preferences, tree/node, object properties, find/replace,
//! import/export). It splits the same way the earlier shells do:
//!
//! * [`frame`] — display-free button / outcome / frame specification types,
//!   the keyboard routing table (`Escape` = cancel, `Enter` = default confirm,
//!   `Tab` / `Shift+Tab` = focus cycle) and the GPUI modal shell render helper
//!   (mask, centered panel, scrollable body, button row).
//! * [`message`] — message / confirmation dialog state machine
//!   (`Question` / `Info` / `Warning` / `Error`) plus its GPUI view.
//! * [`input`] — text entry, item chooser, color picker and date picker
//!   state machines plus their GPUI views.
//!
//! Boundaries: the state machines here never touch a GPUI window or entity;
//! the views attach behind the public `Render` implementations. Real-window
//! wiring, focus ownership and screenshots are collected by T11.7. No
//! `unsafe`, no panic / `unwrap` in production code, no third-party dependency
//! was added.

pub mod frame;
pub mod input;
pub mod message;
