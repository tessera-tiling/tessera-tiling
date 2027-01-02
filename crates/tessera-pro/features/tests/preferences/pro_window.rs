// SPDX-License-Identifier: Elastic-2.0
//! The Pro page through the window controller: a link reports only its latest outcome on the
//! page that asked, and a refused key gives the focus back to its field.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::preferences::pro::{self, Action, SECTION};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::window_controller::{WindowCommand, WindowController, WindowInput};
use tessera_ui::preferences::{
    ChangeFailure, PreferencesChange, PreferencesModel, SessionTerms, WindowSession,
};
use tessera_ui::toolkit::component::{Level, NodeKind, TextRef};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::{OpenError, OpenTarget};

use crate::registered;

pub(super) struct UnitProfile;

impl Profile for UnitProfile {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = ();
    fn role(_kind: NodeKind) -> Self::Role {}
    fn sidebar_role() -> Self::Role {}
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

/// A window on the Pro page of a Free session where Pro is sold.
fn opened_on(section: SectionId) -> (WindowController, Vec<WindowCommand>) {
    registered();
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    tessera_pro::preferences::set_access(
        &mut model,
        &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
    );
    let window = NodeId::root(Surface::Preferences).child("window");
    let session = WindowSession::new(
        Rc::clone(&localizer),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(window.clone(), content(), true, false),
    )
    .with_sections(tessera_pro::preferences::pages());
    let notices = session.shared_notices();
    let mut window =
        WindowController::sharing(notices, SessionTerms::default(), localizer).with_pages(
            Box::new(PageSet::<UnitProfile>::new(session, window, content())),
        );
    let mut host = Vec::new();
    window.handle(WindowInput::Open { page: None }, &mut host);
    window.handle(WindowInput::SectionPicked(section), &mut host);
    host.clear();
    (window, host)
}

#[rstest::rstest]
#[case::buy(Action::Buy)]
#[case::recover(Action::Recover)]
fn pro_displays_only_the_active_pages_latest_link_outcome(#[case] action: Action) {
    let (mut window, mut host) = opened_on(SECTION);
    let button = pro::button_id(&window.page().unwrap().tree().root().id, action);
    let press = |window: &mut WindowController, host: &mut Vec<WindowCommand>| {
        host.clear();
        window.handle(WindowInput::Edit(button.clone(), Edit::Press), host);
        let [WindowCommand::OpenPageTarget(id, OpenTarget::Url(url))] = host.as_slice() else {
            panic!("opening a Pro link requires an outcome: {host:?}");
        };
        assert_eq!(url, action.url());
        *id
    };
    let failure = || Err(OpenError::Io(std::io::Error::other("browser unavailable")));
    let refused = TextRef::verbatim("browser unavailable");
    let displays_failure = |window: &WindowController| {
        window
            .page()
            .unwrap()
            .tree()
            .nodes()
            .any(|node| node.level == Level::Failure && node.text.as_ref() == Some(&refused))
    };

    let first = press(&mut window, &mut host);
    window.handle(WindowInput::PageTargetOpened(first, failure()), &mut host);
    assert!(displays_failure(&window));

    let stale = press(&mut window, &mut host);
    let retry = press(&mut window, &mut host);
    window.handle(WindowInput::PageTargetOpened(retry, Ok(())), &mut host);
    window.handle(WindowInput::PageTargetOpened(stale, failure()), &mut host);
    assert!(!displays_failure(&window));

    let previous_page = press(&mut window, &mut host);
    window.handle(WindowInput::SectionPicked(SectionId::About), &mut host);
    window.handle(WindowInput::SectionPicked(SECTION), &mut host);
    window.handle(
        WindowInput::PageTargetOpened(previous_page, failure()),
        &mut host,
    );
    assert!(!displays_failure(&window));

    let previous_window = press(&mut window, &mut host);
    window.handle(WindowInput::Closed, &mut host);
    window.handle(
        WindowInput::Open {
            page: Some(SECTION.id().into()),
        },
        &mut host,
    );
    window.handle(
        WindowInput::PageTargetOpened(previous_window, failure()),
        &mut host,
    );
    assert!(!displays_failure(&window));
}

#[test]
fn a_refused_key_puts_the_focus_back_in_its_field() {
    let (mut window, mut host) = opened_on(SECTION);
    let page = content().keyed("page", SECTION.id());
    let key = pro::key_field_id(&page);
    window.handle(
        WindowInput::Edit(key.clone(), Edit::Text("bogus-key".into())),
        &mut host,
    );
    host.clear();
    window.handle(
        WindowInput::Edit(pro::activate_id(&page), Edit::Press),
        &mut host,
    );
    assert!(
        host.iter().any(|command| matches!(
            command,
            WindowCommand::Submit(PreferencesChange::ActivateLicense(_))
        )),
        "activating submits the typed key: {host:?}"
    );
    host.clear();
    let refused = Err(ChangeFailure::Rejected("bad signature".into()));
    window.handle(
        WindowInput::ChangeAnswered(
            PreferencesChange::ActivateLicense("bogus-key".into()),
            refused,
        ),
        &mut host,
    );
    assert!(
        host.contains(&WindowCommand::Focus(key)),
        "a refused key puts the focus back in its field: {host:?}"
    );
}

/// The Pro page on its own, as the page set opens it.
fn pro_page() -> Box<dyn PreferencesPage> {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::new(&localizer);
    Box::new(tessera_pro::preferences::pro_state::ProPageState::new(
        content(),
        Rc::new(move || model.clone()),
    ))
}

#[test]
fn support_answers_its_key_activation_through_the_page_contract() {
    let mut page = pro_page();
    let unrelated = PreferencesChange::SetTilingEnabled(true);
    assert!(page.change_answered(&unrelated, &Ok(())).is_empty());
    let key = PreferencesChange::ActivateLicense("bad".into());
    let refused = Err(ChangeFailure::Rejected("nope".into()));
    assert_eq!(
        page.change_answered(&key, &refused),
        vec![PageEffect::Realize]
    );
}

#[test]
fn settle_gives_each_answer_back_to_the_page_in_order() {
    let mut page = pro_page();
    let key = PreferencesChange::ActivateLicense("bad".into());
    let asked = std::cell::RefCell::new(Vec::new());
    let port = |change: PreferencesChange| {
        asked.borrow_mut().push(change);
        Err(ChangeFailure::Rejected("nope".into()))
    };
    let rest = tessera_ui::preferences::pages::driver::settle(
        page.as_mut(),
        vec![PageEffect::Submit(key.clone()), PageEffect::PassEscape],
        &port,
    );
    assert_eq!(*asked.borrow(), [key]);
    assert_eq!(rest, vec![PageEffect::Realize, PageEffect::PassEscape]);
}

#[test]
fn agents_only_the_window_requesting_undo_moves_focus_once() {
    use tessera_core::mcp::activity::AgentUndo;
    use tessera_pro::preferences::agents;
    for local in [false, true] {
        registered();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        tessera_pro::preferences::set_access(
            &mut model,
            &FeatureAccess::offered(ProStatus::Licensed { holder: None }),
        );
        model.general.agent_undo = AgentUndo::Ready(Some(7));
        let snapshot = Rc::new(std::cell::RefCell::new(model));
        let read = Rc::clone(&snapshot);
        let window = NodeId::root(Surface::Preferences).child("window");
        let session = WindowSession::new(
            Rc::clone(&localizer),
            Rc::new(|_| Ok(())),
            Rc::new(move || read.borrow().clone()),
            NoticesState::new(window.clone(), content(), true, false),
        )
        .with_sections(tessera_pro::preferences::pages());
        let notices = session.shared_notices();
        let mut window =
            WindowController::sharing(notices, SessionTerms::default(), localizer).with_pages(
                Box::new(PageSet::<UnitProfile>::new(session, window, content())),
            );
        let mut host = Vec::new();
        window.handle(WindowInput::Open { page: None }, &mut host);
        window.handle(WindowInput::SectionPicked(agents::SECTION), &mut host);
        host.clear();

        if local {
            window.handle(
                WindowInput::Edit(agents::undo_id(&content()), Edit::Press),
                &mut host,
            );
            assert!(host.iter().any(|cmd| matches!(
                cmd,
                WindowCommand::Submit(PreferencesChange::UndoLastAgentAction)
            )));
            window.handle(
                WindowInput::ChangeAnswered(PreferencesChange::UndoLastAgentAction, Ok(())),
                &mut host,
            );
        }
        host.clear();
        snapshot.borrow_mut().general.agent_undo = AgentUndo::Undone(Some(7));
        window.handle(WindowInput::ModelChanged, &mut host);
        assert_eq!(
            host.iter()
                .filter(|cmd| matches!(cmd,WindowCommand::Focus(id) if id.name()==Some("undone")))
                .count(),
            usize::from(local)
        );
        host.clear();
        window.handle(WindowInput::ModelChanged, &mut host);
        assert!(host.iter().any(|cmd| matches!(cmd, WindowCommand::Render)));
        assert!(
            !host
                .iter()
                .any(|cmd| matches!(cmd, WindowCommand::Focus(_)))
        );
    }
}
