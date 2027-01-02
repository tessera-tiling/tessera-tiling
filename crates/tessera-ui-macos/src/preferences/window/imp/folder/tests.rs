// SPDX-License-Identifier: GPL-3.0-or-later
//! Drive the real controller with a contributed page and a stand-in for the native panel.

use super::*;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{SessionTerms, WindowSession};
use tessera_ui_test_support::test_support::extension::{
    FAKE_SECTION, fake_folder_change, fake_folder_id, fake_page_id, offer_fake_page,
    register_fake_extension,
};

#[test]
fn rebuilding_retires_the_folder_sheet_before_its_completion() {
    let sections = register_fake_extension();
    let words = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&words);
    offer_fake_page(&mut model);
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let button = fake_folder_id(&fake_page_id(&content));
    let session = WindowSession::new(
        Rc::clone(&words),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(window.clone(), content.clone(), true, false),
    )
    .with_sections(sections);
    let notices = session.shared_notices();
    let pages = PageSet::<crate::profile::AppKitProfile>::new(session, window, content);
    let controller = RefCell::new(
        WindowController::sharing(notices, SessionTerms::default(), words)
            .with_pages(Box::new(pages)),
    );
    let send = |input| {
        let mut commands = Vec::new();
        controller.borrow_mut().handle(input, &mut commands);
        commands
    };
    let press = || send(WindowInput::Edit(button.clone(), Edit::Press));
    let choose = || {
        let commands = press();
        let [WindowCommand::ChooseFolder(id, None)] = commands.as_slice() else {
            panic!("expected one folder chooser, got {commands:?}");
        };
        *id
    };
    send(WindowInput::Width(1200));
    send(WindowInput::Open {
        page: Some(FAKE_SECTION.id().into()),
    });
    let old = choose();
    assert!(press().is_empty());
    assert!(matches!(
        send(WindowInput::Width(430)).as_slice(),
        [WindowCommand::Form { narrow: true }]
    ));
    let sheet = RefCell::new(Some((old, "old panel")));
    let answer = |id, path: &str| {
        send(WindowInput::FolderChosen(
            id,
            FolderChoice::Selected(path.into()),
        ))
    };
    let mut ended = false;
    retire_folder(&controller, &sheet, |panel| {
        assert_eq!(panel, "old panel");
        assert!(sheet.borrow().is_none());
        assert!(answer(old, "/during").is_empty());
        ended = true;
    });
    assert!(ended);
    let new = choose();
    assert_ne!(new, old);
    assert!(answer(old, "/late").is_empty());
    let commands = answer(new, "/current");
    assert!(commands.iter().any(|command| matches!(
        command, WindowCommand::Submit(change) if *change == fake_folder_change("/current")
    )));
}
