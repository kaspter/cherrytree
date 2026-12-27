#![forbid(unsafe_code)]

//! Headless CLI aligned with upstream CherryTree `ct_app.cc` options (spec T3.6).

mod args;
mod dispatch;
mod error;
mod selftest;

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(dispatch::run(std::env::args().collect()) as u8)
}
