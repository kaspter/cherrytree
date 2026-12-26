//! GPUI Linux stack spike for T0.3.
//!
//! Builds a gpui-rich document with character styles and an inline image and
//! renders it through a gpui-kit / gpui-rich window.

use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, Styled, Window,
    WindowBounds, WindowOptions, div, px, size,
};
use gpui_rich::model::inline::{ImageAssetId, InlineVAlign};
use gpui_rich::model::style::{FontWeight, RgbaColor, StyleId};
use gpui_rich::prelude::*;

struct SpikeApp {
    document_view: Entity<RichDocumentView>,
}

impl SpikeApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut document = Document::new();
        document.add_paragraph(
            InlineContent::plain("CherryTree RustCT — GPUI Linux spike"),
            BlockStyle::named(StyleId::TITLE),
        );

        let mut styled = InlineContent::empty();
        styled.push_text("Plain text, ", InlineStyle::default());
        styled.push_text("bold", InlineStyle::bold());
        styled.push_text(", ", InlineStyle::default());
        styled.push_text("italic", InlineStyle::italic());
        styled.push_text(", ", InlineStyle::default());
        styled.push_text(
            "blue 18pt",
            InlineStyle::default()
                .with_font_size(18.0)
                .with_weight(FontWeight::SEMIBOLD)
                .with_color(RgbaColor::rgb(0x0b, 0x57, 0xd0)),
        );
        styled.push_text(", and a ", InlineStyle::default());
        styled.push_text(
            "highlighted span",
            InlineStyle::default().with_background(RgbaColor::rgba(0xff, 0xd4, 0x3b, 0x6b)),
        );
        styled.push_text(".", InlineStyle::default());
        document.add_paragraph(styled, BlockStyle::default());

        let mut image_line = InlineContent::empty();
        image_line.push_text("Inline image: ", InlineStyle::default());
        if let Ok(asset_id) = ImageAssetId::new(concat!(
            "data:image/png;base64,",
            "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGO4ppLC0fAEAAlLAsu5bKHnAAAAAElFTkSuQmCC"
        )) {
            image_line.push_object(
                InlineObject::Image {
                    asset_id,
                    alt: "Two-color swatch".into(),
                    width_pt: 120.0,
                    height_pt: 60.0,
                    valign: InlineVAlign::Middle,
                },
                InlineStyle::default(),
            );
        }
        image_line.push_text(" (gpui-rich inline object)", InlineStyle::default());
        document.add_paragraph(image_line, BlockStyle::default());

        document.add_paragraph(
            InlineContent::plain("中文渲染检查：节点、富文本、表格、代码框。"),
            BlockStyle::default(),
        );

        let mut policy = InteractionPolicy::editable();
        policy.editing.input_rules = true;

        let document_view = cx.new(|cx| {
            let mut view = RichDocumentView::new_with_config(
                document,
                ViewConfig::default()
                    .with_policy(policy)
                    .with_theme(ThemeSource::FollowApp),
                cx,
            );
            view.register_markdown_input_rules();
            view
        });

        Self { document_view }
    }
}

impl Render for SpikeApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.document_view.read(cx).active_theme(cx);
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.canvas.surface_background)
            .child(
                gpui_kit::base::FocusableExt::focus_ring(RichEditor::new(&self.document_view), false)
                    .flex_1()
                    .size_full(),
            )
    }
}

fn main() {
    gpui_kit::application().run(|cx: &mut App| {
        gpui_kit::init(cx);
        register_default_keybindings(cx);

        let bounds = Bounds::centered(None, size(px(900.0), px(680.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        if let Err(error) =
            gpui_kit::open_window(options, cx, |_window, cx| cx.new(SpikeApp::new))
        {
            eprintln!("gpui_linux_spike: failed to open window: {error}");
        }
    });
}
