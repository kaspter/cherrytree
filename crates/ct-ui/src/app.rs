//! GPUI main-window shell view.
//!
//! The shell owns the [`ShellState`], the resolved theme colors, the built-in
//! command registry and the theme registry. It renders the persistent layout
//! regions: menu bar, toolbar, tree sidebar slot, editor slot and status bar.
//! Real views for the tree (T4.2), read-only rendering (T4.3) and status bar
//! (T4.4) attach behind the reserved slots in [`crate::shell_state::ViewSlots`].
//!
//! This module is the only `ct-ui` layer that touches GPUI types; all registry,
//! shortcut, theme and config logic lives in display-free modules so it can be
//! unit-tested headless.

use crate::commands::CommandRegistry;
use crate::shell_state::ShellState;
use crate::theme::{Color, ShellColors, ThemeRegistry};
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, Rgba, Styled,
    Window, WindowBounds, WindowOptions, div, px, size,
};

/// Name shown when no document is loaded.
pub const APP_NAME: &str = "CherryTree RustCT";

/// Root view of the application shell.
pub struct ShellApp {
    state: ShellState,
    colors: ShellColors,
    commands: CommandRegistry,
    themes: ThemeRegistry,
}

impl ShellApp {
    /// Construct the root view. Registries are already built; the constructor
    /// only wires them into the entity state.
    pub fn new(
        state: ShellState,
        colors: ShellColors,
        commands: CommandRegistry,
        themes: ThemeRegistry,
        _cx: &mut Context<Self>,
    ) -> Self {
        Self {
            state,
            colors,
            commands,
            themes,
        }
    }

    /// Access the shell state (read-only inspection by tests / later tasks).
    pub fn state(&self) -> &ShellState {
        &self.state
    }

    /// Access the built-in command registry.
    pub fn commands(&self) -> &CommandRegistry {
        &self.commands
    }

    /// Access the theme registry.
    pub fn themes(&self) -> &ThemeRegistry {
        &self.themes
    }

    fn rgba(color: Color) -> Rgba {
        Rgba {
            r: color.r as f32 / 255.0,
            g: color.g as f32 / 255.0,
            b: color.b as f32 / 255.0,
            a: 1.0,
        }
    }

    /// Build the window options from the current shell geometry/title.
    pub fn window_options(state: &ShellState, cx: &App) -> WindowOptions {
        let bounds = Bounds::centered(
            None,
            size(
                px(state.geometry.width as f32),
                px(state.geometry.height as f32),
            ),
            cx,
        );
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui_kit::TitlebarOptions {
                title: Some(state.title.clone().into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            focus: true,
            show: true,
            ..WindowOptions::default()
        }
    }

    fn placeholder(label: &str, fg: Rgba) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_center()
            .px(px(12.0))
            .py(px(6.0))
            .text_color(fg)
            .child(label.to_string())
    }
}

impl Render for ShellApp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let background = Self::rgba(self.colors.background);
        let foreground = Self::rgba(self.colors.foreground);

        let menu_bar = self
            .state
            .visibility
            .menubar
            .then(|| Self::placeholder("Menu bar (T4.1 shell placeholder)", foreground));
        let toolbar = self
            .state
            .visibility
            .toolbar
            .then(|| Self::placeholder("Toolbar (T4.1 shell placeholder)", foreground));
        let statusbar = self
            .state
            .visibility
            .statusbar
            .then(|| Self::placeholder("Status bar (T4.4 slot)", foreground));

        let tree_slot = self.state.visibility.tree.then(|| {
            div()
                .flex()
                .flex_col()
                .w(px(180.0))
                .child(Self::placeholder("Tree sidebar (T4.2 slot)", foreground))
        });

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .children(menu_bar)
            .children(toolbar)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .size_full()
                    .children(tree_slot)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .size_full()
                            .child(Self::placeholder("Editor (T4.3 slot)", foreground)),
                    ),
            )
            .children(statusbar)
    }
}

/// Construct the root entity for `open_window`.
pub fn spawn_shell(
    state: ShellState,
    colors: ShellColors,
    commands: CommandRegistry,
    themes: ThemeRegistry,
    cx: &mut App,
) -> Entity<ShellApp> {
    cx.new(|cx| ShellApp::new(state, colors, commands, themes, cx))
}
