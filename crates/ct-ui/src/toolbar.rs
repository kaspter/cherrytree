//! T8.3 real toolbar component.
//!
//! The upstream default toolbar is assembled in `ct_menu_ui.cc:29-108` from the
//! `toolbarUiList` configuration (`ct_const.h:261-270` `TOOLBAR_VEC_DEFAULT`):
//! plain tool buttons, one split button (Open File + Recent Documents) and
//! vertical separators. This module reproduces that layout as a display-free
//! model plus a GPUI view projection.
//!
//! The frozen layout/order/labels/tooltips are transcribed from
//! `docs/rust/spec/ui-assets/toolbars.md` §1; button icons come from the
//! command registry `image` field and resolve against the embedded SVG
//! manifest. Clicking a button dispatches the command id to the adapter
//! callback; action bodies, shortcut binding and the recent-documents
//! dropdown are wired by T8.6 / later waves, so no fake processor is
//! registered here.
//!
//! Upstream references:
//! - `out/oracle-src/src/ct/ct_menu_ui.cc:29-108` (`_get_ui_str_toolbars`)
//! - `out/oracle-src/src/ct/ct_menu.cc:267` (`build_toolbars`)
//! - `out/oracle-src/src/ct/ct_main_win.cc:305-306` (toolbar packing)
//! - `out/oracle-src/src/ct/ct_menu_actions.cc:429-442` (visibility / icon size)

use std::sync::Arc;

use gpui_kit::{
    App, AppContext, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    Rgba, Styled, Svg, Window, div, px, svg,
};

use crate::click_id::clickable;
use crate::commands::{ActionContext, CommandDef, CommandRegistry};
use crate::i18n::I18n;
use crate::theme::ShellColors;
use crate::tree::icon_bytes;

/// Toolbar button icon edge, in pixels (upstream default toolbar icon size).
const ICON_PX: f32 = 16.0;
/// Toolbar row height, in pixels.
const ROW_HEIGHT_PX: f32 = 30.0;

/// One frozen layout entry from `TOOLBAR_VEC_DEFAULT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LayoutEntry {
    command_id: &'static str,
    kind: EntryKind,
    group: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    /// Plain `GtkToolButton`.
    Button,
    /// `GtkMenuToolButton`: main button plus the Recent Documents dropdown.
    SplitButton,
    /// `GtkSeparatorToolItem` between groups.
    Separator,
}

/// Frozen default toolbar layout (`toolbars.md` §1, 43 elements: 37 buttons,
/// one of which is the Open File split button, plus 6 separators).
///
/// Group numbers follow the segments between consecutive separators. The
/// recent-documents dropdown of the split button (`ct_open_file`) is deferred
/// to T8.6; the split button itself is rendered with a chevron hint.
const LAYOUT: [LayoutEntry; 43] = [
    LayoutEntry {
        command_id: "tree_add_node",
        kind: EntryKind::Button,
        group: 0,
    },
    LayoutEntry {
        command_id: "tree_add_subnode",
        kind: EntryKind::Button,
        group: 0,
    },
    LayoutEntry {
        command_id: "",
        kind: EntryKind::Separator,
        group: 0,
    },
    LayoutEntry {
        command_id: "go_node_prev",
        kind: EntryKind::Button,
        group: 1,
    },
    LayoutEntry {
        command_id: "go_node_next",
        kind: EntryKind::Button,
        group: 1,
    },
    LayoutEntry {
        command_id: "",
        kind: EntryKind::Separator,
        group: 1,
    },
    LayoutEntry {
        command_id: "ct_open_folder",
        kind: EntryKind::Button,
        group: 2,
    },
    LayoutEntry {
        command_id: "ct_open_file",
        kind: EntryKind::SplitButton,
        group: 2,
    },
    LayoutEntry {
        command_id: "ct_save",
        kind: EntryKind::Button,
        group: 2,
    },
    LayoutEntry {
        command_id: "export_pdf",
        kind: EntryKind::Button,
        group: 2,
    },
    LayoutEntry {
        command_id: "",
        kind: EntryKind::Separator,
        group: 2,
    },
    LayoutEntry {
        command_id: "find_in_allnodes",
        kind: EntryKind::Button,
        group: 3,
    },
    LayoutEntry {
        command_id: "",
        kind: EntryKind::Separator,
        group: 3,
    },
    LayoutEntry {
        command_id: "handle_bull_list",
        kind: EntryKind::Button,
        group: 4,
    },
    LayoutEntry {
        command_id: "handle_num_list",
        kind: EntryKind::Button,
        group: 4,
    },
    LayoutEntry {
        command_id: "handle_todo_list",
        kind: EntryKind::Button,
        group: 4,
    },
    LayoutEntry {
        command_id: "fmt_indent",
        kind: EntryKind::Button,
        group: 4,
    },
    LayoutEntry {
        command_id: "fmt_unindent",
        kind: EntryKind::Button,
        group: 4,
    },
    LayoutEntry {
        command_id: "",
        kind: EntryKind::Separator,
        group: 4,
    },
    LayoutEntry {
        command_id: "handle_image",
        kind: EntryKind::Button,
        group: 5,
    },
    LayoutEntry {
        command_id: "handle_table",
        kind: EntryKind::Button,
        group: 5,
    },
    LayoutEntry {
        command_id: "handle_codebox",
        kind: EntryKind::Button,
        group: 5,
    },
    LayoutEntry {
        command_id: "handle_latex",
        kind: EntryKind::Button,
        group: 5,
    },
    LayoutEntry {
        command_id: "handle_embfile",
        kind: EntryKind::Button,
        group: 5,
    },
    LayoutEntry {
        command_id: "handle_link",
        kind: EntryKind::Button,
        group: 5,
    },
    LayoutEntry {
        command_id: "handle_anchor",
        kind: EntryKind::Button,
        group: 5,
    },
    LayoutEntry {
        command_id: "",
        kind: EntryKind::Separator,
        group: 5,
    },
    LayoutEntry {
        command_id: "fmt_clone",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_latest",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_rm",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_color_fg",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_color_bg",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_bold",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_italic",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_underline",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_strikethrough",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_h1",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_h2",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_h3",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_small",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_subscript",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_superscript",
        kind: EntryKind::Button,
        group: 6,
    },
    LayoutEntry {
        command_id: "fmt_monospace",
        kind: EntryKind::Button,
        group: 6,
    },
];

/// Snapshot driving runtime sensitivity, supplied by the shell at render.
///
/// Upstream disables actions whose context does not match the active node
/// (`ct_menu_actions.cc` sensitivity updates); the read-only gate is the
/// registry `editable` flag. T8.6 refreshes this snapshot on selection /
/// document / read-only changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ToolbarSensitivity {
    /// A document is open; non-global actions are disabled without one.
    pub document_open: bool,
    /// The selected node is editable; `editable` actions are disabled otherwise.
    pub node_editable: bool,
}

/// One resolved toolbar button (plain or split).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolbarButton {
    /// Stable upstream action id, dispatched to the adapter on click.
    pub command_id: &'static str,
    /// Segment between separators (0-based), aligned to the frozen layout.
    pub group: u8,
    /// `true` for the Open File + Recent Documents split button.
    pub split_recent: bool,
    /// Label with the GTK mnemonic marker stripped (registry value).
    pub label: String,
    /// Upstream stock icon name (registry `image` field).
    pub icon: &'static str,
    /// Tooltip text: description plus normalized shortcut, or empty when the
    /// `toolbarTooltips` switch is off (upstream `ct_menu_ui.cc:48-50`).
    pub tooltip: String,
    /// Normalized shortcut label, when the command has a built-in accelerator.
    pub shortcut_label: Option<String>,
    /// Sensitivity derived from the registry metadata and the snapshot.
    pub enabled: bool,
    /// The icon name resolves to an embedded SVG asset.
    pub icon_available: bool,
}

/// A toolbar layout element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolbarElement {
    /// A tool button (plain or split).
    Button(ToolbarButton),
    /// Vertical separator between groups.
    Separator,
}

/// Build failure: a frozen layout entry references an unknown command id.
#[derive(Debug, thiserror::Error)]
pub enum ToolbarError {
    /// A frozen layout entry references an id absent from the registry.
    #[error("toolbar command id not registered: {0}")]
    UnknownCommand(String),
}

/// Display-free resolved toolbar model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolbarModel {
    /// Elements in frozen order.
    pub elements: Vec<ToolbarElement>,
    /// Whether tooltips are enabled (`toolbarTooltips` config switch).
    pub show_tooltips: bool,
}

impl ToolbarModel {
    /// Resolve the frozen default layout against the command registry without
    /// localization (labels/descriptions keep the English msgid).
    ///
    /// Every frozen entry must exist in the registry; an unknown id fails
    /// explicitly instead of rendering a placeholder or a fake processor.
    pub fn from_registry(
        registry: &CommandRegistry,
        sensitivity: ToolbarSensitivity,
        show_tooltips: bool,
    ) -> Result<Self, ToolbarError> {
        Self::build(registry, sensitivity, show_tooltips, None)
    }

    /// Resolve the frozen default layout with localized labels/descriptions.
    ///
    /// Missing translations fall back to the English msgid via [`I18n::tr`].
    pub fn from_registry_localized(
        registry: &CommandRegistry,
        i18n: &I18n,
        sensitivity: ToolbarSensitivity,
        show_tooltips: bool,
    ) -> Result<Self, ToolbarError> {
        Self::build(registry, sensitivity, show_tooltips, Some(i18n))
    }

    fn build(
        registry: &CommandRegistry,
        sensitivity: ToolbarSensitivity,
        show_tooltips: bool,
        i18n: Option<&I18n>,
    ) -> Result<Self, ToolbarError> {
        let mut elements = Vec::with_capacity(LAYOUT.len());
        for entry in LAYOUT.iter() {
            let element = match entry.kind {
                EntryKind::Separator => ToolbarElement::Separator,
                EntryKind::Button | EntryKind::SplitButton => {
                    let Some(def) = registry.by_id(entry.command_id) else {
                        return Err(ToolbarError::UnknownCommand(entry.command_id.to_string()));
                    };
                    ToolbarElement::Button(resolve_button(
                        def,
                        entry.kind,
                        entry.group,
                        sensitivity,
                        show_tooltips,
                        i18n,
                    ))
                }
            };
            elements.push(element);
        }
        Ok(Self {
            elements,
            show_tooltips,
        })
    }

    /// Re-evaluate `enabled` through a router/application availability predicate.
    ///
    /// The predicate combines with the base sensitivity (context / editable)
    /// with AND semantics: a button stays enabled only when both the snapshot
    /// and the predicate agree. The T8.6 adapter wires the `CommandRouter`
    /// Ready state here; a `false` result also blocks the click callback.
    pub fn apply_availability<F: Fn(&str) -> bool>(&mut self, predicate: F) {
        for element in &mut self.elements {
            if let ToolbarElement::Button(button) = element {
                button.enabled = button.enabled && predicate(button.command_id);
            }
        }
    }

    /// All buttons in frozen order (separators skipped).
    pub fn buttons(&self) -> impl Iterator<Item = &ToolbarButton> {
        self.elements.iter().filter_map(|element| match element {
            ToolbarElement::Button(button) => Some(button),
            ToolbarElement::Separator => None,
        })
    }

    /// Number of separator elements.
    pub fn separator_count(&self) -> usize {
        self.elements
            .iter()
            .filter(|element| matches!(element, ToolbarElement::Separator))
            .count()
    }

    /// Total element count (buttons + separators).
    pub fn element_count(&self) -> usize {
        self.elements.len()
    }

    /// Look up a resolved button by command id.
    pub fn button(&self, command_id: &str) -> Option<&ToolbarButton> {
        self.buttons()
            .find(|button| button.command_id == command_id)
    }
}

/// Derive sensitivity from the registry metadata and the snapshot.
fn is_enabled(def: &CommandDef, sensitivity: ToolbarSensitivity) -> bool {
    let context_ok = matches!(def.context, ActionContext::Global) || sensitivity.document_open;
    let edit_ok = !def.editable || sensitivity.node_editable;
    context_ok && edit_ok
}

/// Presentation label for a built-in accelerator.
///
/// `KeyBinding::display()` lowercases function keys (`f7`); the upstream
/// tooltip shows `F7`. The capitalization belongs to the keys module and is
/// registered as a follow-up there; this presentation wrapper keeps the
/// toolbar tooltip aligned with the upstream label without touching
/// `keys.rs` (read-only for this task).
fn accelerator_label(binding: &crate::keys::KeyBinding) -> String {
    let mut label = binding.display();
    if let Some(digits) = label.strip_prefix('f')
        && !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        label = format!("F{digits}");
    }
    label
}

/// Compose tooltip text and shortcut label from a (possibly translated)
/// description.
///
/// Upstream format: description followed by the accelerator in parentheses
/// (`ct_menu_ui.cc:48-50`). When tooltips are disabled the tooltip is empty;
/// the shortcut label is still kept so the adapter can render it elsewhere.
fn resolve_tooltip(
    description: &str,
    binding: Option<&crate::keys::KeyBinding>,
    show_tooltips: bool,
) -> (String, Option<String>) {
    let shortcut_label = binding.map(accelerator_label);
    let tooltip = match show_tooltips {
        false => String::new(),
        true => match &shortcut_label {
            Some(label) => format!("{description} ({label})"),
            None => description.to_string(),
        },
    };
    (tooltip, shortcut_label)
}

fn resolve_button(
    def: &CommandDef,
    kind: EntryKind,
    group: u8,
    sensitivity: ToolbarSensitivity,
    show_tooltips: bool,
    i18n: Option<&I18n>,
) -> ToolbarButton {
    let label = i18n.map_or_else(|| def.label.to_string(), |i18n| i18n.tr(def.label));
    let description = i18n.map_or_else(
        || def.description.to_string(),
        |i18n| i18n.tr(def.description),
    );
    let (tooltip, shortcut_label) =
        resolve_tooltip(&description, def.binding.as_ref(), show_tooltips);
    let split_recent = kind == EntryKind::SplitButton;
    ToolbarButton {
        command_id: def.id,
        group,
        split_recent,
        label,
        icon: def.icon,
        tooltip,
        shortcut_label,
        enabled: is_enabled(def, sensitivity),
        icon_available: icon_bytes(def.icon).is_some(),
    }
}

// ---------------------------------------------------------------------------
// GPUI view projection.
// ---------------------------------------------------------------------------

/// Callback invoked when a toolbar button is activated.
///
/// The adapter (T8.6) receives the command id; this module never executes the
/// action itself.
pub type ActivateCallback = Arc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Per-command availability predicate supplied by the shell/router.
///
/// Returns `false` to mark the command unavailable; the button renders dimmed
/// and its click callback is not invoked.
pub type AvailabilityPredicate = Arc<dyn Fn(&str) -> bool + 'static>;

/// GPUI toolbar view.
pub struct ToolbarView {
    model: ToolbarModel,
    colors: ShellColors,
    on_activate: Option<ActivateCallback>,
    availability: Option<AvailabilityPredicate>,
}

impl ToolbarView {
    /// Construct the view from a resolved model.
    pub fn new(model: ToolbarModel, colors: ShellColors) -> Self {
        Self {
            model,
            colors,
            on_activate: None,
            availability: None,
        }
    }

    /// Register the activation adapter callback.
    pub fn set_on_activate(&mut self, callback: ActivateCallback) {
        self.on_activate = Some(callback);
    }

    /// Register a live availability predicate (router Ready state).
    ///
    /// Combined with the model's base sensitivity with AND semantics; a
    /// `false` result blocks the button visually and its click callback.
    pub fn set_availability(&mut self, predicate: AvailabilityPredicate) {
        self.availability = Some(predicate);
    }

    /// Access the resolved model (tests / shell inspection).
    pub fn model(&self) -> &ToolbarModel {
        &self.model
    }

    /// Resolve the effective enabled state for a button, including the live
    /// availability predicate.
    fn is_enabled(&self, button: &ToolbarButton) -> bool {
        button.enabled
            && self
                .availability
                .as_ref()
                .is_none_or(|predicate| predicate(button.command_id))
    }

    /// Dispatch an activated command id to the adapter (T8.6 wiring).
    fn activate(&mut self, command_id: &str, window: &mut Window, cx: &mut App) {
        if let Some(callback) = &self.on_activate {
            callback(command_id, window, cx);
        }
    }
}

impl Render for ToolbarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let colors = self.colors;

        let mut root = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(2.0))
            .px(px(6.0))
            .h(px(ROW_HEIGHT_PX));

        for element in &self.model.elements {
            match element {
                ToolbarElement::Separator => {
                    root = root.child(separator_element(colors));
                }
                ToolbarElement::Button(button) => {
                    let enabled = self.is_enabled(button);
                    root = root.child(button_element(button, enabled, colors, entity.clone()));
                }
            }
        }
        root
    }
}

/// Vertical group separator.
fn separator_element(colors: ShellColors) -> Div {
    let fg = rgba(colors.foreground, 0.35);
    div()
        .flex()
        .items_center()
        .px(px(4.0))
        .h(px(ROW_HEIGHT_PX))
        .child(div().w(px(1.0)).h(px(18.0)).bg(fg))
}

/// One tool button: an icon-only tool button (upstream GTK toolbar).
///
/// The button renders the 16px SVG; the label stays in the tooltip only. When
/// the embedded icon is missing the label text is kept as a defensive fallback
/// (`toolbars.md` §3). The split button keeps its chevron indicator.
fn button_element(
    button: &ToolbarButton,
    enabled: bool,
    colors: ShellColors,
    entity: Entity<ToolbarView>,
) -> Div {
    let fg = rgba(colors.foreground, if enabled { 1.0 } else { 0.40 });
    let icon: Option<Svg> = icon_bytes(button.icon).map(|bytes| {
        svg()
            .data(bytes)
            .w(px(ICON_PX))
            .h(px(ICON_PX))
            .flex_none()
            .text_color(fg)
    });

    let mut el = clickable(
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .min_w(px(ICON_PX + 8.0))
            .px(px(4.0))
            .py(px(3.0))
            .text_color(fg),
        format!("toolbar-button:{}", button.command_id),
    );

    if enabled {
        let command_id = button.command_id;
        let target = entity.clone();
        el.interactivity().on_click(move |_event, window, cx| {
            target.update(cx, |this, _cx| this.activate(command_id, window, _cx));
        });
    }

    if !button.tooltip.is_empty() {
        let tooltip_text = button.tooltip.clone();
        el.interactivity().tooltip(move |_window, cx: &mut App| {
            let tip: Entity<TooltipTipView> = cx.new(|_cx| TooltipTipView {
                text: tooltip_text.clone(),
            });
            tip.into()
        });
    }

    match icon {
        Some(icon) => el = el.child(icon),
        // Defensive fallback: upstream shows the label when no icon resolves.
        None => el = el.child(button.label.clone()),
    }
    if button.split_recent {
        el = el.child(div().flex_none().text_color(fg).child("▾"));
    }
    el
}

/// Lightweight hover tooltip view rendered by the GPUI tooltip builder.
struct TooltipTipView {
    text: String,
}

impl Render for TooltipTipView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().px(px(6.0)).py(px(3.0)).child(self.text.clone())
    }
}

fn rgba(color: crate::theme::Color, alpha: f32) -> Rgba {
    Rgba {
        r: color.r as f32 / 255.0,
        g: color.g as f32 / 255.0,
        b: color.b as f32 / 255.0,
        a: alpha,
    }
}
