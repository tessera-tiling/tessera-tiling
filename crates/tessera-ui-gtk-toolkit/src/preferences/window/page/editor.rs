// SPDX-License-Identifier: GPL-3.0-or-later
//! The editor of a page: following it, opening it and the sheets it shows.

use super::*;

impl PageView {
    /// The editor sheet follows the dialog the page holds: it opens with it and closes when the
    /// page has none.
    pub(super) fn follow_editor(&self, editor: &Editor, page: &dyn PreferencesPage) {
        let Some(dialog) = active_sheet(None, Some(page)) else {
            self.end_sheets();
            return;
        };
        if editor
            .sheet
            .borrow()
            .as_ref()
            .is_some_and(|current| current.id != dialog.root().id)
        {
            self.end_sheets();
            editor.sheet.borrow_mut().take();
        }
        let Ok(mut form) = editor.realizer.try_borrow_mut() else {
            return;
        };
        let drawn = (self.session.snapshot_provider)().drawn;
        let spoken = self.session.spoken();
        self.realizing.set(true);
        let realized = form.realize(dialog, &drawn, &spoken, Placement::Containers);
        self.realizing.set(false);
        realized.expect("a tree realizes with container placement");
        if self.section == SectionId::Rules {
            name_editor(&**form, dialog.root().id.clone());
        }
        self.open_editor(editor, &**form, dialog.root());
        // The form now sits in the sheet, inside the window: the notes can be pointed at.
        form.mounted();
        form.show_miniatures(dialog);
    }

    /// Shows the editor as a sheet over the window of the page: the form is the content of the
    /// window the factory made for the dialog node, which stays hidden between two openings.
    pub(super) fn open_editor(&self, editor: &Editor, form: &dyn TreeRealizer, root: &TreeNode) {
        let Some(widget) = form.native(&root.id) else {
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
        if let Some(window) = widget.downcast_ref::<gtk4::Window>() {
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
        } else {
            // A Sheet peer is already a layer. Keep it mounted across draft updates.
            sheet.set_title(
                &root
                    .text
                    .as_ref()
                    .map(|text| text.resolve(&self.session.spoken()))
                    .unwrap_or_default(),
            );
            if widget.parent().is_none() {
                sheet.set_child(&widget);
            }
            widget.set_visible(true);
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

    /// Keep the same native sheet for updates to the same dialog.
    pub(super) fn sheet_of(&self, editor: &Editor, root: &TreeNode) -> Rc<Sheet> {
        if let Some(current) = editor.sheet.borrow().as_ref() {
            current.active.set(true);
            return Rc::clone(&current.sheet);
        }
        let name = editor_name(self.section, root);
        let sheet = Sheet::new_owner(&*editor.host, root, "", name);
        let active = Rc::new(Cell::new(true));
        // The sheet is closed by its own button and by Escape: the page's Close, outside this
        // handler because the close builds the tree again.
        let close = root.id.child("close");
        sheet.connect_closed({
            let (post, open) = (Rc::clone(&self.post), Rc::clone(&active));
            move || {
                // The page closed the sheet itself: it knows, and a press told later would close
                // the editor it may have opened again meanwhile.
                if !open.get() {
                    return;
                }
                let (post, open, close) = (Rc::clone(&post), Rc::clone(&open), close.clone());
                // Ahead of the next input event: at idle priority the close could wait for the end
                // of the fade-out and then hit the editor the reader opened after it.
                glib::source::idle_add_local_full(glib::Priority::HIGH, move || {
                    if open.get() {
                        post(WindowInput::Edit(close.clone(), Edit::Press));
                    }
                    glib::ControlFlow::Break
                });
            }
        });
        *editor.sheet.borrow_mut() = Some(EditorSheet {
            id: root.id.clone(),
            sheet: Rc::clone(&sheet),
            active,
        });
        sheet
    }

    /// Ends the sheet the page holds, for a page that goes.
    pub(in crate::preferences::window) fn end_sheets(&self) {
        self.editor.choices.clear();
        if let Some(current) = self.editor.sheet.borrow().as_ref() {
            current.active.set(false);
            current.sheet.close();
        }
    }
}
