// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editor of a page: following it, opening it and the sheets it shows.

use super::*;

impl PageView {
    /// The editor sheet follows the dialog the page holds: it opens with it and closes when the
    /// page has none.
    pub(super) fn follow_editor(&self, editor: &Editor, page: &dyn PreferencesPage) {
        let Some(dialog) = editor_dialog(page) else {
            editor.open.set(false);
            if let Some(sheet) = editor.sheet.borrow().as_ref() {
                sheet.close();
            }
            return;
        };
        editor.open.set(true);
        let Ok(mut form) = editor.realizer.try_borrow_mut() else {
            return;
        };
        let drawn = (self.session.snapshot_provider)().drawn;
        let spoken = self.session.spoken();
        self.realizing.set(true);
        let realized = form.realize(dialog, &drawn, &spoken, Placement::Containers);
        self.realizing.set(false);
        realized.expect("a tree realizes with container placement");
        name_editor(&**form, dialog.root().id.clone());
        self.open_editor(editor, &**form, dialog.root());
        // The form now sits in the sheet, inside the window: the notes can be pointed at.
        form.mounted();
    }

    /// Shows the editor as a sheet over the window of the page: the form is the content of the
    /// window the factory made for the dialog node, which stays hidden between two openings.
    pub(super) fn open_editor(&self, editor: &Editor, form: &dyn TreeRealizer, root: &TreeNode) {
        let Some(window) = form
            .native(&root.id)
            .and_then(|widget| widget.downcast::<gtk4::Window>().ok())
        else {
            return;
        };
        let Some(owner) = self
            .frame
            .widget()
            .root()
            .and_then(|root| root.downcast::<gtk4::Window>().ok())
        else {
            return;
        };
        let sheet = self.sheet_of(editor, root);
        // The factory makes a window for each opening: the sheet takes its form, and the window
        // goes at once, so the editor maps no toplevel of its own.
        if let Some(content) = window.child() {
            window.set_child(None::<&gtk4::Widget>);
            // The title says "New" or "Edit" for this opening.
            sheet.set_title(&window.title().map(String::from).unwrap_or_default());
            sheet.set_child(&content);
            window.destroy();
            // The buttons stay in view when the form scrolls.
            if let Some(footer) = anchored_footer(&root.id).and_then(|id| form.native(&id)) {
                sheet.pin_footer(&footer);
            }
        }
        if let Some(close) = form.native(&root.id.child("close")) {
            sheet.show_transferred_close_button(&close);
        }
        if !sheet.is_open() {
            sheet.present(&owner);
        }
        sheet.set_default_widget(
            default_button(root)
                .and_then(|id| form.native(&id))
                .as_ref(),
        );
    }

    /// The sheet of the editor, made once: each opening puts its form in it.
    pub(super) fn sheet_of(&self, editor: &Editor, root: &TreeNode) -> Rc<Sheet> {
        if let Some(sheet) = editor.sheet.borrow().as_ref() {
            return Rc::clone(sheet);
        }
        let sheet = Sheet::new_owner(&*editor.host, root, "", RULE_EDITOR_NAME);
        // The sheet is closed by its own button and by Escape: the page's Close, outside this
        // handler because the close builds the tree again.
        let close = root.id.child("close");
        sheet.connect_closed({
            let (post, open) = (Rc::clone(&self.post), Rc::clone(&editor.open));
            move || {
                let (post, open, close) = (Rc::clone(&post), Rc::clone(&open), close.clone());
                glib::idle_add_local_once(move || {
                    if open.get() {
                        post(WindowInput::Edit(close, Edit::Press));
                    }
                });
            }
        });
        *editor.sheet.borrow_mut() = Some(Rc::clone(&sheet));
        sheet
    }

    /// Ends the sheet the page holds, for a page that goes.
    pub(in crate::preferences::window) fn end_sheets(&self) {
        if let Some(editor) = &self.editor {
            editor.open.set(false);
            if let Some(sheet) = editor.sheet.borrow().as_ref() {
                sheet.close();
            }
        }
    }
}
