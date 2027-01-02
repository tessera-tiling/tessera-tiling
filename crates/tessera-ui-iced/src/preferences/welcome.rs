// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::{WelcomePress, welcome};

pub(super) struct Welcome {
    pub(super) active: bool,
    answering: bool,
    /// The size of this window; the host keeps the one of Preferences.
    pub(super) size: (u32, u32),
    pub(super) install: welcome::Install,
    pub(super) question: Option<Tree>,
}

impl Default for Welcome {
    fn default() -> Self {
        Self {
            active: false,
            answering: false,
            size: (welcome::WIDTH, welcome::HEIGHT),
            install: Default::default(),
            question: None,
        }
    }
}

impl Host {
    pub(crate) fn present(&mut self, page: Option<SectionId>) {
        (self.services.raise)();
        match welcome::destination(page, (self.session.snapshot_provider)().welcome.is_some()) {
            welcome::Destination::Welcome => {
                // An open window keeps its size, so this page opens one of its own.
                if !self.welcome.active && self.state.visible() {
                    (self.close)();
                }
                self.welcome.active = true;
                let _ = (self.session.on_change)(PreferencesChange::WelcomeShown);
                self.redraw();
            }
            welcome::Destination::Preferences(page) => self.open(page),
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
        let tree = Tree::of(root);
        let localizer = self.session.spoken();
        let (width, height) = self.welcome.size;
        let size = Size { width, height };
        let compact = welcome::stack_actions(width);
        let design = self.store.context().0;
        let direction = direction_of(&localizer);
        let realized = view::draw(
            self.driver.realizer_mut(),
            &tree,
            &IcedTable,
            Viewport { size, compact },
            direction,
            &self.drawn,
            &localizer,
            |node, width| {
                measure_with_design(node, width, &localizer, design, direction == Direction::Rtl)
            },
        );
        debug_assert!(realized.is_ok(), "{realized:?}");
        self.store.set_direction(direction == Direction::Rtl);
        (self.paint)(
            surface_draw::plan(&self.store, Surface::Secondary),
            self.welcome.size,
            self.dark.get(),
        );
    }

    pub(super) fn welcome_event(&mut self, node: &NodeId, edit: Edit) {
        if self.welcome.answering {
            return;
        }
        let model = (self.session.snapshot_provider)();
        if let Some(question) = self.welcome.question.take() {
            self.welcome
                .install
                .answer(&model, welcome::confirms(question.root(), node, &edit));
            self.sync_sheet();
        } else if *node == welcome::main_button()
            && matches!(edit, Edit::Press)
            && let Some(prompt) = self.welcome.install.ask(&model)
        {
            self.welcome.question = Some(prompt);
            self.sync_sheet();
        } else if let Some(state) = model.welcome
            && let Some(welcome::Action::Change(change)) = welcome::event(state, node, edit)
        {
            self.welcome.answering = matches!(change, PreferencesChange::PressWelcome(_));
            if (self.session.on_change)(change).is_err() {
                self.welcome.answering = false;
            }
        }
        self.redraw();
    }

    pub(super) fn dismiss_welcome(&mut self) {
        if self.welcome.answering {
            return;
        }
        if self.welcome.question.take().is_some() {
            self.welcome
                .install
                .answer(&(self.session.snapshot_provider)(), false);
            self.sync_sheet();
        } else {
            let close = PreferencesChange::PressWelcome(WelcomePress::Closed);
            self.welcome.answering = (self.session.on_change)(close).is_ok();
            self.redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::preferences::{Welcome as Question, pages::notices::state::NoticesState, wire};

    #[test]
    fn welcome_window_local_and_wire_controls_close_once() {
        for remote in [false, true] {
            for answer in [
                Some(WelcomePress::Closed),
                Some(WelcomePress::NotNow),
                Some(WelcomePress::Arrange),
                None,
            ] {
                let words = Rc::new(tessera_i18n::Localizer::with_locale("en"));
                let mut model = tessera_ui::PreferencesModel::new(&words);
                model.welcome = Some(Question {
                    can_arrange: true,
                    needs_permission: false,
                    start_at_login: Some(true),
                });
                let state = Rc::new(RefCell::new(model));
                let changes = Rc::new(RefCell::new(Vec::new()));
                let snapshot = state.clone();
                let sent = changes.clone();
                let session = WindowSession::new(
                    words,
                    Rc::new(move |change| {
                        let change = if remote {
                            wire::decode_change(&wire::encode_change(&change)).unwrap()
                        } else {
                            change
                        };
                        sent.borrow_mut().push(change);
                        Ok(())
                    }),
                    Rc::new(move || {
                        let model = snapshot.borrow();
                        if remote {
                            wire::decode_model(&wire::encode_model(&model)).unwrap()
                        } else {
                            model.clone()
                        }
                    }),
                    NoticesState::new(window_id(), content_id(), false, true),
                );
                let mut host = Host::new(
                    session,
                    DrawnValues::DEFAULT,
                    Box::new(|_, _, _| {}),
                    Box::new(|| {}),
                    crate::preferences::tests::services(),
                );
                host.present(None);
                host.resized(430, 540);
                assert!(host.welcome.active);
                host.welcome_event(&welcome::login(), Edit::Toggle(false));
                match answer {
                    Some(WelcomePress::Closed) => {
                        host.escape();
                        host.closed();
                    }
                    Some(WelcomePress::NotNow) => {
                        host.welcome_event(&welcome::later_button(), Edit::Press)
                    }
                    Some(WelcomePress::Arrange) => {
                        host.welcome_event(&welcome::main_button(), Edit::Press)
                    }
                    None => {}
                }
                state.borrow_mut().welcome = None;
                host.session_changed();
                assert!(!host.welcome.active);
                let mut expected = vec![
                    PreferencesChange::WelcomeShown,
                    PreferencesChange::SetWelcomeStartAtLogin(false),
                ];
                expected.extend(answer.map(PreferencesChange::PressWelcome));
                assert_eq!(*changes.borrow(), expected);
            }
        }
    }

    /// Each window opens at the size that the core gives it, also when it takes the place of the
    /// other one.
    #[test]
    fn the_first_window_and_preferences_open_at_their_own_size() {
        let words = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let mut model = tessera_ui::PreferencesModel::new(&words);
        model.welcome = Some(Question {
            can_arrange: true,
            needs_permission: false,
            start_at_login: Some(true),
        });
        let state = Rc::new(RefCell::new(model));
        let snapshot = state.clone();
        let session = WindowSession::new(
            words,
            Rc::new(|_| Ok(())),
            Rc::new(move || snapshot.borrow().clone()),
            NoticesState::new(window_id(), content_id(), false, true),
        );
        // The loop opens a window at the size of its first paint; a repaint never resizes it.
        let opened = Rc::new(Cell::new(None));
        let (painted, closed) = (opened.clone(), opened.clone());
        let mut host = Host::new(
            session,
            DrawnValues::DEFAULT,
            Box::new(move |_, size, _| painted.set(painted.get().or(Some(size)))),
            Box::new(move || closed.set(None)),
            crate::preferences::tests::services(),
        );
        let first = Some((welcome::WIDTH, welcome::HEIGHT));
        let spec = WindowSpec::PREFERENCES;
        let preferences = Some((spec.width(), spec.height()));

        host.present(None);
        assert_eq!(opened.get(), first, "the first window");
        host.resized(500, 600);
        host.present(Some(SectionId::Session));
        assert_eq!(opened.get(), preferences, "a page over the first window");
        assert!(!host.compact(), "the page has the room of its own window");
        host.present(None);
        assert_eq!(opened.get(), first, "the first window over a page");
        host.resized(500, 600);
        state.borrow_mut().welcome = None;
        host.session_changed();
        assert_eq!(opened.get(), None, "the end of the question");
        host.present(None);
        assert_eq!(opened.get(), preferences, "Preferences after the question");
    }
}
