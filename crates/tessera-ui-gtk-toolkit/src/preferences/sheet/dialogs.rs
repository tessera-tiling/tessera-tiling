// SPDX-License-Identifier: GPL-3.0-or-later
//! The dialog hosts of the plain and Xfce looks, and the answer for a dialog no look can show.

use super::*;
use tessera_ui::preferences::pages::dialogs::SheetHosting;

/// The dialogs of the plain look: a modal window over the Preferences window.
pub(crate) struct PlainDialogs;

impl DialogHost for PlainDialogs {
    fn dialog(
        &self,
        node: &TreeNode,
        title: &str,
        name: &str,
        body: &gtk4::Widget,
    ) -> Rc<dyn NativeDialog<gtk4::Widget>> {
        self.make_dialog(node, title, name, body, SheetHosting::SeparateWindow)
    }
}

impl PlainDialogs {
    pub(super) fn make_dialog(
        &self,
        node: &TreeNode,
        title: &str,
        name: &str,
        body: &gtk4::Widget,
        hosting: SheetHosting,
    ) -> Rc<dyn NativeDialog<gtk4::Widget>> {
        match PlainDialog::new_mode(
            node,
            title,
            name,
            body,
            hosting == SheetHosting::InsideOwner,
        ) {
            Some(dialog) => dialog,
            None => {
                tracing::warn!(node = %node.id, kind = ?node.kind, "dialog host received a node that is not a sheet, dialog, or question");
                Rc::new(UnsupportedDialog)
            }
        }
    }
}

/// The XFCE look's sheets live on the preferences window rather than a second top-level.
pub(crate) struct XfceDialogs;

impl DialogHost for XfceDialogs {
    fn dialog(
        &self,
        node: &TreeNode,
        title: &str,
        name: &str,
        body: &gtk4::Widget,
    ) -> Rc<dyn NativeDialog<gtk4::Widget>> {
        PlainDialogs.dialog(node, title, name, body)
    }

    fn owner_dialog(
        &self,
        node: &TreeNode,
        title: &str,
        name: &str,
        body: &gtk4::Widget,
    ) -> Rc<dyn NativeDialog<gtk4::Widget>> {
        PlainDialogs.make_dialog(node, title, name, body, SheetHosting::InsideOwner)
    }
}

/// No-op dialog used when a dialog host receives a node that is not a sheet, dialog, or
/// question.
pub struct UnsupportedDialog;

impl NativeDialog<gtk4::Widget> for UnsupportedDialog {
    fn set_title(&self, _title: &str) {}
    fn set_default_widget(&self, _widget: &gtk4::Widget) {}
    fn present(&self, _anchor: &gtk4::Widget) {}
    fn close(&self) {}
    fn is_open(&self) -> bool {
        false
    }
    fn connect_closed(&self, _closed: Rc<dyn Fn()>) {}
    fn pin_footer(&self, _footer: &gtk4::Widget) {}
}
