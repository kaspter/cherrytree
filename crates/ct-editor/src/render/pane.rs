//! GPUI-facing read-only pane wrapping a [`RichDocumentView`].
//!
//! This is the third and final pipeline stage (spec §1.1): core → render model
//! → gpui-rich document → hosted view. The pane owns one view entity and
//! exposes node switching plus the link callback exit. It deliberately keeps a
//! narrow surface: shell assembly and event dispatch are owned by T4.1/T4.4.
//!
//! Read-only policy (spec §5): the view is created with
//! [`InteractionPolicy::viewer`], no markdown/input rules or editing handlers
//! are registered, and `open_external_links` stays off so the host decides how
//! to resolve internal/web/file/fold targets.

use ct_core::{Document as CoreDocument, NodeId};
use ct_format::LinkTarget as CoreLinkTarget;
use gpui_rich::gpui::view::{RichDocumentEvent, RichDocumentView, ThemeSource, ViewConfig};
use gpui_rich::gpui_kit::{AppContext, Context, Entity, Subscription};
use gpui_rich::model::command::InteractionPolicy;

use super::builder::build_document;

/// Host pane that renders one CherryTree node as an immutable rich document.
///
/// The underlying view is swapped wholesale via
/// [`replace_document`](RichDocumentView::replace_document) when the selected
/// node changes; the pane itself is not rebuilt.
pub struct ReadonlyPane {
    view: Entity<RichDocumentView>,
    _link_subscription: Option<Subscription>,
}

impl ReadonlyPane {
    /// Build the pane for `node_id`; returns `None` when the node id does not
    /// exist in `document`.
    pub fn new(document: &CoreDocument, node_id: NodeId, cx: &mut Context<Self>) -> Option<Self> {
        let snapshot = build_document(document, node_id)?;
        let view = cx.new(|cx| {
            let mut config = ViewConfig::default()
                .with_policy(InteractionPolicy::viewer())
                .with_theme(ThemeSource::FollowApp);
            config.open_external_links = false;
            RichDocumentView::new_with_config(snapshot, config, cx)
        });
        Some(Self {
            view,
            _link_subscription: None,
        })
    }

    /// Switch the hosted snapshot to another node.
    ///
    /// Returns `false` (and keeps the previous snapshot) when the node id is
    /// absent from the document.
    pub fn show_node(
        &mut self,
        document: &CoreDocument,
        node_id: NodeId,
        cx: &mut Context<Self>,
    ) -> bool {
        match build_document(document, node_id) {
            Some(snapshot) => {
                self.view
                    .update(cx, |view, cx| view.replace_document(snapshot, cx));
                true
            }
            None => false,
        }
    }

    /// Register the link-activation callback.
    ///
    /// The gpui-rich event carries the raw href; it is parsed back into a
    /// structured [`CoreLinkTarget`] so the shell can dispatch webs / node /
    /// file / fold targets consistently with T4.4. Only the latest callback
    /// is held; re-registering replaces the previous subscription.
    pub fn on_link_activated<F>(&mut self, cx: &mut Context<Self>, mut handler: F)
    where
        F: FnMut(CoreLinkTarget, &mut Context<Self>) + 'static,
    {
        let subscription = cx.subscribe(&self.view, move |_pane, _view, event, cx| {
            if let RichDocumentEvent::LinkActivated { href } = event {
                let target = CoreLinkTarget::parse(href);
                handler(target, cx);
            }
        });
        self._link_subscription = Some(subscription);
    }

    /// Borrow the underlying rich document view.
    pub fn view(&self) -> &Entity<RichDocumentView> {
        &self.view
    }
}
