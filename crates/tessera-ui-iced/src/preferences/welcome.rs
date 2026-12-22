// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::{WelcomePress, welcome};

#[test]
fn welcome_window_named_pages_remain_explicit() {
    assert!(present(None, true));
    assert!(!present(Some(SectionId::Application), true));
    assert!(!present(None, false));
}

fn present(page: Option<SectionId>, pending: bool) -> bool {
    page.is_none() && pending
}

#[derive(Default)]
pub(super) struct Welcome {
    pub(super) active: bool,
    pub(super) install: welcome::Install,
    pub(super) question: Option<Tree>,
}

impl Host {
    pub(crate) fn present(&mut self, page: Option<SectionId>) {
        if present(page, (self.session.snapshot_provider)().welcome.is_some()) {
            self.welcome.active = true;
            let _ = self.session.emit(PreferencesChange::WelcomeShown);
            self.redraw();
        } else {
            self.open(page.unwrap_or(SectionId::Application));
        }
    }

    pub(super) fn draw_welcome(&mut self) {
        let model = (self.session.snapshot_provider)();
        let Some(root) = self.welcome.install.tree(&model) else {
            self.welcome = Welcome::default();
            (self.services.paint_dialog)(None, self.dark.get());
            (self.close)();
            return;
        };
        let tree = Tree::new(root).expect("welcome tree");
        let localizer = self.session.spoken();
        let size = Size {
            width: self.size.0,
            height: self.size.1,
        };
        let compact = self.compact();
        let realized = view::draw(
            self.driver.realizer_mut(),
            &tree,
            &IcedTable,
            Viewport { size, compact },
            Direction::Ltr,
            &self.drawn,
            &localizer,
            |node, width| measure(node, width, &localizer),
        );
        debug_assert!(realized.is_ok(), "{realized:?}");
        (self.paint)(
            surface_draw::plan(&self.store, Surface::Secondary),
            self.size,
            self.dark.get(),
        );
    }

    pub(super) fn welcome_event(&mut self, node: &NodeId, edit: Edit) {
        let model = (self.session.snapshot_provider)();
        if let Some(question) = self.welcome.question.take() {
            let yes = *node == question.root().children[2].id && matches!(edit, Edit::Press);
            self.welcome.install.answer(&model, yes);
            self.sync_sheet();
        } else if *node == welcome::main_button()
            && matches!(edit, Edit::Press)
            && let Some(prompt) = self.welcome.install.ask(&model)
        {
            self.welcome.question = Tree::new(prompt).ok();
            self.sync_sheet();
        } else if let Some(state) = model.welcome
            && let Some(welcome::Action::Change(change)) = welcome::event(state, node, edit)
        {
            let _ = self.session.emit(change);
        }
        self.redraw();
    }

    pub(super) fn dismiss_welcome(&mut self) {
        if self.welcome.question.take().is_some() {
            self.welcome
                .install
                .answer(&(self.session.snapshot_provider)(), false);
            self.sync_sheet();
        } else {
            let _ = self
                .session
                .emit(PreferencesChange::PressWelcome(WelcomePress::Closed));
            self.redraw();
        }
    }
}
