# UI Shell Specification (T4.1)

- Status: implemented in `agent/T4.1`
- Scope: `crates/ct-ui` — bootable GPUI main window, command registry, shortcut
  mapping, theme scheme loading, startup configuration, deferred layout slots.
- Upstream references: `out/oracle-src/src/ct/ct_app.cc`, `ct_menu.h`,
  `ct_menu.cc`, `ct_menu_ui.cc`, `ct_menu_actions.cc`, `ct_const.h`,
  `ct_pref_dlg_theme.cc`, `out/oracle-src/styles/*.xml` (read-only).
- GPUI baseline: gpui-kit 0.10.0 + gpui-pre 0.3.12, no direct `gpui`
  dependency (see `docs/rust/spikes/gpui-linux.md`).

## 1. Goals

1. The application boots a GPUI main window under X11/Xvfb; title, size and
   persistent layout regions are reasonable and derived from configuration.
2. The upstream menu/command set is modeled as a pure, display-free Rust data
   table with stable command ids, category, context, label, description, stock
   icon, read-only sensitivity and built-in accelerator.
3. GTK accelerator strings are parsed and normalized; duplicate bindings are
   detected at registry construction.
4. GtkSourceView style schemes (`styles/*.xml`) are parsed (id, `_name`/legacy
   `name`, author, description, style entries with colors and font flags),
   embedded schemes load without a display server; malformed XML reports an
   error instead of panicking.
5. Startup configuration is read through `ct-storage` config accessors; missing
   files/keys fall back to Linux GA defaults; illegal values fall back to the
   default; the shell never writes the user config.
6. Clear placeholder slots are reserved for the tree sidebar (T4.2),
   read-only rendering view (T4.3) and status bar (T4.4), plus menu bar and
   toolbar.

## 2. Non-goals (T4.1)

- Actual tree rendering, document rendering, editing, dialogs, preferences
  UI, menu bar/toolbar construction, shortcut customization persistence.
- Theme editor or per-node color overrides; scheme-to-editor-token mapping
  beyond the shell background/foreground heuristic.
- Window drag/resize state persistence on exit; config writes.

## 3. Upstream evidence

### 3.1 Application boot and window

`ct_app.cc` builds the Gtk application; `ct_main_win.cc` constructs the main
window from persisted geometry (`[state] win_position_x/y`, `win_size_w/h`,
`win_is_maximized`, visibility flags). T4.1 mirrors this geometry/visibility
split; the GPUI window is opened via `gpui_kit::application().run`,
`gpui_kit::init`, `open_window` (spike pattern, `spikes/gpui_linux/src/main.rs`).

### 3.2 Command registry

`ct_menu_actions.cc` constructs `CtMenuAction{category, id, image, name,
built_in_shortcut, desc, run_action}`. Menu bar order and grouping come from
the XML UI in `ct_menu_ui.cc`: File, Edit, Insert, Format, Tools, Tree,
Search, View, Bookmarks, Help. Accelerator constants are defined in
`ct_menu.h:94-97`: `KB_CONTROL="<control>"`, `KB_SHIFT="<shift>"`,
`KB_ALT="<alt>"`, `KB_META="<meta>"`; arrow keys are `Up/Down/Left/Right`
(`ct_const.h:183-186`).

The Rust registry transcribes the main menubar actions (File/Edit/Insert/
Format/Tools/Tree/Search/View/Import/Export/Help) with their upstream ids,
labels, descriptions, stock icon names and built-in shortcuts. Context-menu
actions from the `others_cat`/`link_cat`/`terminal_cat` blocks are partially
represented under `MenuCategory::Other`; full context menus land with T4.2/T4.3.

### 3.3 Read-only sensitivity

Upstream disables editing/formatting/insertion/table/codebox actions when the
active node is read-only. T4.1 marks these commands `editable = true`; view,
search, navigation, help and file-level actions are `editable = false`.
Actual sensitivity gating is applied once an active node exists (T4.2+).

### 3.4 Theme schemes

`ct_pref_dlg_theme.cc:194-202` enumerates schemes through
`GtkSourceStyleSchemeManager`. The shipped `styles/*.xml` documents are
GtkSourceView style schemes: root `style-scheme` with `id`, `_name` (legacy
`kate.xml` uses `name`), optional `<author>`, `<_description>`, and `<style>`
entries with `name`, `foreground`, `background`, `bold`, `italic`,
`underline`. Colors are hex `#rgb`/`#rrggbb`/`#rrggbbaa`/48-bit hex or a small
set of GTK named colors.

T4.1 embeds the 12 shipped scheme XMLs verbatim in
`crates/ct-ui/assets/themes/` and exposes the full entry table for the editor
layer (T4.3). Shell background/foreground resolution is a documented heuristic
(see §5.4).

### 3.5 Configuration keys

Aligned with `docs/rust/spec/config-keys.md` §3:

| Group | Key | Default |
| --- | --- | --- |
| state | win_position_x / win_position_y | 10 / 10 |
| state | win_size_w / win_size_h | 963 / 630 |
| state | win_is_maximized | false |
| state | menubar_visible / toolbar_visible / statusbar_visible / tree_visible | true / true / true / true |
| state | tree_lines_visible / vte_visible | false / false |
| fonts | rt_font / pt_font / tree_font / code_font / vte_font | Sans 11 / Sans 11 / Sans 10 / Monospace 11 / Monospace 10 |
| editor | rt_style_scheme | user-1 |
| colors | tt_def_fg / tt_def_bg | #0b0c0c / #e0e0e0 |

## 4. Module layout

```
crates/ct-ui/src/
  lib.rs         crate root, module exports, #![forbid(unsafe_code)]
  error.rs       UiError aggregate (config/theme/commands/shortcut/unknown theme)
  keys.rs        Modifiers, KeyBinding, accelerator parse/display/normalize
  commands.rs    MenuCategory, ActionContext, CommandDef, CommandRegistry
  theme.rs       Color, StyleEntry, ThemeScheme, ThemeRegistry, ShellColors
  config.rs      WindowGeometry, Visibility, Fonts, UiConfig
  shell_state.rs ShellState, ViewSlots, Slot, visibility toggles
  app.rs         ShellApp GPUI view, window options, spawn helper
  main.rs        binary entrypoint
tests/shell.rs   display-free integration assertions
scripts/smoke.sh Xvfb headless boot smoke
assets/themes/   verbatim copied upstream scheme XMLs
```

Only `app.rs` depends on GPUI types. `keys`, `commands`, `theme`, `config`,
`shell_state` are pure and unit-testable without a display server.

## 5. Public data model

### 5.1 Key binding (`keys.rs`)

- `Modifiers { control, shift, alt, meta }`; super/hyper/mod1..mod5 are
  accepted and ignored at T4.1 (reserved for later WM mapping).
- `KeyBinding { modifiers, key }`; `key` is lowercased and trimmed.
- `KeyBinding::parse(&str) -> Result<KeyBinding, KeyParseError>` rejects empty
  strings, unclosed `<...>`, unknown modifiers, missing keys.
- `KeyBinding::display()` renders a portable label (`Ctrl+Shift+O`, `F7`,
  `Alt+Left`, `,`, `>`, `<`, `(`, `)`, `Up`, `Tab`).
- Equality/hash are normalized: `<Control><Shift>S` equals `<control><shift>s`.

### 5.2 Command registry (`commands.rs`)

- `MenuCategory`: File, Edit, Insert, Format, Tools, Tree, Search, View,
  Import, Export, Help, Bookmarks, Other.
- `ActionContext`: Global, Document, Tree, Text, Table, Codebox, Link, Anchor,
  Image, EmbeddedFile, Latex, Terminal.
- `CommandDef { id, category, context, label, description, icon, editable,
  binding, shortcut_raw }`.
- `CommandRegistry::builtin() -> Result<CommandRegistry, RegistryError>`:
  parses every built-in shortcut, rejects duplicate ids and conflicting
  normalized bindings (`RegistryError::ShortcutConflict`).
- Lookups: `by_id`, `by_category`, `lookup_binding`.

### 5.3 Shell state (`shell_state.rs`)

- `Slot { Empty, Reserved, Attached }`; `ViewSlots { menu_bar, toolbar, tree,
  editor, statusbar }`.
- `ShellState { title, geometry, visibility, theme_id, slots }`, built from
  `UiConfig`; `set_theme`, `toggle_menu_bar/toolbar/statusbar/tree`.

### 5.4 Theme registry (`theme.rs`)

- `Color { r, g, b }`; `Color::parse` supports `#rgb`, `#rrggbb`,
  `#rrggbbaa`, 48-bit `#rrrrggggbbbb`, and a fixed named-color map; unknown
  named colors return `None` (caller falls back to default).
- `StyleEntry { name, foreground, background, bold, italic, underline }`.
- `ThemeScheme { id, name, author, description, styles }`; `style(name)`
  lookup; `shell_colors()` resolution order:
  - background: `text` → `current-line` → `current-line-number` →
    `line-numbers` → default `#e0e0e0`.
  - foreground: `text` → `def:identifier` → `def:keyword` → default
    `#0b0c0c`.
- `ThemeRegistry::builtin()` parses embedded schemes; `from_dir(path)` loads
  non-recursive `*.xml`; `get(id)`, `ids()`, `shell_colors(id)` (unknown id
  falls back to defaults).
- `ThemeError::Invalid` / `Xml` / `Io`; malformed input never panics.

### 5.5 Configuration (`config.rs`)

- `UiConfig { geometry, visibility, fonts, theme_id, fallback_fg, fallback_bg }`.
- `UiConfig::load(Option<&Path>)`: missing file → defaults; read/parse failure
  → `UiError::Config`; missing/illegal scalar → default.
- `UiConfig::parse_str(&str)` for headless tests.
- The shell does not call any config write API.

## 6. GPUI shell view (`app.rs`)

- `ShellApp { state, colors, commands, themes }` implements `Render`.
- Layout: menu bar placeholder (if visible) → toolbar placeholder (if
  visible) → body row: tree slot (180 px, if visible) + editor slot (flex) →
  status bar placeholder (if visible). Background/foreground come from the
  resolved `ShellColors`.
- `ShellApp::window_options(state, cx)` builds centered bounds from persisted
  geometry and sets the window title.
- `spawn_shell(...)` constructs the root entity for `open_window`.
- Boot errors (config/registry/theme construction) are printed to stderr with
  a diagnostic and a non-zero exit; the binary does not panic on bad input.

## 7. Acceptance criteria

1. `cargo test -p ct-ui --offline --locked` passes; pure logic modules are
   covered by headless unit/integration tests.
2. `cargo fmt --check -p ct-ui` clean; `cargo clippy -p ct-ui --all-targets
   -- -D warnings` clean; no `unsafe`.
3. `crates/ct-ui/scripts/smoke.sh` builds the binary, boots it under Xvfb,
   keeps it alive ≥3 s, terminates it, exits 0.
4. Embedded schemes parse; unknown theme id falls back to defaults without
   panic; a malformed scheme returns `ThemeError`.
5. Registry construction rejects conflicting shortcuts; every main menu
   category has at least one command.
6. No runtime read of `/home` or `out/`; theme XMLs are embedded assets.

## 8. Open questions / deferred to later tasks

- Full context-menu action set and per-action sensitivity gating against an
  active node (T4.2/T4.3).
- Scheme token mapping for editor syntax colors (T4.3).
- Menu bar/toolbar widgets and shortcut override persistence (T4.4+).
- Window geometry save on exit and restore maximize state (M4/M5).
