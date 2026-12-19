// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizing the secondary surfaces: dialogs, questions, sheets, toasts, the HUD, the tray menu, notifications, the shortcut recorder, the area board and the search popup.

use super::*;

impl GtkFactory {
    pub(super) fn realize_dialog(&mut self, node: &ResolvedNode) -> GtkDialog {
        let owner = self.owner_surface(node);
        let built = owned_window(gtk4::Window::builder(), owner.as_ref());
        self.behave(&built, node);
        self.dialog_of(node, built)
    }

    pub(super) fn realize_question(&mut self, node: &ResolvedNode) -> GtkDialog {
        let owner = self.owner_surface(node);
        let built = question_window(owner.as_ref(), container(node).buttons);
        self.behave(&built, node);
        self.dialog_of(node, built)
    }

    pub(super) fn realize_sheet(&mut self, node: &ResolvedNode) -> GtkDialog {
        let size = dialog_size_within(&node.layout, &self.table, Some(self.visible_area(node)));
        let built = sheet_layer(size, node.heading, child(node).anchor, &node.drawn);
        self.default_button(&built.root, node);
        self.dialog_of(node, built)
    }

    pub(super) fn realize_toast(&mut self, node: &ResolvedNode) -> GtkToast {
        let core = self.core(node, toast_line(child(node).anchor, &node.drawn));
        finished(GtkToast { core }, node)
    }

    pub(super) fn realize_secondary_surface(&mut self, node: &ResolvedNode) -> GtkDialog {
        let owner = self.owner_surface(node);
        let built = owned_window(gtk4::Window::builder(), owner.as_ref());
        self.dialog_of(node, built)
    }

    pub(super) fn realize_hud(&mut self, node: &ResolvedNode) -> GtkHudWindow {
        let hud = Rc::new(HudWindow::new(
            &self.app,
            node.drawn.hud,
            Rc::clone(&self.localizer),
        ));
        let card = hud.card().clone();
        let built = Built::new(&card, TextSink::Kept)
            .controlled_by(hud.window())
            .hosting(Slots::Flow(card.clone()), None)
            .free();
        let host = built.host.clone().expect("the HUD card is hosted");
        self.core(node, built);
        self.hud = Some(Rc::clone(&hud));
        finished(GtkHudWindow::new(hud, host), node)
    }

    pub(super) fn realize_tray_menu(&mut self, node: &ResolvedNode) -> SniTrayBackend {
        self.record(node, None);
        SniTrayBackend::new(&node.drawn)
    }

    pub(super) fn realize_menu_item(&mut self, node: &ResolvedNode) -> GtkControl {
        let built = self.pressable(node, false);
        self.control(node, built)
    }

    pub(super) fn realize_notification(
        &mut self,
        node: &ResolvedNode,
    ) -> SystemNotificationBackend {
        self.record(node, None);
        SystemNotificationBackend::new(&node.drawn)
    }

    pub(super) fn realize_shortcut_recorder(&mut self, node: &ResolvedNode) -> GtkRecorder {
        let (button, recording) =
            GtkRecorder::button(Rc::clone(&self.localizer), Rc::new(self.reporter(node)));
        let (core, _) = self.container(
            node,
            Built::new(&button, TextSink::Name(button.clone().upcast())),
        );
        finished(GtkRecorder::new(core, recording), node)
    }

    pub(super) fn realize_area_board(&mut self, node: &ResolvedNode) -> GtkBoard {
        let read = Rc::new(RefCell::new(None));
        let (built, wrap) = board(&read);
        self.boards
            .borrow_mut()
            .insert(node.id.clone(), (wrap.downgrade(), read));
        let core = self.core(node, built);
        finished(GtkBoard { core }, node)
    }

    pub(super) fn realize_search_popup(&mut self, node: &ResolvedNode) -> GtkSearch {
        let built = self.adopted_or(node, results_popover);
        self.search_of(node, built)
    }
}
