// SPDX-License-Identifier: GPL-3.0-or-later
//! The kind-specific peer traits of `AppKitPeer`: window, list, dialog, toast, recorder, search.

use objc2_app_kit::NSView;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::peers::{
    BoardPeer, CardPeer, DiagramPeer, DialogPeer, ListPeer, SearchPeer, ShortcutRecorderPeer,
    ToastPeer, WindowPeer,
};

use super::native::{Native, Slot};
use super::peer::AppKitPeer;
use crate::preferences::widgets;

impl WindowPeer for AppKitPeer {
    fn present(&mut self) {
        match (&self.native, self.slot()) {
            // The split window takes its size from the window spec, not from its content.
            (Native::Window { window, .. }, Some(Slot::Split { .. })) => window.show(),
            (Native::Window { window, .. }, Some(Slot::Stack(stack))) => {
                window.native().setContentSize(stack.fittingSize());
                window.show();
            }
            _ => {}
        }
    }

    fn close(&mut self) {
        if let Native::Window { window, .. } = &self.native {
            window.close();
        }
    }
}

impl ListPeer for AppKitPeer {
    fn scroll_to(&mut self, row: &NodeId) {
        if let Some(view) = self.scene.borrow().views.get(row) {
            view.scrollRectToVisible(view.bounds());
        }
    }
}

impl CardPeer for AppKitPeer {}

impl BoardPeer for AppKitPeer {}

impl DiagramPeer for AppKitPeer {}

impl DialogPeer for AppKitPeer {
    fn present(&mut self) {
        let Native::Window {
            window,
            sheet,
            declared,
            ..
        } = &self.native
        else {
            return;
        };
        let Some(layout) = declared else {
            window.show();
            return;
        };
        // A modal surface is a sheet of the window it sits over, when it has one.
        let parent = match (sheet, self.parent_slot()) {
            (true, Some(Slot::Stack(over))) => over.window(),
            _ => None,
        };
        widgets::open_dialog(window.native(), parent.as_deref(), layout);
        if let Some(view) = tessera_ui::preferences::pages::dialogs::initial_focus(&self.id)
            .and_then(|id| self.scene.borrow().views.get(&id).cloned())
        {
            widgets::focus_view(&view);
        }
    }

    fn close(&mut self) {
        if let Native::Window { window, .. } = &self.native {
            window.close();
        }
    }

    fn is_open(&self) -> bool {
        matches!(&self.native, Native::Window { window, .. } if window.is_visible())
    }
}

impl ToastPeer for AppKitPeer {
    fn dismiss(&mut self) {
        if let Some(view) = self.native.view() {
            view.setHidden(true);
        }
    }
}

impl ShortcutRecorderPeer for AppKitPeer {
    fn cancel(&mut self) {
        if let Some(window) = self.native.view().and_then(NSView::window) {
            window.makeFirstResponder(None);
        }
    }
}

impl SearchPeer for AppKitPeer {
    fn focus(&mut self) {
        if let Some(view) = self.native.view()
            && let Some(window) = view.window()
        {
            window.makeFirstResponder(Some(view));
        }
    }
}
