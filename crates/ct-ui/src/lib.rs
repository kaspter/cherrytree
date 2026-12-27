//! GPUI shell for the CherryTree Rust reimplementation.
//!
//! T4.1 delivers the bootable main window shell: command registry, shortcut
//! mapping, theme scheme loading, startup configuration and the placeholder
//! layout slots consumed by T4.2 (tree sidebar), T4.3 (read-only rendering)
//! and T4.4 (status bar). The pure logic modules ([`commands`], [`keys`],
//! [`theme`], [`config`], [`shell_state`]) are display-free and unit-tested
//! headless; only [`app`] touches GPUI types.
//!
//! Spec: `docs/rust/spec/ui-shell.md`. Plan: `docs/rust/plan/tasks/T4.1.md`.

#![forbid(unsafe_code)]

pub mod app;
pub mod commands;
pub mod config;
pub mod error;
pub mod keys;
pub mod shell_state;
pub mod theme;
pub mod tree;

pub use error::UiError;
