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
    answering: bool,
    pub(super) install: welcome::Install,
    pub(super) question: Option<Tree>,
}

impl Host {
    pub(crate) fn present(&mut self, page: Option<SectionId>) {
        if present(page, (self.session.snapshot_provider)().welcome.is_some()) {
            self.welcome.active = true;
            let _ = (self.session.on_change)(PreferencesChange::WelcomeShown);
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
        let tree = Tree::of(root);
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
        if self.welcome.answering {
            return;
        }
        let model = (self.session.snapshot_provider)();
        if let Some(question) = self.welcome.question.take() {
            let yes = *node
                == tessera_ui::preferences::pages::dialogs::confirm_button_id(&question.root().id)
                && matches!(edit, Edit::Press);
            self.welcome.install.answer(&model, yes);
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
                    Services {
                        focus: Box::new(|_| {}),
                        copy: Box::new(|_| {}),
                        run: Box::new(|_| {}),
                        focus_page: Box::new(|_| {}),
                        paint_dialog: Rc::new(|_, _| {}),
                        after: Box::new(|_, _| {}),
                    },
                );
                host.present(None);
                host.resized(430, 540);
                assert!(host.welcome.active);
                host.welcome_event(&welcome::id().child("login"), Edit::Toggle(false));
                match answer {
                    Some(WelcomePress::Closed) => {
                        host.escape();
                        host.closed();
                    }
                    Some(WelcomePress::NotNow) => host
                        .welcome_event(&welcome::id().child("footer").child("later"), Edit::Press),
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
}
