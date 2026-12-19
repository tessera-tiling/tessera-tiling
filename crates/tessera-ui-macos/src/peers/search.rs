// SPDX-License-Identifier: GPL-3.0-or-later
//! The search field and the text box that reports every keystroke.

use std::rc::Rc;

use objc2::Message;
use objc2_app_kit::{NSSearchField, NSSearchFieldCell, NSView};
use objc2_foundation::NSString;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::component::{Look, NodeKind};
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::factory::ResolvedNode;

use super::factory::AppKitFactory;
use super::native::Built;
use super::peer::AppKitPeer;
use crate::preferences::widgets::{self};

impl AppKitFactory {
    pub(super) fn realize_search(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let field = NSSearchField::new(self.mtm);
        self.peer(node, NodeKind::Search, Built::view(field))
    }

    /// A text box that reports what it reads at every keystroke, so a filter narrows while the
    /// user types. The text in edit stays in the box until it becomes an event.
    pub(super) fn realize_text_field(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let events = Rc::clone(&self.events);
        let id = node.id.clone();
        let report = move |text: &str| {
            events(UiEvent::Control {
                node: id.clone(),
                input: Edit::Text(text.to_owned()),
            });
        };
        // The search the page declares is the system search field, with its own clear mark.
        let field = if matches!(node.look, Look::SearchField | Look::ListFilter) {
            widgets::native_search(self.mtm, "", self.escape.clone(), report)
        } else {
            widgets::search_field(self.mtm, "", self.escape.clone(), report)
        };
        if matches!(node.look, Look::SearchField | Look::ListFilter)
            && node.symbol.is_none()
            && let Some(cell) = field
                .view()
                .cell()
                .and_then(|cell| cell.downcast::<NSSearchFieldCell>().ok())
        {
            cell.setSearchButtonCell(None);
        }
        let control = field.view().retain();
        let built = Built {
            // The delegate the box reports through lives as long as the peer does.
            owner: Some(Box::new(field)),
            ..Built::view(control)
        };
        self.peer(node, NodeKind::TextField, built)
    }
}

/// The width a filter over a list has in the wide form, the core's `filter_width`; the compact
/// form stacks it, so it takes the width of the page then. The constraint is made once and
/// follows the form.
pub(super) fn size_filter(view: &NSView, node: &ResolvedNode) {
    let name = NSString::from_str("filter-width");
    let held = view
        .constraints()
        .iter()
        .find(|constraint| constraint.identifier().as_deref() == Some(&*name));
    let width = held.unwrap_or_else(|| {
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        let made = view
            .widthAnchor()
            .constraintEqualToConstant(f64::from(node.drawn.areas.filter_width));
        made.setIdentifier(Some(&name));
        made
    });
    width.setActive(!node.compact);
}
