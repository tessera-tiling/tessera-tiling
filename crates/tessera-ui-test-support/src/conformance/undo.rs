// SPDX-License-Identifier: GPL-3.0-or-later
//! The part of the Undo contract visible at the provider boundary.
use std::{cell::RefCell, rc::Rc, time::Duration};
use tessera_i18n::{Localizer, ids};
use tessera_ui::preferences::{
    SessionTerms, WindowSession,
    edit::Edit,
    navigation::SectionId,
    pages::{dialogs::DialogRequest, notices::state::NoticesState, page_set::PageSet},
    window_controller::{WindowCommand as Command, WindowController, WindowInput as Input},
};
use tessera_ui::toolkit::{
    component::TextRef,
    id::{NodeId, Surface},
    profile::Profile,
};
use tessera_ui::{PreferencesChange as Change, PreferencesModel};

/// Exercise the profile's pages with the real notice identities and manual timers.
pub fn assert_undo_conforms<P: Profile + 'static>() {
    let l = Rc::new(Localizer::with_locale("en"));
    let model = Rc::new(RefCell::new(PreferencesModel::new(&l)));
    let read = model.clone();
    let root = NodeId::root(Surface::Preferences).child("window");
    let content = root.child("content");
    let session = WindowSession::new(
        l.clone(),
        Rc::new(|_| Ok(())),
        Rc::new(move || read.borrow().clone()),
        NoticesState::new(root.clone(), content.clone(), true, false),
    );
    let mut window =
        WindowController::sharing(session.shared_notices(), SessionTerms::default(), l.clone())
            .with_pages(Box::new(PageSet::<P>::new(session, root, content)));
    let mut commands = vec![];
    window.handle(Input::Open { page: None }, &mut commands);
    for by_key in [false, true] {
        let before = model.borrow().main_pane_ratio_percent;
        let edit = Change::SetMainPaneRatio(before + 1);
        window.handle(Input::Submit(edit.clone()), &mut commands);
        model.borrow_mut().main_pane_ratio_percent = before + 1;
        window.handle(Input::ChangeAnswered(edit, Ok(())), &mut commands);
        let notice = window.notices().toast().unwrap();
        let action = notice.children[0].id.clone();
        for _ in 0..2 {
            let timer = commands
                .iter()
                .rev()
                .find_map(|cmd| match cmd {
                    Command::ArmTimer(id, d) if *d == Duration::from_secs(9) => Some(*id),
                    _ => None,
                })
                .unwrap();
            window.handle(
                Input::ToastHeld {
                    toast: notice.id.clone(),
                    held: true,
                },
                &mut commands,
            );
            window.handle(Input::Timer(timer), &mut commands);
            assert_eq!(window.notices().toast().unwrap().id, notice.id);
            window.handle(
                Input::ToastHeld {
                    toast: notice.id.clone(),
                    held: false,
                },
                &mut commands,
            );
        }
        commands.clear();
        if by_key {
            window.handle(Input::SectionPicked(SectionId::Mouse), &mut commands);
            window.handle(Input::Undo, &mut commands);
        } else {
            window.handle(Input::Edit(action, Edit::Press), &mut commands);
        }
        let back = Change::SetMainPaneRatio(before);
        assert!(commands.contains(&Command::Submit(back.clone())));
        model.borrow_mut().main_pane_ratio_percent = before;
        window.handle(Input::ChangeAnswered(back, Ok(())), &mut commands);
        assert!(!window.can_undo());
    }
    let body = TextRef::lines((0..80).map(|_| TextRef::new(ids::UI_SETTING_ON)));
    window.handle(
        Input::Ask {
            request: DialogRequest::RestorePage { body, count: 80 },
            focus_return: None,
        },
        &mut commands,
    );
    let q = window.question().unwrap().root();
    assert!(q.children[0].layout.scrolls && q.children[0].layout.max_height.is_some());
    assert_eq!(
        q.children[0]
            .text
            .as_ref()
            .unwrap()
            .resolve(&l)
            .lines()
            .count(),
        80
    );
    assert_eq!(q.children.len(), 3);
    assert!(
        q.children[1..]
            .iter()
            .all(|b| b.enabled && !b.layout.scrolls)
    );
}
