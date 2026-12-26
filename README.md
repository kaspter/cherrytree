# CherryTree Rust reimplementation (RustCT)

Rust + GPUI + gpui-rich + rusqlite reimplementation of CherryTree, targeting behavior and format compatibility with upstream CherryTree v1.7.4.

## Layout

- `crates/ct-core`: document model, tree, blocks, styled spans, anchors, transactions (no IO, no GUI, no clock).
- `crates/ct-format`: CherryTree rich text markup conversion.
- `crates/ct-storage`: `.ctb`, `.ctd`, multifile, encrypted containers, config, backups.
- `crates/ct-export`: txt, html, pdf, printing.
- `crates/ct-import`: legacy importers.
- `crates/ct-search`: search and replace.
- `crates/ct-cli`: headless CLI.
- `crates/ct-editor`: gpui-rich editing engine (only place that binds gpui-rich types).
- `crates/ct-ui`: GPUI shell, tree sidebar, dialogs, preferences, themes.
- `crates/ct-testkit`: fixtures, canonical dump, semantic diff, oracle helpers.
- `xtask`: build and environment helpers.

Dependency rules and the unsafe-code ban are specified in `docs/rust/REIMPLEMENTATION_PLAN.md` (sections 3, 3.1, 3.2). Every crate uses `#![forbid(unsafe_code)]`; only `ct-editor` and `ct-ui` may depend on gpui crates; `ct-core` stays free of IO, GUI and clocks.

## Build

```sh
cargo build --workspace
cargo test --workspace
```

## Plan

- Execution plan: [docs/rust/REIMPLEMENTATION_PLAN.md](docs/rust/REIMPLEMENTATION_PLAN.md)
- Progress source of truth: [docs/rust/plan/status.json](docs/rust/plan/status.json)
- Milestone gates: `bash scripts/gate.sh M0` ... `M7`
