// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preferences::change_port::ANSWER_TIMEOUT;
use crate::preferences::navigation::search_node;
use crate::preferences::pages::shell::nav_item_id;
use crate::preferences::pages::shell_state::OPENING_PAGE;
use crate::toolkit::id::Surface;
use std::rc::Rc;
use tessera_i18n::Localizer;

fn controller() -> WindowController {
    let window = NodeId::root(Surface::Preferences).child("window");
    WindowController::new(
        NoticesState::new(window.clone(), window.child("content"), true, false),
        SessionTerms::default(),
        std::rc::Rc::new(tessera_i18n::Localizer::with_locale("en")),
    )
}

/// The first picture with a letter must not pay for the font scan on the picture worker, where
/// it holds every picture behind it. Needs a process of its own, as Nextest gives each test.
#[test]
fn a_new_window_scans_the_fonts_on_a_thread_of_its_own() {
    use crate::preview::artwork::{FONT_PRELOAD, FONT_SCAN};
    let _window = controller();
    let scan = FONT_PRELOAD
        .lock()
        .expect("the preload lock")
        .take()
        .expect("the window starts the font scan");
    let preload = scan.thread().id();
    scan.join().expect("the font scan");
    assert_eq!(FONT_SCAN.get(), Some(&preload));
}

fn other_section() -> SectionId {
    *SectionId::all()
        .iter()
        .find(|section| **section != OPENING_PAGE)
        .expect("more than one section")
}

fn opened() -> (WindowController, Vec<WindowCommand>) {
    let mut window = controller();
    let mut host = Vec::new();
    window.handle(WindowInput::Open { page: None }, &mut host);
    host.clear();
    (window, host)
}

#[test]
fn opening_presents_the_opening_page_and_focuses_its_row() {
    let mut window = controller();
    let mut host = Vec::new();
    window.handle(WindowInput::Open { page: None }, &mut host);
    assert_eq!(
        host,
        vec![
            WindowCommand::Present,
            WindowCommand::Show(OPENING_PAGE),
            WindowCommand::Focus(nav_item_id(OPENING_PAGE)),
        ]
    );
    assert!(window.is_open());
}

#[test]
fn opening_an_open_window_only_raises_it() {
    let (mut window, mut host) = opened();
    window.handle(WindowInput::Open { page: None }, &mut host);
    assert_eq!(host, vec![WindowCommand::Present]);
}

#[test]
fn a_closed_window_reopens_fresh_on_the_opening_page() {
    let (mut window, mut host) = opened();
    window.handle(WindowInput::SectionPicked(other_section()), &mut host);
    window.handle(WindowInput::Search("gap".into()), &mut host);
    window.handle(WindowInput::Closed, &mut host);
    host.clear();
    window.handle(WindowInput::Open { page: None }, &mut host);
    assert_eq!(window.shown(), OPENING_PAGE);
    assert_eq!(window.search(), "");
    assert!(host.contains(&WindowCommand::Show(OPENING_PAGE)));
}

/// On Windows "Restore layouts…" asks its question first and opens the window after it.
#[test]
fn a_question_to_a_closed_window_stands_over_the_opening_page() {
    let (mut window, mut host) = opened();
    window.handle(WindowInput::SectionPicked(other_section()), &mut host);
    window.handle(WindowInput::Closed, &mut host);
    window.handle(
        WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: None,
        },
        &mut host,
    );
    host.clear();
    window.handle(WindowInput::Open { page: None }, &mut host);
    assert_eq!(window.shown(), OPENING_PAGE);
    assert!(host.contains(&WindowCommand::Show(OPENING_PAGE)));
    assert!(!host.contains(&WindowCommand::CloseQuestion));
}

#[test]
fn a_new_window_opens_on_the_permissions_page_while_the_permission_is_missing() {
    let mut window = controller();
    let mut host = Vec::new();
    window.set_permission_listed(true);
    window.handle(WindowInput::Open { page: None }, &mut host);
    assert!(window.shell().permission_open());
    assert!(host.contains(&WindowCommand::ShowPermissions));

    let section = other_section();
    window.handle(WindowInput::SectionPicked(section), &mut host);
    host.clear();
    window.handle(WindowInput::Open { page: None }, &mut host);
    assert_eq!(
        host,
        [WindowCommand::Present],
        "an open window keeps its page"
    );
    assert_eq!(window.shown(), section);

    let mut asked = controller();
    asked.set_permission_listed(true);
    let page = Some(section.id().to_owned());
    asked.handle(WindowInput::Open { page }, &mut host);
    assert!(!asked.shell().permission_open());
    assert_eq!(asked.shown(), section, "a page asked for by name wins");
    assert!(asked.shell().permission_row().is_some());
}

#[test]
fn the_permissions_page_stays_after_the_grant_until_the_reader_leaves_it() {
    let on_the_page = || {
        let mut window = controller();
        let mut host = Vec::new();
        window.set_permission_listed(true);
        window.handle(WindowInput::Open { page: None }, &mut host);
        window.set_permission_listed(false);
        assert_eq!(window.shell().permission_row(), Some(true));
        (window, host)
    };

    let (mut window, mut host) = on_the_page();
    window.handle(WindowInput::SectionPicked(other_section()), &mut host);
    window.set_permission_listed(false);
    assert_eq!(window.shell().permission_row(), None);
    assert_eq!(window.shown(), other_section());

    let (mut window, mut host) = on_the_page();
    window.handle(WindowInput::Closed, &mut host);
    window.set_permission_listed(false);
    assert_eq!(window.shell().permission_row(), None);
    host.clear();
    window.handle(WindowInput::Open { page: None }, &mut host);
    assert!(host.contains(&WindowCommand::Show(OPENING_PAGE)));
}

#[test]
fn closing_the_window_ends_the_wait_of_its_licence_change_only() {
    let stop = WindowCommand::Submit(PreferencesChange::StopLicenseWait);
    let (mut window, mut host) = opened();
    window.handle(WindowInput::Closed, &mut host);
    assert!(!host.contains(&stop), "this window asked for nothing");

    window.handle(WindowInput::Open { page: None }, &mut host);
    let change = PreferencesChange::ActivateLicense("key".into());
    window.handle(WindowInput::Submit(change.clone()), &mut host);
    window.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut host);
    window.handle(WindowInput::Closed, &mut host);
    window.handle(WindowInput::Closed, &mut host);
    assert_eq!(host.iter().filter(|sent| **sent == stop).count(), 1);
}

#[test]
fn escape_closes_the_question_then_clears_search_then_closes_the_window() {
    let (mut window, mut host) = opened();
    let back = nav_item_id(OPENING_PAGE);
    window.handle(WindowInput::Search("gap".into()), &mut host);
    window.handle(
        WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: Some(back.clone()),
        },
        &mut host,
    );
    host.clear();

    window.handle(WindowInput::Escape, &mut host);
    assert_eq!(
        host,
        vec![WindowCommand::CloseQuestion, WindowCommand::Focus(back)]
    );
    host.clear();
    window.handle(WindowInput::Escape, &mut host);
    assert_eq!(host[0], WindowCommand::ClearSearch);
    host.clear();
    window.handle(WindowInput::Escape, &mut host);
    assert_eq!(host, vec![WindowCommand::Close]);
    assert!(!window.is_open());
}

/// "Clear search" under a search without results, and the mark in the field.
#[test]
fn a_press_on_clear_empties_the_search_and_gives_the_field_the_focus() {
    let field = search_node();
    for clear in [field.child("popup").child("clear"), field.child("clear")] {
        let (mut window, mut host) = opened();
        window.handle(WindowInput::Search("zzzz".into()), &mut host);
        host.clear();
        window.handle(WindowInput::Edit(clear, Edit::Press), &mut host);
        assert_eq!(window.search(), "");
        assert_eq!(
            host,
            [
                WindowCommand::ClearSearch,
                WindowCommand::Render,
                WindowCommand::Focus(field.clone()),
            ]
        );
        assert_eq!(window.carried().focus.as_ref(), Some(&field));
    }
}

/// A window follows the focus the controller holds: it must be the one the question gives back.
#[test]
fn the_focus_a_question_gives_back_is_the_focus_the_window_holds() {
    let (mut window, mut host) = opened();
    window.handle(WindowInput::SectionPicked(other_section()), &mut host);
    let back = nav_item_id(OPENING_PAGE);
    assert_ne!(window.carried().focus, Some(back.clone()));
    window.handle(
        WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: Some(back.clone()),
        },
        &mut host,
    );
    window.handle(WindowInput::Escape, &mut host);
    assert_eq!(host.last(), Some(&WindowCommand::Focus(back.clone())));
    assert_eq!(window.carried().focus, Some(back));
}

#[test]
fn questions_are_asked_one_at_a_time() {
    let (mut window, mut host) = opened();
    for _ in 0..2 {
        window.handle(
            WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            },
            &mut host,
        );
    }
    assert_eq!(
        host,
        vec![WindowCommand::OpenQuestion(DialogRequest::ResetLayouts)]
    );
    host.clear();
    window.handle(WindowInput::QuestionClosed, &mut host);
    assert_eq!(
        host,
        vec![WindowCommand::OpenQuestion(DialogRequest::ResetLayouts)]
    );
}

#[test]
fn a_language_change_waits_for_the_open_question() {
    let (mut window, mut host) = opened();
    window.handle(
        WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: None,
        },
        &mut host,
    );
    host.clear();
    window.handle(
        WindowInput::LanguageChanged(Rc::new(Localizer::with_locale("en"))),
        &mut host,
    );
    assert!(host.is_empty());
    window.handle(WindowInput::QuestionClosed, &mut host);
    assert_eq!(
        host,
        vec![
            WindowCommand::Retext,
            WindowCommand::Focus(nav_item_id(OPENING_PAGE)),
        ],
        "the rebuilt window keeps the focus"
    );
}

#[test]
fn a_saved_change_floats_a_toast_that_its_own_timer_expires() {
    let (mut window, mut host) = opened();
    let change = PreferencesChange::SetTilingEnabled(true);
    window.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut host);
    let at = host
        .iter()
        .position(|c| matches!(c, WindowCommand::ShowToast(_)))
        .expect("a toast");
    let WindowCommand::ShowToast(toast) = &host[at] else {
        unreachable!()
    };
    let WindowCommand::ArmTimer(id, after) = host[at + 1] else {
        panic!("no timer in {host:?}");
    };
    assert_eq!(after, lifetime(toast));
    host.clear();
    window.handle(WindowInput::Timer(TimerId(id.0 + 1)), &mut host);
    assert!(host.is_empty(), "a stale timer hides nothing");
    window.handle(WindowInput::Timer(id), &mut host);
    assert_eq!(host, vec![WindowCommand::HideToast]);
    assert!(window.notices().toast().is_none());
}

#[test]
fn the_form_is_reported_only_when_it_flips() {
    let (mut window, mut host) = opened();
    let limit = crate::toolkit::layout::WindowSpec::PREFERENCES.compact_width();
    window.handle(WindowInput::Width(limit), &mut host);
    window.handle(WindowInput::Width(1), &mut host);
    window.handle(WindowInput::Width(limit + 1), &mut host);
    assert_eq!(
        host,
        vec![
            WindowCommand::Form { narrow: true },
            WindowCommand::Form { narrow: false },
        ]
    );
}

#[test]
fn a_nav_row_press_shows_its_section() {
    let (mut window, mut host) = opened();
    let section = other_section();
    window.handle(
        WindowInput::Edit(nav_item_id(section), Edit::Press),
        &mut host,
    );
    assert_eq!(window.shown(), section);
    assert_eq!(host[0], WindowCommand::Show(section));
}

fn submitted(window: &mut WindowController, host: &mut Vec<WindowCommand>) -> TimerId {
    let change = PreferencesChange::SetTilingEnabled(true);
    window.handle(WindowInput::Submit(change.clone()), host);
    assert_eq!(host[0], WindowCommand::Submit(change));
    let WindowCommand::ArmTimer(id, after) = host[1] else {
        panic!("no answer timer in {host:?}");
    };
    assert_eq!(after, ANSWER_TIMEOUT);
    host.clear();
    id
}

#[test]
fn an_answer_in_time_is_recorded_and_its_timer_does_nothing() {
    let (mut window, mut host) = opened();
    let id = submitted(&mut window, &mut host);
    let change = PreferencesChange::SetTilingEnabled(true);
    window.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut host);
    assert!(
        host.iter()
            .any(|c| matches!(c, WindowCommand::ShowToast(_)))
    );
    host.clear();
    window.handle(WindowInput::Timer(id), &mut host);
    assert!(host.is_empty(), "{host:?}");
}

#[test]
fn silence_fails_the_change_with_no_answer_and_drops_the_late_answer() {
    let (mut window, mut host) = opened();
    let id = submitted(&mut window, &mut host);
    window.handle(WindowInput::Timer(id), &mut host);
    assert_eq!(host, vec![WindowCommand::Render]);
    assert!(window.notices().band().is_some(), "the refusal is kept");
    host.clear();
    let change = PreferencesChange::SetTilingEnabled(true);
    window.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut host);
    assert!(host.is_empty(), "a late answer changes nothing: {host:?}");
}

#[test]
fn no_answer_reads_from_the_catalog() {
    let failure = ChangeFailure::no_answer(&Localizer::with_locale("en"));
    assert!(matches!(failure, ChangeFailure::NoAnswer(_)));
    assert!(!failure.message().is_empty());
    assert_ne!(failure.message(), "ui-change-no-answer");
}

#[test]
fn a_saved_look_leaves_the_restart_pending_and_a_refused_one_does_not() {
    let (mut window, mut host) = opened();
    let look = PreferencesChange::SetUiStyle(tessera_settings::UiStyle::new("gtk"));
    let refused = Err(ChangeFailure::Rejected("no".into()));
    window.handle(
        WindowInput::ChangeAnswered(look.clone(), refused),
        &mut host,
    );
    assert!(!window.notices().restart_pending());
    window.handle(WindowInput::ChangeAnswered(look, Ok(())), &mut host);
    assert!(window.notices().restart_pending());
}

#[test]
fn a_window_move_announces_nothing_and_a_setting_announces_saved() {
    let moved = PreferencesChange::MoveWindowToArea {
        window: tessera_core::layout::WindowId::new(7),
        area: 1,
    };
    assert!(!moved.announces_saved());
    assert!(!PreferencesChange::RemoveFloatingRule { index: 0 }.announces_saved());
    assert!(PreferencesChange::SetTilingEnabled(true).announces_saved());

    let (mut window, mut host) = opened();
    window.handle(WindowInput::ChangeAnswered(moved, Ok(())), &mut host);
    assert!(
        !host
            .iter()
            .any(|c| matches!(c, WindowCommand::ShowToast(_)))
    );
}

pub(super) mod with_pages {
    use super::*;
    use crate::preferences::change_port::{ChangePort, Reply};
    use crate::preferences::pages::cards::card_id;
    #[derive(Default)]
    struct DeferredPort(std::cell::RefCell<Option<(PreferencesChange, Reply)>>);

    impl ChangePort for DeferredPort {
        fn submit(&self, change: PreferencesChange, reply: Reply) {
            assert!(self.0.borrow_mut().replace((change, reply)).is_none());
        }
    }

    fn defer_submit(port: &DeferredPort, host: &[WindowCommand], inbox: Rc<dyn Fn(WindowInput)>) {
        let change = host
            .iter()
            .find_map(|command| match command {
                WindowCommand::Submit(change) => Some(change.clone()),
                _ => None,
            })
            .expect("the page submitted a change");
        port.submit(
            change.clone(),
            Box::new(move |answer| {
                inbox(WindowInput::ChangeAnswered(change, answer));
            }),
        );
    }

    #[test]
    fn a_page_waits_for_a_deferred_answer_before_showing_the_accepted_value() {
        use crate::preferences::pages::spacing;
        use crate::toolkit::component::NodeState;
        let (mut window, mut host) = opened_on(SectionId::Spacing);
        let switch = spacing::sides_id(&content());
        window.handle(
            WindowInput::Edit(switch.clone(), Edit::Toggle(true)),
            &mut host,
        );
        let checked = |window: &WindowController| {
            window
                .page()
                .unwrap()
                .tree()
                .get(&switch)
                .unwrap()
                .state
                .clone()
        };
        assert_eq!(checked(&window), NodeState::Checked(true));
        host.clear();
        window.handle(
            WindowInput::Edit(switch.clone(), Edit::Toggle(false)),
            &mut host,
        );
        assert_eq!(checked(&window), NodeState::Checked(true));
        let inbox = Rc::new(std::cell::RefCell::new(Vec::new()));
        let posted = Rc::clone(&inbox);
        let port = DeferredPort::default();
        defer_submit(
            &port,
            &host,
            Rc::new(move |input| posted.borrow_mut().push(input)),
        );
        assert!(inbox.borrow().is_empty());
        assert_eq!(checked(&window), NodeState::Checked(true));
        let (_, reply) = port.0.borrow_mut().take().expect("the port has the change");
        reply(Ok(()));
        let input = inbox.borrow_mut().pop().expect("the answer was posted");
        host.clear();
        window.handle(input, &mut host);
        assert_eq!(checked(&window), NodeState::Checked(false));
        assert!(host.contains(&WindowCommand::Render));
    }

    #[test]
    fn a_refused_restore_shows_failure_without_a_success_notice() {
        use crate::preferences::pages::dialogs::confirm_button_id;
        let (mut window, mut host) = opened_on(SectionId::About);
        window.handle(
            WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            },
            &mut host,
        );
        let confirm = confirm_button_id(&window.question().expect("restore question").root().id);
        host.clear();
        window.handle(WindowInput::Edit(confirm, Edit::Press), &mut host);
        let inbox = Rc::new(std::cell::RefCell::new(Vec::new()));
        let posted = Rc::clone(&inbox);
        let port = DeferredPort::default();
        defer_submit(
            &port,
            &host,
            Rc::new(move |input| posted.borrow_mut().push(input)),
        );
        let (change, reply) = port
            .0
            .borrow_mut()
            .take()
            .expect("the restore was submitted");
        assert_eq!(change, PreferencesChange::ResetLayouts);
        assert!(window.notices().toast().is_none());
        reply(Err(ChangeFailure::Rejected("restore refused".into())));
        let input = inbox.borrow_mut().pop().expect("the refusal was posted");
        host.clear();
        window.handle(input, &mut host);
        assert!(window.notices().band().is_none(), "no setting is unsaved");
        let said = window.notices().toast().and_then(|toast| toast.text);
        assert_eq!(said, Some(TextRef::verbatim("restore refused")));
    }
    use crate::preferences::pages::page_set::PageSet;
    use crate::preferences::{PreferencesModel, WindowSession};
    use crate::toolkit::component::{Look, NodeKind, TextRef};
    use crate::toolkit::profile::Profile;

    struct UnitProfile;
    impl Profile for UnitProfile {
        fn accent_uptake(_: crate::accent::AccentPart) -> crate::accent::AccentUptake {
            crate::accent::AccentUptake::SystemAccent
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

    fn controller() -> WindowController {
        controller_with_integration(None)
    }

    fn controller_with_integration(
        integration: Option<crate::IntegrationHandle>,
    ) -> WindowController {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.debug.integration = integration;
        controller_with_snapshot(localizer, Rc::new(move || model.clone()))
    }

    pub(in super::super) fn controller_with_snapshot(
        localizer: Rc<Localizer>,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> WindowController {
        let window = NodeId::root(Surface::Preferences).child("window");
        let session = WindowSession::new(
            Rc::clone(&localizer),
            Rc::new(|_| Ok(())),
            snapshot,
            NoticesState::new(window.clone(), content(), true, false),
        );
        let notices = session.shared_notices();
        WindowController::sharing(notices, SessionTerms::default(), localizer).with_pages(Box::new(
            PageSet::<UnitProfile>::new(session, window, content()),
        ))
    }

    #[test]
    fn undo_steps_never_claim_a_later_answer_value() {
        let words = Rc::new(Localizer::with_locale("en"));
        let model = Rc::new(RefCell::new(PreferencesModel::new(&words)));
        let read = model.clone();
        let mut w = controller_with_snapshot(words, Rc::new(move || read.borrow().clone()));
        let mut h = vec![];
        w.handle(WindowInput::Open { page: None }, &mut h);
        let change = PreferencesChange::SetMainPaneRatio(65);
        w.handle(WindowInput::Submit(change.clone()), &mut h);
        model.borrow_mut().main_pane_ratio_percent = 80;
        w.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut h);
        assert!(!w.can_undo());
    }

    #[test]
    fn undo_steps_do_not_overwrite_a_later_margins_switch() {
        let words = Rc::new(Localizer::with_locale("en"));
        let model = Rc::new(RefCell::new(PreferencesModel::new(&words)));
        model.borrow_mut().general.window_margins = true;
        let read = model.clone();
        let mut w = controller_with_snapshot(words, Rc::new(move || read.borrow().clone()));
        let mut h = Vec::new();
        w.handle(WindowInput::Open { page: None }, &mut h);
        let n = model.borrow().general.window_margin_size + 3;
        let edit = PreferencesChange::SetMargins(crate::preferences::uniform_margins(true, n));
        w.handle(WindowInput::Submit(edit.clone()), &mut h);
        model.borrow_mut().general.window_margin_size = n;
        w.handle(WindowInput::ChangeAnswered(edit, Ok(())), &mut h);
        model.borrow_mut().general.window_margins = false;
        h.clear();
        w.handle(WindowInput::Undo, &mut h);
        assert!(!h.iter().any(|c| matches!(c, WindowCommand::Submit(_))));
    }

    #[test]
    fn undo_steps_ignore_later_edits_and_close_with_window() {
        let words = Rc::new(Localizer::with_locale("en"));
        let model = Rc::new(RefCell::new(PreferencesModel::new(&words)));
        let read = model.clone();
        let mut w = controller_with_snapshot(words, Rc::new(move || read.borrow().clone()));
        let mut h = Vec::new();
        w.handle(WindowInput::Open { page: None }, &mut h);
        for n in [33, 42] {
            let edit = PreferencesChange::SetMainPaneRatio(n);
            w.handle(WindowInput::Submit(edit.clone()), &mut h);
            assert!(!w.can_undo());
            model.borrow_mut().main_pane_ratio_percent = n;
            w.handle(WindowInput::ChangeAnswered(edit, Ok(())), &mut h);
            assert!(w.can_undo());
        }
        model.borrow_mut().main_pane_ratio_percent = 65;
        h.clear();
        w.handle(WindowInput::Undo, &mut h);
        assert!(!h.iter().any(|c| matches!(c, WindowCommand::Submit(_))));
        assert!(!w.can_undo());
        w.handle(WindowInput::Closed, &mut h);
        assert!(!w.can_undo());
    }

    #[test]
    fn setting_notice_holds_only_its_own_step_and_undo_steps_join_a_drag() {
        let words = Rc::new(Localizer::with_locale("en"));
        let model = Rc::new(RefCell::new(PreferencesModel::new(&words)));
        let read = model.clone();
        let mut w = controller_with_snapshot(words.clone(), Rc::new(move || read.borrow().clone()));
        let mut h = Vec::new();
        w.handle(WindowInput::Open { page: None }, &mut h);
        let old = model.borrow().general.window_margin_size;
        model.borrow_mut().general.window_margins = true;
        let mut buttons = vec![];
        for n in [old + 1, old + 2] {
            let change =
                PreferencesChange::SetMargins(crate::preferences::uniform_margins(true, n));
            w.handle(WindowInput::Submit(change.clone()), &mut h);
            model.borrow_mut().general.window_margin_size = n;
            w.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut h);
            let toast = w.notices().toast().unwrap();
            buttons.push(toast.children[0].id.clone());
            let text = toast.text.unwrap().resolve(&words);
            assert!(
                text.contains(&old.to_string()) && text.contains(&n.to_string()),
                "{text}"
            );
            let timer = w.toast.unwrap();
            w.handle(
                WindowInput::ToastHeld {
                    toast: toast.id.clone(),
                    held: true,
                },
                &mut h,
            );
            w.handle(WindowInput::Timer(timer), &mut h);
            assert!(w.notices().toast().is_some());
            w.handle(
                WindowInput::ToastHeld {
                    toast: toast.id,
                    held: false,
                },
                &mut h,
            );
            assert_ne!(w.toast, Some(timer));
        }
        h.clear();
        w.handle(WindowInput::Edit(buttons[0].clone(), Edit::Press), &mut h);
        assert!(!h.iter().any(|c| matches!(c, WindowCommand::Submit(_))));
        w.handle(WindowInput::Edit(buttons[1].clone(), Edit::Press), &mut h);
        let back = PreferencesChange::SetMargins(crate::preferences::uniform_margins(true, old));
        assert!(h.contains(&WindowCommand::Submit(back.clone())));
        model.borrow_mut().general.window_margin_size = old;
        w.handle(WindowInput::ChangeAnswered(back, Ok(())), &mut h);
        assert!(!w.can_undo());
        assert!(
            w.notices()
                .toast()
                .unwrap()
                .text
                .unwrap()
                .resolve(&words)
                .contains("Undone")
        );
    }

    /// The keyboard leaves a number field on its way through a page, and the field reports its text.
    #[test]
    fn a_number_field_left_with_the_value_in_force_asks_the_session_nothing() {
        let words = Rc::new(Localizer::with_locale("en"));
        let model = Rc::new(RefCell::new(PreferencesModel::new(&words)));
        model.borrow_mut().general.window_margins = true;
        model.borrow_mut().general.window_margin_size = 8;
        let read = model.clone();
        let mut w = controller_with_snapshot(words, Rc::new(move || read.borrow().clone()));
        let mut h = Vec::new();
        w.handle(WindowInput::Open { page: None }, &mut h);
        w.handle(WindowInput::SectionPicked(SectionId::Spacing), &mut h);
        let is_gap =
            |n: &&TreeNode| n.kind == NodeKind::Number && n.id.key("row") == Some("tiling.gap");
        let gap = w
            .finished_page()
            .unwrap()
            .nodes()
            .find(is_gap)
            .unwrap()
            .id
            .clone();
        let held = model.borrow().general.window_margin_size;
        let change =
            |n| PreferencesChange::SetMargins(crate::preferences::uniform_margins(true, n));
        let type_in = |w: &mut WindowController, text: &str| {
            let mut h = Vec::new();
            w.handle(
                WindowInput::Edit(gap.clone(), Edit::Text(text.into())),
                &mut h,
            );
            h.into_iter()
                .filter_map(|command| match command {
                    WindowCommand::Submit(change) => Some(change),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let draft = |w: &WindowController| {
            let page = w.finished_page().unwrap();
            let state = page.nodes().find(is_gap).unwrap().state.clone();
            match state {
                crate::toolkit::component::NodeState::Number(number) => number.draft,
                other => panic!("the field holds a number, not {other:?}"),
            }
        };

        assert_eq!(type_in(&mut w, &held.to_string()), []);
        assert_eq!(draft(&w), None);

        // A refused text gives way to the value in force, with no save.
        assert_eq!(type_in(&mut w, "many"), []);
        assert_eq!(draft(&w).as_deref(), Some("many"));
        assert_eq!(type_in(&mut w, &held.to_string()), []);
        assert_eq!(draft(&w), None);

        // While another value waits for its answer, the old one is a change again.
        assert_eq!(type_in(&mut w, &(held + 1).to_string()), [change(held + 1)]);
        assert_eq!(type_in(&mut w, &held.to_string()), [change(held)]);
    }

    #[test]
    fn undo_returns_focus_to_a_number_only_when_leaving_the_undo_button() {
        for (key, focused) in [
            (Some(WindowInput::Undo), false),
            (Some(WindowInput::Undo), true),
            (None, true),
            (
                Some(WindowInput::UndoKey {
                    button_focused: false,
                }),
                false,
            ),
            (
                Some(WindowInput::UndoKey {
                    button_focused: true,
                }),
                true,
            ),
        ] {
            let words = Rc::new(Localizer::with_locale("en"));
            let model = Rc::new(RefCell::new(PreferencesModel::new(&words)));
            model.borrow_mut().general.window_margins = true;
            let read = model.clone();
            let mut w = controller_with_snapshot(words, Rc::new(move || read.borrow().clone()));
            let mut h = Vec::new();
            w.handle(WindowInput::Open { page: None }, &mut h);
            w.handle(WindowInput::SectionPicked(SectionId::Spacing), &mut h);
            let gap = w
                .finished_page()
                .unwrap()
                .nodes()
                .find(|n| n.kind == NodeKind::Number && n.id.key("row") == Some("tiling.gap"))
                .unwrap()
                .id
                .clone();
            let old = model.borrow().general.window_margin_size;
            let change =
                |n| PreferencesChange::SetMargins(crate::preferences::uniform_margins(true, n));
            w.handle(
                WindowInput::Edit(gap.clone(), Edit::Number(old + 1)),
                &mut h,
            );
            assert!(h.contains(&WindowCommand::Submit(change(old + 1))));
            model.borrow_mut().general.window_margin_size = old + 1;
            w.handle(WindowInput::ChangeAnswered(change(old + 1), Ok(())), &mut h);
            h.clear();
            let button = w.notices().toast().unwrap().children[0].id.clone();
            if focused && matches!(key, Some(WindowInput::Undo)) {
                w.handle(WindowInput::Focused(button.clone()), &mut h);
            }
            w.handle(
                key.unwrap_or(WindowInput::Edit(button, Edit::Press)),
                &mut h,
            );
            assert!(h.contains(&WindowCommand::Submit(change(old))));
            model.borrow_mut().general.window_margin_size = old;
            w.handle(WindowInput::ChangeAnswered(change(old), Ok(())), &mut h);
            assert_eq!(
                h.contains(&WindowCommand::Focus(gap)),
                focused,
                "Undo button focused: {focused}"
            );
        }
    }

    #[test]
    fn an_open_window_shows_the_stop_and_the_broken_file_when_the_session_has_them() {
        let words = Rc::new(Localizer::with_locale("en"));
        let model = Rc::new(RefCell::new(PreferencesModel::new(&words)));
        let read = model.clone();
        let mut w = controller_with_snapshot(words, Rc::new(move || read.borrow().clone()));
        let mut h = Vec::new();
        w.handle(WindowInput::Open { page: None }, &mut h);
        let mut bands = |stopped: bool, fault: Option<crate::preferences::ConfigurationFault>| {
            model.borrow_mut().stopped = stopped;
            model.borrow_mut().configuration_fault = fault;
            w.handle(WindowInput::ModelChanged, &mut h);
            let page = w.finished_page().expect("the shown page");
            page.nodes()
                .filter(|node| node.kind == NodeKind::Banner)
                .filter_map(|node| node.id.key("banner").map(str::to_owned))
                .collect::<Vec<_>>()
        };
        let fault = crate::preferences::ConfigurationFault {
            title: "Line 2".into(),
            code: None,
            reason: "Invalid input".into(),
        };
        assert_eq!(bands(false, None), Vec::<String>::new());
        assert_eq!(bands(true, None), ["stopped"]);
        assert_eq!(bands(false, Some(fault)), ["configuration"]);
        assert_eq!(bands(false, None), Vec::<String>::new());
    }

    #[test]
    fn restore_page_dialog_and_undo_key_use_only_confirmed_values() {
        let words = Rc::new(Localizer::with_locale("en"));
        let mut base = PreferencesModel::from_config(tessera_settings::Settings::default(), &words);
        let initial = base.main_pane_ratio_percent;
        base.main_pane_ratio_percent = 77;
        let model = Rc::new(RefCell::new(base));
        let read = model.clone();
        let mut w = controller_with_snapshot(words.clone(), Rc::new(move || read.borrow().clone()));
        let mut h = Vec::new();
        w.handle(WindowInput::Open { page: None }, &mut h);
        w.handle(WindowInput::SectionPicked(SectionId::Layouts), &mut h);
        let button = w
            .finished_page()
            .unwrap()
            .nodes()
            .find(|n| n.id.to_string().ends_with("/restore-page"))
            .unwrap()
            .id
            .clone();
        w.handle(WindowInput::Edit(button, Edit::Press), &mut h);
        let q = w.question().unwrap().root();
        assert!(q.children[0].layout.scrolls);
        assert!(
            q.children[0]
                .text
                .as_ref()
                .unwrap()
                .resolve(&words)
                .contains("77")
        );
        let confirm = crate::preferences::pages::dialogs::confirm_button_id(&q.id);
        w.handle(WindowInput::Undo, &mut h);
        assert!(w.question().is_some());
        w.handle(WindowInput::Edit(confirm, Edit::Press), &mut h);
        let change = PreferencesChange::SetMainPaneRatio(initial);
        assert!(h.contains(&WindowCommand::Submit(change.clone())));
        model.borrow_mut().main_pane_ratio_percent = initial;
        w.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut h);
        w.handle(WindowInput::Undo, &mut h);
        assert!(
            h.contains(&WindowCommand::Submit(PreferencesChange::SetMainPaneRatio(
                77
            )))
        );
    }

    #[test]
    fn problem_link_focuses_the_issues_heading() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.debug.file_warnings.push(Default::default());
        let mut window = controller_with_snapshot(localizer, Rc::new(move || model.clone()));
        let mut host = Vec::new();
        window.handle(
            WindowInput::Open {
                page: Some(SectionId::About.id().into()),
            },
            &mut host,
        );
        let heading = window
            .page()
            .unwrap()
            .tree()
            .root()
            .id
            .keyed("group", "warnings");
        let focused = WindowCommand::Focus(heading);
        assert_eq!(host.last(), Some(&focused));

        for (page, expected) in [
            (
                Some(SectionId::About.id()),
                vec![WindowCommand::Present, focused],
            ),
            (None, vec![WindowCommand::Present]),
        ] {
            host.clear();
            let page = page.map(str::to_owned);
            window.handle(WindowInput::Open { page }, &mut host);
            assert_eq!(host, expected, "About is on the screen");
        }

        let request = DialogRequest::ResetLayouts;
        window.handle(
            WindowInput::Ask {
                request,
                focus_return: None,
            },
            &mut host,
        );
        host.clear();
        let page = Some(SectionId::About.id().to_owned());
        window.handle(WindowInput::Open { page }, &mut host);
        assert_eq!(host, [WindowCommand::Present], "the question has the focus");
    }

    /// "Try again" of a failed save that fails again: the page answers beside its row, and the
    /// window adds no band and no toast.
    #[test]
    fn a_save_that_fails_again_is_said_once() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.debug.last_write_failure = Some("disk full".into());
        let mut window =
            controller_with_snapshot(Rc::clone(&localizer), Rc::new(move || model.clone()));
        let mut host = Vec::new();
        let page = Some(SectionId::About.id().into());
        window.handle(WindowInput::Open { page }, &mut host);
        use crate::preferences::pages::about::{Action, action_of};
        let tree = window.page().unwrap().tree();
        let button = tree
            .nodes()
            .find(|node| action_of(&tree.root().id, &node.id) == Some(Action::SaveNow))
            .expect("the row has its button")
            .id
            .clone();
        host.clear();
        window.handle(WindowInput::Edit(button, Edit::Press), &mut host);
        assert!(host.contains(&WindowCommand::Submit(PreferencesChange::SaveNow)));

        let refused = Err(ChangeFailure::NotSaved {
            message: localizer.text("ui-feedback-not-saved"),
            detail: "disk full".to_owned(),
        });
        window.handle(
            WindowInput::ChangeAnswered(PreferencesChange::SaveNow, refused),
            &mut host,
        );
        assert!(window.notices().band().is_none());
        assert!(window.notices().toast().is_none());
        let tree = window.page().unwrap().tree();
        let answers = tree
            .nodes()
            .filter_map(|node| node.text.as_ref())
            .filter(|text| text.resolve(&localizer) == localizer.text("ui-problem-failed"))
            .count();
        assert_eq!(answers, 1);
    }

    fn opened_on(section: SectionId) -> (WindowController, Vec<WindowCommand>) {
        let mut window = controller();
        let mut host = Vec::new();
        window.handle(WindowInput::Open { page: None }, &mut host);
        window.handle(WindowInput::SectionPicked(section), &mut host);
        host.clear();
        (window, host)
    }

    #[test]
    fn every_section_shown_has_its_page_open() {
        let (mut window, mut host) = opened_on(OPENING_PAGE);
        for section in SectionId::all().iter().copied() {
            window.handle(WindowInput::SectionPicked(section), &mut host);
            assert_eq!(window.page().map(PreferencesPage::section), Some(section));
        }
    }

    #[test]
    fn shortcuts_distinguish_an_unbound_node_from_a_control() {
        use crate::preferences::pages::shortcuts;
        let (mut window, _) = opened_on(SectionId::Shortcuts);
        let page = window.page.as_mut().expect("shortcuts page");
        let id = shortcuts::page_id(&content());
        assert!(page.handle_event(&id, Edit::Press).is_none());
        assert!(
            page.handle_event(&shortcuts::cheat_sheet_id(&id), Edit::Press)
                .is_some()
        );
    }

    #[test]
    fn shortcuts_panel_and_copy_are_separate_page_actions() {
        use crate::preferences::pages::shortcuts;
        let (mut window, mut host) = opened_on(SectionId::Shortcuts);
        let page = shortcuts::page_id(&content());
        window.handle(
            WindowInput::Edit(shortcuts::cheat_sheet_id(&page), Edit::Press),
            &mut host,
        );
        assert!(host.contains(&WindowCommand::Submit(PreferencesChange::ShowShortcuts)));
        host.clear();
        window.handle(
            WindowInput::Edit(shortcuts::copy_id(&page), Edit::Press),
            &mut host,
        );
        assert!(
            host.iter()
                .any(|c| matches!(c,WindowCommand::Copy(text) if text.contains("- **")))
        );
    }
    fn about_copy() -> NodeId {
        let page = content().keyed("page", SectionId::About.id());
        card_id(&page, "identity").child("actions").child("copy")
    }

    #[test]
    fn a_copy_goes_to_the_clipboard_and_the_page_confirms_it() {
        let (mut window, mut host) = opened_on(SectionId::About);
        window.handle(WindowInput::Edit(about_copy(), Edit::Press), &mut host);
        assert!(matches!(host.as_slice(), [WindowCommand::Copy(text)] if !text.is_empty()));
        host.clear();
        window.handle(WindowInput::Copied(Ok(())), &mut host);
        assert_eq!(
            host,
            vec![
                WindowCommand::Render,
                WindowCommand::Announce(TextRef::new(tessera_i18n::ids::UI_ABOUT_COPY_CONFIRMED)),
            ],
            "the About status line confirms it, and says so"
        );
        host.clear();
        window.handle(WindowInput::Copied(Ok(())), &mut host);
        assert!(
            host.is_empty(),
            "an answer nobody waits for changes nothing"
        );
    }

    #[test]
    fn escape_the_page_passes_closes_the_window() {
        let (mut window, mut host) = opened_on(SectionId::About);
        window.handle(WindowInput::Escape, &mut host);
        assert_eq!(host, vec![WindowCommand::Close]);
        assert!(window.page().is_none());
    }

    #[test]
    fn escape_in_a_recording_keeps_the_focus_on_the_same_recorder() {
        use crate::toolkit::component::NodeKind;
        let (mut window, mut host) = opened_on(SectionId::Shortcuts);
        let recorder = window
            .page()
            .expect("the page is open")
            .tree()
            .nodes()
            .filter(|node| node.kind == NodeKind::ShortcutRecorder)
            .nth(1)
            .expect("a second command")
            .id
            .clone();
        window.handle(
            WindowInput::Edit(recorder.clone(), Edit::Toggle(true)),
            &mut host,
        );
        host.clear();
        window.handle(WindowInput::Escape, &mut host);
        assert_eq!(
            host,
            vec![
                WindowCommand::Render,
                WindowCommand::Refresh(recorder.clone()),
                WindowCommand::Focus(recorder.clone()),
            ]
        );
        assert_eq!(window.carried().focus, Some(recorder));
        assert!(window.is_open());
    }

    #[test]
    fn a_recording_and_a_question_are_told_to_whoever_takes_a_key() {
        use crate::toolkit::component::NodeKind;
        let (mut window, mut host) = opened_on(SectionId::Shortcuts);
        assert_eq!((window.recording(), window.asks()), (false, false));
        let recorder = window
            .page()
            .expect("the page is open")
            .tree()
            .nodes()
            .find(|node| node.kind == NodeKind::ShortcutRecorder)
            .expect("a command")
            .id
            .clone();
        window.handle(WindowInput::Edit(recorder, Edit::Toggle(true)), &mut host);
        assert_eq!((window.recording(), window.asks()), (true, false));

        let (mut window, mut host) = opened_on(SectionId::Layouts);
        window.handle(
            WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            },
            &mut host,
        );
        assert_eq!((window.recording(), window.asks()), (false, true));
    }

    #[test]
    fn a_language_change_reopens_the_page_and_keeps_what_the_window_carries() {
        let (mut window, mut host) = opened_on(SectionId::Shortcuts);
        let focus = nav_item_id(SectionId::Shortcuts);
        window.handle(WindowInput::Focused(focus.clone()), &mut host);
        window.handle(WindowInput::Search("gap".into()), &mut host);
        let carried = window.carried();
        host.clear();
        let german = Rc::new(Localizer::with_locale("de"));
        window.handle(WindowInput::LanguageChanged(german), &mut host);
        assert_eq!(
            host,
            vec![WindowCommand::Retext, WindowCommand::Focus(focus)]
        );
        assert_eq!(window.carried(), carried);
        assert_eq!(
            window.page().map(PreferencesPage::section),
            Some(SectionId::Shortcuts)
        );
    }

    #[test]
    fn layout_selection_and_focus_survive_live_retext() {
        use crate::preferences::pages::layouts::gallery_id;
        use crate::toolkit::component::NodeState;

        for question_open in [false, true] {
            let (mut window, mut host) = opened_on(SectionId::Layouts);
            let tree = window.page().unwrap().tree();
            let gallery = gallery_id(&tree.root().id);
            let target = tree
                .get(&gallery)
                .unwrap()
                .children
                .iter()
                .find(|card| {
                    card.kind == NodeKind::ListRow && card.state == NodeState::Checked(false)
                })
                .expect("an unselected layout card")
                .id
                .clone();
            let selected = |window: &WindowController| {
                window.page().unwrap().tree().get(&target).unwrap().state
                    == NodeState::Checked(true)
            };
            window.handle(WindowInput::Edit(target.clone(), Edit::Press), &mut host);
            assert!(selected(&window), "the reader selected the layout card");
            window.handle(WindowInput::Focused(target.clone()), &mut host);
            if question_open {
                window.handle(
                    WindowInput::Ask {
                        request: DialogRequest::ResetLayouts,
                        focus_return: None,
                    },
                    &mut host,
                );
            }
            host.clear();
            window.handle(
                WindowInput::LanguageChanged(Rc::new(Localizer::with_locale("de"))),
                &mut host,
            );
            if question_open {
                assert!(!host.contains(&WindowCommand::Retext));
                window.handle(WindowInput::Escape, &mut host);
            }
            assert!(selected(&window), "retext reset the selected layout card");
            assert!(host.ends_with(&[WindowCommand::Retext, WindowCommand::Focus(target.clone())]));
            assert_eq!(window.localizer.locale(), "de");
        }
    }

    #[test]
    fn the_reset_question_is_the_core_dialog_and_its_cancel_closes_it() {
        let (mut window, mut host) = opened_on(SectionId::About);
        window.handle(
            WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: Some(about_copy()),
            },
            &mut host,
        );
        let tree = window.question().expect("the question tree").clone();
        let close = tree
            .nodes()
            .find(|node| node.kind == NodeKind::Button)
            .expect("a button")
            .id
            .clone();
        host.clear();
        window.handle(WindowInput::Escape, &mut host);
        assert_eq!(
            host,
            vec![
                WindowCommand::CloseQuestion,
                WindowCommand::Focus(about_copy())
            ]
        );
        assert!(window.question().is_none());
        let _ = close;
    }

    #[test]
    fn a_question_opens_again_after_each_way_to_close() {
        use crate::preferences::pages::dialogs::{CANCEL_KEY, confirm_button_id};
        let (mut window, mut host) = opened_on(SectionId::About);
        let press = |node| WindowInput::Edit(node, Edit::Press);
        let ways: [&dyn Fn(&NodeId) -> WindowInput; 5] = [
            &|_| WindowInput::QuestionClosed,
            &|_| WindowInput::Escape,
            &|question| press(question.child(CANCEL_KEY)),
            &|question| press(confirm_button_id(question)),
            &|_| WindowInput::QuestionClosed,
        ];
        for (at, way) in ways.iter().enumerate() {
            host.clear();
            window.handle(
                WindowInput::Ask {
                    request: DialogRequest::ResetLayouts,
                    focus_return: None,
                },
                &mut host,
            );
            assert!(
                host.contains(&WindowCommand::OpenQuestion(DialogRequest::ResetLayouts)),
                "question {at}: {host:?}"
            );
            let question = window.question().expect("the question").root().id.clone();
            window.handle(way(&question), &mut host);
            assert!(window.question().is_none(), "way {at} left the question");
        }
    }

    #[test]
    fn only_confirming_the_question_sends_one_usable_integration_consent() {
        use crate::preferences::pages::dialogs::confirm_button_id;
        use crate::{IntegrationAction, IntegrationKind, IntegrationState, IntegrationStatus};
        use tessera_i18n::ids::UI_INTEGRATION_STATE_ABSENT;

        let (mut window, mut host) = opened_on(SectionId::Application);
        let request = DialogRequest::Consent {
            action: IntegrationAction::Install,
            status: IntegrationStatus {
                kind: IntegrationKind::new(
                    UI_INTEGRATION_STATE_ABSENT,
                    UI_INTEGRATION_STATE_ABSENT,
                    UI_INTEGRATION_STATE_ABSENT,
                ),
                state: IntegrationState::Absent,
                location: String::new(),
            },
        };
        window.handle(
            WindowInput::Ask {
                request: request.clone(),
                focus_return: None,
            },
            &mut host,
        );
        window.handle(WindowInput::Escape, &mut host);
        assert!(
            !host
                .iter()
                .any(|command| matches!(command, WindowCommand::RunIntegration(_)))
        );

        window.handle(
            WindowInput::Ask {
                request,
                focus_return: None,
            },
            &mut host,
        );
        let confirm =
            confirm_button_id(&window.question().expect("the consent question").root().id);
        window.handle(WindowInput::Edit(confirm.clone(), Edit::Press), &mut host);
        window.handle(WindowInput::Edit(confirm, Edit::Press), &mut host);
        let mut delivered = host.into_iter().filter_map(|command| match command {
            WindowCommand::RunIntegration(confirmed) => Some(confirmed),
            _ => None,
        });
        let original: Confirmed = delivered.next().expect("the consent reaches the host");
        assert_eq!(original.action(), IntegrationAction::Install);
        assert!(delivered.next().is_none());
    }

    pub(super) struct FakeIntegration {
        kind: crate::IntegrationKind,
        state: std::sync::Mutex<crate::IntegrationState>,
    }

    impl FakeIntegration {
        const SHELL: crate::IntegrationKind = crate::IntegrationKind::new(
            tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
            tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
            tessera_i18n::ids::UI_SECTION_INTEGRATION,
        );

        fn new(state: crate::IntegrationState) -> std::sync::Arc<Self> {
            std::sync::Arc::new(Self {
                kind: Self::SHELL,
                state: std::sync::Mutex::new(state),
            })
        }
    }

    impl crate::IntegrationProvider for FakeIntegration {
        fn status(&self) -> crate::IntegrationStatus {
            crate::IntegrationStatus {
                kind: self.kind,
                state: self.state.lock().unwrap().clone(),
                location: String::new(),
            }
        }

        fn apply(
            &self,
            confirmed: crate::Confirmed,
        ) -> Result<crate::IntegrationOutcome, crate::IntegrationError> {
            Ok(match confirmed.action() {
                crate::IntegrationAction::Install => crate::IntegrationOutcome::NextLogin,
                crate::IntegrationAction::Remove => crate::IntegrationOutcome::Removed {
                    cleanup_failures: Vec::new(),
                },
            })
        }
    }

    #[rstest::rstest]
    #[case::gnome(
        FakeIntegration::SHELL,
        tessera_i18n::ids::UI_INTEGRATION_SHELL_QUESTION_INSTALL
    )]
    #[case::kde(
        crate::IntegrationKind::script(),
        tessera_i18n::ids::UI_INTEGRATION_SCRIPT_QUESTION_INSTALL
    )]
    fn tray_integration_install_requires_consent_for_the_desktop(
        #[case] kind: crate::IntegrationKind,
        #[case] title: tessera_i18n::Message,
    ) {
        use crate::preferences::pages::dialogs::{CANCEL_KEY, confirm_button_id};

        let integration = std::sync::Arc::new(FakeIntegration {
            kind,
            state: std::sync::Mutex::new(crate::IntegrationState::Absent),
        });
        let mut window =
            controller_with_integration(Some(crate::IntegrationHandle::new(integration)));
        let mut host = Vec::new();
        window.handle(
            WindowInput::Open {
                page: Some(SectionId::Rules.id().into()),
            },
            &mut host,
        );
        assert_eq!(window.shown(), SectionId::Rules);
        host.clear();

        window.handle(WindowInput::AskIntegrationInstall, &mut host);
        assert_eq!(window.shown(), SectionId::Session);
        let question = window.question().expect("one press opens consent");
        assert_eq!(question.root().text, Some(TextRef::new(title)));
        assert!(
            !host
                .iter()
                .any(|c| matches!(c, WindowCommand::RunIntegration(_))),
            "opening consent does not install"
        );
        let cancel = question.root().id.child(CANCEL_KEY);
        window.handle(WindowInput::Edit(cancel, Edit::Press), &mut host);
        assert!(window.question().is_none());
        assert!(
            !host
                .iter()
                .any(|c| matches!(c, WindowCommand::RunIntegration(_))),
            "Cancel does not install"
        );

        window.handle(WindowInput::AskIntegrationInstall, &mut host);
        let confirm = confirm_button_id(&window.question().expect("consent").root().id);
        window.handle(WindowInput::Edit(confirm.clone(), Edit::Press), &mut host);
        window.handle(WindowInput::Edit(confirm, Edit::Press), &mut host);
        let mut actions = host.into_iter().filter_map(|command| match command {
            WindowCommand::RunIntegration(confirmed) => Some(confirmed.action()),
            _ => None,
        });
        assert_eq!(actions.next(), Some(crate::IntegrationAction::Install));
        assert_eq!(actions.next(), None);
    }

    #[test]
    fn tray_integration_install_does_not_open_a_second_first_question() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.debug.integration = Some(crate::IntegrationHandle::new(FakeIntegration::new(
            crate::IntegrationState::Absent,
        )));
        model.welcome = Some(crate::preferences::Welcome {
            can_arrange: false,
            start_at_login: None,
            needs_permission: false,
        });
        let mut window = controller_with_snapshot(localizer, Rc::new(move || model.clone()));
        let mut host = Vec::new();
        window.handle(
            WindowInput::Open {
                page: Some(SectionId::Session.id().into()),
            },
            &mut host,
        );
        host.clear();
        window.handle(WindowInput::AskIntegrationInstall, &mut host);
        assert!(window.question().is_none());
        assert!(
            !host
                .iter()
                .any(|c| matches!(c, WindowCommand::RunIntegration(_)))
        );
    }

    #[test]
    fn tray_integration_install_rechecks_a_stale_status() {
        let fake = FakeIntegration::new(crate::IntegrationState::Absent);
        let handle = crate::IntegrationHandle::new(fake.clone());
        *fake.state.lock().unwrap() = crate::IntegrationState::Installed;
        let mut window = controller_with_integration(Some(handle));
        let mut host = Vec::new();
        window.handle(
            WindowInput::Open {
                page: Some(SectionId::Rules.id().into()),
            },
            &mut host,
        );
        window.handle(WindowInput::AskIntegrationInstall, &mut host);
        assert_eq!(window.shown(), SectionId::Session);
        assert!(window.question().is_none());
        assert!(
            !host
                .iter()
                .any(|c| matches!(c, WindowCommand::RunIntegration(_)))
        );
    }

    /// A provider that still shows the state of the model but cannot answer a fresh read.
    struct UnreadableNow;

    impl crate::IntegrationProvider for UnreadableNow {
        fn status(&self) -> crate::IntegrationStatus {
            FakeIntegration::new(crate::IntegrationState::Absent).status()
        }

        fn fresh_status(&self) -> Option<crate::IntegrationStatus> {
            None
        }

        fn apply(
            &self,
            _confirmed: crate::Confirmed,
        ) -> Result<crate::IntegrationOutcome, crate::IntegrationError> {
            unreachable!("no consent was given")
        }
    }

    #[test]
    fn tray_integration_install_without_a_fresh_answer_shows_the_page_error() {
        let mut window = controller_with_integration(Some(crate::IntegrationHandle::new(
            std::sync::Arc::new(UnreadableNow),
        )));
        let mut host = Vec::new();
        window.handle(
            WindowInput::Open {
                page: Some(SectionId::Rules.id().into()),
            },
            &mut host,
        );
        window.handle(WindowInput::AskIntegrationInstall, &mut host);
        assert!(
            window.question().is_none(),
            "a state that could not be read must not ask"
        );
        assert_eq!(
            window.shown(),
            SectionId::Session,
            "the page that offers the change is shown"
        );
        let failed = TextRef::new(tessera_i18n::ids::UI_INTEGRATION_INSTALL_FAILED);
        let tree = window.finished_page().expect("the page is built");
        assert!(
            tree.nodes().any(|node| node.text.as_ref() == Some(&failed)),
            "the page shows its own failure"
        );
        assert!(
            !host
                .iter()
                .any(|c| matches!(c, WindowCommand::RunIntegration(_)))
        );
    }

    #[test]
    fn integration_band_requires_consent_on_the_first_page() {
        use crate::preferences::pages::{dialogs::confirm_button_id, integration};
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        crate::preferences::capture::missing_integration(&mut model);
        let mut window = controller_with_snapshot(localizer, Rc::new(move || model.clone()));
        let mut host = Vec::new();
        window.handle(
            WindowInput::Open {
                page: Some(SectionId::Session.id().into()),
            },
            &mut host,
        );
        let tree = window.page().unwrap().tree();
        let button = integration::action_id(&tree.root().id, crate::IntegrationAction::Install);
        assert!(tree.get(&button).is_some());
        for yes in [false, true] {
            host.clear();
            window.handle(WindowInput::Edit(button.clone(), Edit::Press), &mut host);
            let confirm = confirm_button_id(&window.question().expect("consent").root().id);
            assert!(
                !host
                    .iter()
                    .any(|c| matches!(c, WindowCommand::RunIntegration(_)))
            );
            window.handle(
                if yes {
                    WindowInput::Edit(confirm, Edit::Press)
                } else {
                    WindowInput::Escape
                },
                &mut host,
            );
            assert_eq!(
                host.iter()
                    .filter(|c| matches!(c, WindowCommand::RunIntegration(_)))
                    .count(),
                usize::from(yes)
            );
        }
    }

    #[test]
    fn about_integration_requires_consent_for_the_offered_action() {
        use crate::preferences::pages::about::{self, Action};
        use crate::preferences::pages::dialogs::confirm_button_id;
        use crate::{IntegrationAction, IntegrationHandle, IntegrationState};

        for (state, action, expected) in [
            (
                IntegrationState::Absent,
                Action::Install,
                IntegrationAction::Install,
            ),
            (
                IntegrationState::Installed,
                Action::Remove,
                IntegrationAction::Remove,
            ),
        ] {
            let mut window = controller_with_integration(Some(IntegrationHandle::new(
                FakeIntegration::new(state),
            )));
            let mut host = Vec::new();
            window.handle(
                WindowInput::Open {
                    page: Some(SectionId::About.id().into()),
                },
                &mut host,
            );
            let page = window.page().expect("About is open").tree();
            let button = page
                .nodes()
                .find(|node| about::action_of(&page.root().id, &node.id) == Some(action))
                .expect("the integration action is offered")
                .id
                .clone();
            let press = || WindowInput::Edit(button.clone(), Edit::Press);

            host.clear();
            window.handle(press(), &mut host);
            assert!(
                window.question().is_some(),
                "About must ask before {action:?}"
            );
            window.handle(WindowInput::Escape, &mut host);
            assert!(window.question().is_none());
            assert!(
                !host
                    .iter()
                    .any(|command| matches!(command, WindowCommand::RunIntegration(_)))
            );

            window.handle(press(), &mut host);
            let confirm = confirm_button_id(&window.question().expect("consent is open").root().id);
            window.handle(WindowInput::Edit(confirm.clone(), Edit::Press), &mut host);
            window.handle(WindowInput::Edit(confirm, Edit::Press), &mut host);
            let mut actions = host.iter().filter_map(|command| match command {
                WindowCommand::RunIntegration(confirmed) => Some(confirmed.action()),
                _ => None,
            });
            assert_eq!(actions.next(), Some(expected));
            assert_eq!(actions.next(), None);

            let (mut unavailable, mut host) = opened_on(SectionId::About);
            unavailable.handle(press(), &mut host);
            assert!(unavailable.question().is_none());
            assert!(
                host.is_empty(),
                "an unavailable action must not be forwarded"
            );
        }
    }

    #[test]
    fn an_opened_result_empties_the_search() {
        let (mut window, mut host) = opened_on(OPENING_PAGE);
        window.handle(WindowInput::Search("gap".into()), &mut host);
        host.clear();
        window.handle(
            WindowInput::SearchHit {
                section: SectionId::Spacing,
                anchor: "no-such-anchor".into(),
            },
            &mut host,
        );
        assert_eq!(window.search(), "");
        assert!(host.contains(&WindowCommand::ClearSearch));
    }

    #[test]
    fn a_search_hit_opens_its_section_and_focuses_the_anchor() {
        let (mut window, mut host) = opened_on(OPENING_PAGE);
        window.handle(WindowInput::SectionPicked(SectionId::Shortcuts), &mut host);
        let (anchor, id) = window
            .page()
            .and_then(|page| {
                page.tree()
                    .nodes()
                    .find_map(|node| node.anchor.clone().map(|anchor| (anchor, node.id.clone())))
            })
            .expect("the shortcuts page has an anchor");
        window.handle(WindowInput::SectionPicked(OPENING_PAGE), &mut host);
        host.clear();
        window.handle(
            WindowInput::SearchHit {
                section: SectionId::Shortcuts,
                anchor,
            },
            &mut host,
        );
        assert_eq!(window.shown(), SectionId::Shortcuts);
        assert_eq!(host.last(), Some(&WindowCommand::Focus(id)));
    }

    #[test]
    fn the_retry_of_the_band_sends_the_refused_change_again() {
        let (mut window, mut host) = opened_on(SectionId::About);
        let change = PreferencesChange::SetTilingEnabled(true);
        let refused = Err(ChangeFailure::Rejected("no".into()));
        window.handle(
            WindowInput::ChangeAnswered(change.clone(), refused),
            &mut host,
        );
        let tree = window.finished_page().expect("the shown page");
        let band = tree
            .nodes()
            .find(|node| {
                node.kind == NodeKind::Banner && node.id.key("banner") == Some("save-failed")
            })
            .expect("the refusal band");
        let retry = band
            .children
            .iter()
            .find(|node| node.kind == NodeKind::Button)
            .expect("the retry button")
            .id
            .clone();
        host.clear();
        window.handle(WindowInput::Edit(retry, Edit::Press), &mut host);
        assert_eq!(host.first(), Some(&WindowCommand::Submit(change)));
    }

    #[test]
    fn an_open_rule_editor_holds_a_language_change_until_it_closes() {
        let (mut window, mut host) = opened_on(SectionId::Rules);
        let effects = window
            .page
            .as_mut()
            .expect("rules page")
            .draft_rule("firefox", "");
        window.run(effects, &mut host);
        window.handle(WindowInput::ModelChanged, &mut host);
        assert!(window.page().and_then(PreferencesPage::dialog).is_some());
        host.clear();
        window.handle(
            WindowInput::LanguageChanged(Rc::new(Localizer::with_locale("de"))),
            &mut host,
        );
        assert!(!host.contains(&WindowCommand::Retext), "{host:?}");
        window.handle(WindowInput::Escape, &mut host);
        assert!(window.page().and_then(PreferencesPage::dialog).is_none());
        assert!(host.contains(&WindowCommand::Retext), "{host:?}");
    }

    /// A Rules page over three area rules, the first with `titles`; `refuse` makes the session
    /// refuse every change.
    fn rules_controller(refuse: bool, titles: &[&str]) -> WindowController {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.workspace_assignment_rows = ["a.A", "b.B", "c.C"]
            .iter()
            .zip(0u32..)
            .map(
                |(id, workspace)| crate::preferences::WorkspaceAssignmentRow {
                    id: (*id).to_owned(),
                    window_titles: if workspace == 0 {
                        titles.iter().map(|title| (*title).to_owned()).collect()
                    } else {
                        Vec::new()
                    },
                    destination: tessera_core::rules::RuleDestination::named(
                        tessera_core::model::WorkspaceId::new(workspace),
                    ),
                    enabled: true,
                },
            )
            .collect();
        model.general.workspace_assignments_unsupported = None;
        let window = NodeId::root(Surface::Preferences).child("window");
        let session = WindowSession::new(
            Rc::clone(&localizer),
            Rc::new(move |_| {
                if refuse {
                    Err(ChangeFailure::Rejected("no".into()))
                } else {
                    Ok(())
                }
            }),
            Rc::new(move || model.clone()),
            NoticesState::new(window.clone(), content(), true, false),
        );
        let notices = session.shared_notices();
        WindowController::sharing(notices, SessionTerms::default(), localizer).with_pages(Box::new(
            PageSet::<UnitProfile>::new(session, window, content()),
        ))
    }

    /// What the rule rows show, in order (their ids are positions, not rules).
    fn rule_rows(window: &WindowController) -> Vec<String> {
        window
            .page()
            .expect("a page")
            .tree()
            .nodes()
            .filter(|node| node.kind == NodeKind::ListRow)
            .map(|node| format!("{node:?}"))
            .collect()
    }

    /// The nodes of the rule rows, in order.
    fn rule_row_ids(window: &WindowController) -> Vec<NodeId> {
        window
            .page()
            .expect("a page")
            .tree()
            .nodes()
            .filter(|node| node.look == Look::RuleRow)
            .map(|node| node.id.clone())
            .collect()
    }

    /// The reader drops the row at `from` of `rows` onto the row at `onto`.
    fn dropped(rows: &[NodeId], from: usize, onto: usize) -> WindowInput {
        WindowInput::Drop {
            node: rows[from].clone(),
            onto: rows[onto].clone(),
        }
    }

    fn opened_on_rules(refuse: bool) -> (WindowController, Vec<WindowCommand>) {
        opened_on_rules_with(refuse, &[])
    }

    fn opened_on_rules_with(
        refuse: bool,
        titles: &[&str],
    ) -> (WindowController, Vec<WindowCommand>) {
        let mut window = rules_controller(refuse, titles);
        let mut host = Vec::new();
        window.handle(WindowInput::Open { page: None }, &mut host);
        window.handle(WindowInput::SectionPicked(SectionId::Rules), &mut host);
        host.clear();
        (window, host)
    }

    #[test]
    fn a_dropped_area_rule_moves_renders_says_where_it_landed_and_keeps_the_focus() {
        let (mut window, mut host) = opened_on_rules(false);
        let before = rule_rows(&window);
        let rows = rule_row_ids(&window);

        window.handle(dropped(&rows, 0, 1), &mut host);
        let change = host
            .iter()
            .find_map(|command| match command {
                WindowCommand::Submit(change) => Some(change.clone()),
                _ => None,
            })
            .expect("move submitted");
        window.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut host);

        assert_ne!(rule_rows(&window), before);
        assert!(host.contains(&WindowCommand::Render), "{host:?}");
        assert!(
            host.iter()
                .any(|command| matches!(command, WindowCommand::Announce(_))),
            "{host:?}"
        );
        assert!(
            host.iter().any(|command| matches!(command, WindowCommand::Focus(row) if row.to_string().contains("assignment-1"))),
            "{host:?}"
        );
    }

    /// Drops the row at `from` onto the row at `onto` over three rules, the first with the rows 0
    /// and 1, and answers each move the page asks for: the places of the rules it moved.
    fn moves_of_a_drop(from: usize, onto: usize) -> Vec<(usize, usize)> {
        let (mut window, mut host) = opened_on_rules_with(false, &["Docs", "Mail"]);
        let rows = rule_row_ids(&window);
        assert_eq!(rows.len(), 4, "a rule has one row for each title");
        window.handle(dropped(&rows, from, onto), &mut host);
        let mut moves = Vec::new();
        while let Some(change) = host.iter().find_map(|command| match command {
            WindowCommand::Submit(change) => Some(change.clone()),
            _ => None,
        }) {
            let PreferencesChange::MoveWorkspaceAssignment { index, to } = &change else {
                panic!("not a move: {change:?}");
            };
            moves.push((*index, *to));
            host.clear();
            window.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut host);
        }
        moves
    }

    #[test]
    fn a_dragged_rule_moves_itself_when_an_earlier_rule_has_two_titles() {
        assert_eq!(
            moves_of_a_drop(2, 0),
            [(1, 0)],
            "the second rule to the top"
        );
        assert_eq!(
            moves_of_a_drop(3, 2),
            [(2, 1)],
            "the last rule one place up"
        );
        assert_eq!(
            moves_of_a_drop(1, 3),
            [(0, 1), (1, 2)],
            "a rule by its second row"
        );
    }

    #[test]
    fn a_row_dropped_on_another_row_of_its_rule_moves_nothing() {
        assert!(moves_of_a_drop(0, 1).is_empty());
        assert!(moves_of_a_drop(1, 0).is_empty());
    }

    #[test]
    fn a_refused_drop_leaves_the_order_and_says_nothing_of_a_move() {
        let (mut window, mut host) = opened_on_rules(true);
        let before = rule_rows(&window);
        let rows = rule_row_ids(&window);

        window.handle(dropped(&rows, 0, 1), &mut host);
        let change = host
            .iter()
            .find_map(|command| match command {
                WindowCommand::Submit(change) => Some(change.clone()),
                _ => None,
            })
            .expect("move submitted");
        window.handle(
            WindowInput::ChangeAnswered(change, Err(ChangeFailure::Rejected("no".into()))),
            &mut host,
        );

        assert_eq!(rule_rows(&window), before);
        assert!(
            !host
                .iter()
                .any(|command| matches!(command, WindowCommand::Announce(_))),
            "{host:?}"
        );
        assert!(window.notices().band().is_some() || host.contains(&WindowCommand::Render));
    }

    /// The switch of the first area rule, and what its edit asked the session.
    fn turn_off_first_rule(
        window: &mut WindowController,
        host: &mut Vec<WindowCommand>,
    ) -> (NodeId, PreferencesChange) {
        let switch = window
            .page()
            .expect("a page")
            .tree()
            .nodes()
            .map(|node| node.id.clone())
            .find(|id| id.to_string().ends_with("enabled"))
            .expect("a rule switch");
        window.handle(WindowInput::Edit(switch.clone(), Edit::Toggle(false)), host);
        let change = host
            .iter()
            .find_map(|command| match command {
                WindowCommand::Submit(change) => Some(change.clone()),
                _ => None,
            })
            .expect("the switch asked the session");
        (switch, change)
    }

    #[test]
    fn a_refused_edit_shows_the_confirmed_value_on_its_control_again() {
        let (mut window, mut host) = opened_on_rules(true);
        let (switch, change) = turn_off_first_rule(&mut window, &mut host);
        host.clear();

        window.handle(
            WindowInput::ChangeAnswered(change, Err(ChangeFailure::Rejected("no".into()))),
            &mut host,
        );

        let render = host.iter().position(|c| *c == WindowCommand::Render);
        let refresh = host
            .iter()
            .position(|c| *c == WindowCommand::Refresh(switch.clone()));
        assert!(
            matches!((render, refresh), (Some(render), Some(refresh)) if render < refresh),
            "the control goes back after the page is drawn: {host:?}"
        );
    }

    #[test]
    fn an_accepted_edit_leaves_its_control_alone() {
        let (mut window, mut host) = opened_on_rules(false);
        let (switch, change) = turn_off_first_rule(&mut window, &mut host);
        host.clear();

        window.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut host);

        assert!(!host.contains(&WindowCommand::Refresh(switch)), "{host:?}");
    }

    fn padding(window: &WindowController) -> &crate::toolkit::component::TreeNode {
        window
            .page()
            .expect("a page is shown")
            .tree()
            .nodes()
            .find(|node| {
                node.kind == NodeKind::Number && node.id.key("row") == Some("tiling.padding")
            })
            .expect("the spacing page has the padding box")
    }

    fn padding_draft(window: &WindowController) -> Option<String> {
        use crate::toolkit::component::NodeState;
        match &padding(window).state {
            NodeState::Number(number) => number.draft.clone(),
            _ => panic!("the padding box has a number state"),
        }
    }

    #[test]
    fn an_unconfirmed_entry_survives_a_trip_to_another_section() {
        let (mut window, mut host) = opened_on(SectionId::Spacing);
        let padding = padding(&window).id.clone();
        window.handle(
            WindowInput::Edit(padding, Edit::Text("invalid draft".into())),
            &mut host,
        );
        assert_eq!(padding_draft(&window).as_deref(), Some("invalid draft"));

        window.handle(WindowInput::SectionPicked(SectionId::Layouts), &mut host);
        window.handle(WindowInput::SectionPicked(SectionId::Spacing), &mut host);

        assert_eq!(padding_draft(&window).as_deref(), Some("invalid draft"));
    }

    /// A request for the open page shows nothing anew, so an outside change comes with the reload.
    #[test]
    fn a_value_changed_outside_reaches_the_open_page_and_leaves_its_draft() {
        use crate::toolkit::component::NodeState;
        let localizer = Rc::new(Localizer::with_locale("en"));
        let model = Rc::new(std::cell::RefCell::new(PreferencesModel::new(&localizer)));
        let read = Rc::clone(&model);
        let mut window =
            controller_with_snapshot(localizer, Rc::new(move || read.borrow().clone()));
        let mut host = Vec::new();
        let page = Some(SectionId::Spacing.id().to_owned());
        window.handle(WindowInput::Open { page: page.clone() }, &mut host);
        let entry = padding(&window).id.clone();
        window.handle(
            WindowInput::Edit(entry, Edit::Text("invalid draft".into())),
            &mut host,
        );
        let value = |window: &WindowController| match &padding(window).state {
            NodeState::Number(number) => number.value,
            _ => panic!("the padding box has a number state"),
        };
        let before = value(&window);

        model.borrow_mut().general.screen_padding =
            crate::preferences::uniform_margins(true, before + 3);
        window.handle(WindowInput::ModelChanged, &mut host);
        window.handle(WindowInput::Open { page }, &mut host);

        assert_eq!(value(&window), before + 3);
        assert_eq!(padding_draft(&window).as_deref(), Some("invalid draft"));
    }

    #[test]
    fn a_closed_window_opens_its_pages_without_the_old_drafts() {
        let (mut window, mut host) = opened_on(SectionId::Spacing);
        let padding = padding(&window).id.clone();
        window.handle(
            WindowInput::Edit(padding, Edit::Text("invalid draft".into())),
            &mut host,
        );
        window.handle(WindowInput::SectionPicked(SectionId::Layouts), &mut host);
        window.handle(WindowInput::Closed, &mut host);
        window.handle(WindowInput::Open { page: None }, &mut host);
        window.handle(WindowInput::SectionPicked(SectionId::Spacing), &mut host);

        assert_eq!(padding_draft(&window), None);
    }

    #[test]
    fn a_drop_the_window_cannot_apply_is_ignored() {
        let (mut window, mut host) = opened_on_rules(false);
        let before = rule_rows(&window);
        let rows = rule_row_ids(&window);
        // A node that is no rule, and a drop that goes nowhere.
        window.handle(dropped(&[content(), rows[0].clone()], 0, 1), &mut host);
        window.handle(dropped(&rows, 1, 1), &mut host);
        assert!(host.is_empty(), "{host:?}");
        // The editor holds the window.
        let effects = window
            .page
            .as_mut()
            .expect("rules page")
            .draft_rule("firefox", "");
        window.run(effects, &mut host);
        host.clear();
        window.handle(dropped(&rows, 0, 1), &mut host);
        assert!(host.is_empty(), "{host:?}");
        window.handle(WindowInput::Escape, &mut host);
        assert_eq!(rule_rows(&window), before);
        // A question holds the window.
        window.handle(
            WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            },
            &mut host,
        );
        host.clear();
        window.handle(dropped(&rows, 0, 1), &mut host);
        assert!(host.is_empty(), "{host:?}");
        assert_eq!(rule_rows(&window), before);
    }

    #[test]
    fn a_drop_on_another_page_or_without_a_page_is_ignored() {
        let rows = rule_row_ids(&opened_on_rules(false).0);
        let (mut window, mut host) = opened_on(SectionId::About);
        window.handle(dropped(&rows, 0, 1), &mut host);
        assert!(host.is_empty(), "{host:?}");
        let mut bare = super::controller();
        bare.handle(dropped(&rows, 0, 1), &mut host);
        assert!(host.is_empty(), "{host:?}");
    }

    /// The cycle rows of the Layouts page, in order.
    fn cycle_rows(window: &WindowController) -> Vec<NodeId> {
        use crate::preferences::pages::layouts::gallery_id;
        let tree = window.page().expect("a page").tree();
        tree.get(&gallery_id(&tree.root().id))
            .expect("the cycle")
            .children
            .iter()
            .filter(|row| row.kind == NodeKind::ListRow)
            .map(|row| row.id.clone())
            .collect()
    }

    #[test]
    fn a_dropped_layout_moves_renders_says_where_it_landed_and_keeps_the_focus() {
        let (mut window, mut host) = opened_on(SectionId::Layouts);
        let before = cycle_rows(&window);

        window.handle(dropped(&before, 0, 1), &mut host);
        let change = host
            .iter()
            .find_map(|command| match command {
                WindowCommand::Submit(change) => Some(change.clone()),
                _ => None,
            })
            .expect("move submitted");
        host.clear();
        window.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut host);

        let after = cycle_rows(&window);
        assert_eq!(after[..2], [before[1].clone(), before[0].clone()]);
        assert!(host.contains(&WindowCommand::Render), "{host:?}");
        assert!(
            host.iter()
                .any(|command| matches!(command, WindowCommand::Announce(_))),
            "{host:?}"
        );
        assert!(
            host.contains(&WindowCommand::Focus(before[0].clone())),
            "{host:?}"
        );
    }

    #[test]
    fn alt_arrows_on_a_cycle_row_move_it_as_a_drop_does() {
        use crate::preferences::OrderArrow;
        let (mut window, mut host) = opened_on(SectionId::Layouts);
        let before = cycle_rows(&window);
        let submitted = |host: &[WindowCommand]| {
            host.iter()
                .find_map(|command| match command {
                    WindowCommand::Submit(change) => Some(change.clone()),
                    _ => None,
                })
                .expect("move submitted")
        };

        window.handle(
            WindowInput::Reorder {
                node: before[0].clone(),
                arrow: OrderArrow::Up,
            },
            &mut host,
        );
        assert!(host.is_empty(), "the first row cannot go earlier: {host:?}");

        window.handle(
            WindowInput::Reorder {
                node: before[1].clone(),
                arrow: OrderArrow::Up,
            },
            &mut host,
        );
        let up = submitted(&host);
        host.clear();
        let (mut dropped_window, mut dropped_host) = opened_on(SectionId::Layouts);
        dropped_window.handle(dropped(&before, 1, 0), &mut dropped_host);
        assert_eq!(up, submitted(&dropped_host));
    }

    #[test]
    fn alt_arrows_outside_the_layouts_page_are_ignored() {
        use crate::preferences::OrderArrow;
        let (mut window, mut host) = opened_on(SectionId::About);
        let node = window.page().expect("a page").tree().root().id.clone();
        window.handle(
            WindowInput::Reorder {
                node,
                arrow: OrderArrow::Down,
            },
            &mut host,
        );
        assert!(host.is_empty(), "{host:?}");
    }

    #[test]
    fn a_row_dropped_onto_another_takes_its_place() {
        let (mut window, mut host) = opened_on(SectionId::Layouts);
        let rows = cycle_rows(&window);

        window.handle(dropped(&rows, 1, 1), &mut host);
        assert!(host.is_empty(), "a row dropped on itself stays: {host:?}");

        window.handle(dropped(&rows, 0, 2), &mut host);
        let change = host
            .iter()
            .find_map(|command| match command {
                WindowCommand::Submit(change) => Some(change.clone()),
                _ => None,
            })
            .expect("move submitted");
        window.handle(WindowInput::ChangeAnswered(change, Ok(())), &mut host);
        assert_eq!(
            cycle_rows(&window)[..3],
            [rows[1].clone(), rows[2].clone(), rows[0].clone()]
        );
    }

    #[test]
    fn a_drop_outside_the_cycle_or_the_layouts_page_is_ignored() {
        let (mut window, mut host) = opened_on(SectionId::Layouts);
        let rows = cycle_rows(&window);
        let root = window.page().expect("a page").tree().root().id.clone();
        window.handle(
            WindowInput::Drop {
                node: rows[0].clone(),
                onto: root,
            },
            &mut host,
        );
        assert!(host.is_empty(), "{host:?}");

        let (mut about, mut about_host) = opened_on(SectionId::About);
        about.handle(
            WindowInput::Drop {
                node: rows[0].clone(),
                onto: rows[1].clone(),
            },
            &mut about_host,
        );
        assert!(about_host.is_empty(), "{about_host:?}");
    }

    #[test]
    fn a_layout_drop_the_window_cannot_apply_is_ignored() {
        let (mut window, mut host) = opened_on(SectionId::Layouts);
        let before = cycle_rows(&window);
        window.handle(dropped(&before, 1, 1), &mut host);
        assert!(host.is_empty(), "{host:?}");
        window.handle(
            WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            },
            &mut host,
        );
        host.clear();
        window.handle(dropped(&before, 0, 1), &mut host);
        assert!(host.is_empty(), "{host:?}");
        assert_eq!(cycle_rows(&window), before);
    }

    #[test]
    fn the_order_hint_is_the_rules_page_hint_and_empty_elsewhere() {
        let (mut window, mut host) = opened_on_rules(false);
        assert!(!window.order_hint().is_empty());
        window.handle(WindowInput::SectionPicked(SectionId::About), &mut host);
        assert!(window.order_hint().is_empty());
    }

    #[test]
    fn an_areas_request_for_a_rule_opens_the_rules_editor_for_that_application() {
        let (mut window, mut host) = opened_on(SectionId::Session);
        window.run(
            vec![PageEffect::Areas(AreasRequest::CreateRule {
                app: "firefox".to_owned(),
                title: String::new(),
            })],
            &mut host,
        );
        assert_eq!(window.shown(), SectionId::Rules);
        assert!(
            host.contains(&WindowCommand::Show(SectionId::Rules)),
            "{host:?}"
        );
        assert!(host.contains(&WindowCommand::Render), "{host:?}");
        assert!(window.page().and_then(PreferencesPage::dialog).is_some());
    }

    #[test]
    fn an_areas_request_with_a_window_title_drafts_a_rule_that_matches_the_title() {
        let (mut window, mut host) = opened_on(SectionId::Session);
        window.run(
            vec![PageEffect::Areas(AreasRequest::CreateRule {
                app: "firefox".to_owned(),
                title: "Docs".to_owned(),
            })],
            &mut host,
        );
        let editor = window
            .page()
            .and_then(PreferencesPage::dialog)
            .expect("editor");
        assert!(
            format!("{editor:?}").contains("Docs"),
            "the editor carries the window title"
        );
    }

    #[test]
    fn a_refused_question_releases_the_queue() {
        use crate::{IntegrationAction, IntegrationKind, IntegrationState, IntegrationStatus};
        use tessera_i18n::ids::*;
        let (mut window, mut host, _) = spied();
        host.clear();
        let refused = DialogRequest::Consent {
            action: IntegrationAction::Remove,
            status: IntegrationStatus {
                kind: IntegrationKind::new(
                    UI_INTEGRATION_GNOME_TITLE,
                    UI_INTEGRATION_GNOME_DESCRIPTION,
                    UI_SECTION_INTEGRATION,
                ),
                state: IntegrationState::Absent,
                location: String::new(),
            },
        };
        let duplicate_cards = DialogRequest::AddToCycle {
            custom: false,
            outside: vec![tessera_core::layout::LayoutId::Grid; 2],
            drawn: Box::new(crate::toolkit::drawn::DrawnValues::DEFAULT),
        };
        for request in [refused, duplicate_cards] {
            window.handle(
                WindowInput::Ask {
                    request,
                    focus_return: None,
                },
                &mut host,
            );
            assert!(window.question().is_none());
            assert!(window.questions.is_empty());
            assert!(!host.iter().any(|c| matches!(
                c,
                WindowCommand::OpenQuestion(_) | WindowCommand::RunIntegration(_)
            )));
        }
        window.handle(
            WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            },
            &mut host,
        );
        assert!(window.question().is_some());
        assert!(host.contains(&WindowCommand::OpenQuestion(DialogRequest::ResetLayouts)));
    }

    #[test]
    fn a_refused_page_node_does_not_prevent_the_next_page_opening() {
        use crate::toolkit::component::{NodeKind, Tree, TreeNode};
        struct Pages;
        impl PageOpener for Pages {
            fn open(&self, section: SectionId) -> Result<Box<dyn PreferencesPage>, RowsError> {
                let mut page = TreeNode::new(content().child("page"), NodeKind::Page);
                if section == OPENING_PAGE {
                    page.children
                        .push(TreeNode::new(content().child("stray"), NodeKind::Note));
                }
                let tree = Tree::of(page);
                assert!(tree.root().children.is_empty());
                Ok(Box::new(Spy(Default::default(), tree)))
            }
            fn set_localizer(&self, _: Rc<Localizer>) {}
        }
        let mut window = super::controller().with_pages(Box::new(Pages));
        let mut host = Vec::new();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            window.handle(WindowInput::Open { page: None }, &mut host);
        }));
        assert_eq!(result.is_err(), cfg!(debug_assertions));
        if !cfg!(debug_assertions) {
            assert!(window.page().is_some());
        }
        window.handle(WindowInput::SectionPicked(other_section()), &mut host);
        assert!(host.contains(&WindowCommand::Show(other_section())));
        assert!(window.page().is_some());
    }

    /// A page that counts how often the controller tells it to leave.
    struct Spy(Rc<std::cell::Cell<u32>>, crate::toolkit::component::Tree);

    impl PreferencesPage for Spy {
        fn section(&self) -> SectionId {
            SectionId::Rules
        }
        fn tree(&self) -> &crate::toolkit::component::Tree {
            &self.1
        }
        fn handle_event(&mut self, _: &NodeId, _: Edit) -> Option<Vec<PageEffect>> {
            None
        }
        fn handle_escape(&mut self) -> Vec<PageEffect> {
            Vec::new()
        }
        fn session_changed(&mut self) -> Vec<PageEffect> {
            Vec::new()
        }
        fn leave(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn a_lost_page_leaves_before_its_next_refresh() {
        struct Lost;
        impl PageOpener for Lost {
            fn resolve(&self, _: SectionId) -> SectionId {
                super::OPENING_PAGE
            }
            fn open(&self, section: SectionId) -> Result<Box<dyn PreferencesPage>, RowsError> {
                SpyPages(Default::default()).open(section)
            }
            fn set_localizer(&self, _: Rc<Localizer>) {}
        }
        let (mut window, mut host, left) = spied();
        window.shell.select(SectionId::Rules);
        window.pages = Some(Box::new(Lost));
        window.handle(
            WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            },
            &mut host,
        );
        host.clear();
        window.handle(WindowInput::ModelChanged, &mut host);
        assert_eq!(left.get(), 1);
        assert_eq!(window.shell.shown(), super::OPENING_PAGE);
        assert!(host.contains(&WindowCommand::CloseQuestion));
        assert!(host.contains(&WindowCommand::Focus(window.shell.selected_nav_row())));
        // Rules has no required feature. Losing it cannot signal licence expiry.
        assert!(!host.contains(&WindowCommand::Announce(TextRef::new(
            tessera_i18n::ids::UI_PRO_ENDED
        ))));
        assert!(!host.contains(&WindowCommand::Present));
        host.clear();
        window.handle(
            WindowInput::Open {
                page: Some("rules".into()),
            },
            &mut host,
        );
        assert_eq!(window.shell.shown(), super::OPENING_PAGE);
        assert_eq!(host, [WindowCommand::Present], "that page is there already");
    }

    struct SpyPages(Rc<std::cell::Cell<u32>>);

    impl PageOpener for SpyPages {
        fn open(&self, _: SectionId) -> Result<Box<dyn PreferencesPage>, RowsError> {
            use crate::toolkit::component::{NodeKind, Tree, TreeNode};
            let link = TreeNode::new(content().child("link"), NodeKind::Button)
                .with_opens(other_section());
            Ok(Box::new(Spy(Rc::clone(&self.0), Tree::new(link).unwrap())))
        }
        fn set_localizer(&self, _: Rc<Localizer>) {}
    }

    fn spied() -> (
        WindowController,
        Vec<WindowCommand>,
        Rc<std::cell::Cell<u32>>,
    ) {
        let left = Rc::new(std::cell::Cell::new(0));
        let mut window = super::controller().with_pages(Box::new(SpyPages(Rc::clone(&left))));
        let mut host = Vec::new();
        window.handle(WindowInput::Open { page: None }, &mut host);
        (window, host, left)
    }

    #[test]
    fn the_controller_follows_a_declared_link_without_a_page_handler() {
        let (mut window, mut host, _) = spied();
        host.clear();
        window.handle(
            WindowInput::Edit(content().child("link"), Edit::Press),
            &mut host,
        );
        assert!(host.contains(&WindowCommand::Show(other_section())));
    }

    /// A page that is dropped takes its drafts and what it runs with it.
    #[test]
    fn a_request_for_the_page_on_screen_keeps_that_page() {
        let (mut window, mut host, left) = spied();
        let shown = window.shown().id().to_owned();
        for page in [None, Some(shown)] {
            host.clear();
            window.handle(WindowInput::Open { page }, &mut host);
            assert_eq!(host, [WindowCommand::Present]);
        }
        assert_eq!(left.get(), 0);

        let other = other_section();
        for closed in [false, true] {
            if closed {
                window.handle(WindowInput::Closed, &mut host);
            }
            host.clear();
            let page = Some(other.id().to_owned());
            window.handle(WindowInput::Open { page }, &mut host);
            assert!(
                host.contains(&WindowCommand::Show(other)),
                "closed: {closed}"
            );
        }
    }

    #[test]
    fn a_request_for_the_permissions_page_on_screen_only_raises_it() {
        let mut window = super::controller();
        let mut host = Vec::new();
        window.set_permission_listed(true);
        window.handle(WindowInput::Open { page: None }, &mut host);
        host.clear();
        let page = Some(crate::PERMISSIONS_PAGE.to_owned());
        window.handle(WindowInput::Open { page }, &mut host);
        assert_eq!(host, [WindowCommand::Present]);
    }

    #[test]
    fn navigating_away_tells_the_page_it_is_left() {
        let (mut window, mut host, left) = spied();
        let opened = left.get();
        window.handle(WindowInput::SectionPicked(other_section()), &mut host);
        assert_eq!(
            left.get(),
            opened + 1,
            "the page that was shown leaves once"
        );
    }

    #[test]
    fn a_rebuild_without_in_place_retext_tells_the_page_it_is_left() {
        let (mut window, mut host, left) = spied();
        let before = left.get();
        window.handle(
            WindowInput::LanguageChanged(Rc::new(Localizer::with_locale("de"))),
            &mut host,
        );
        assert_eq!(left.get(), before + 1);
    }

    #[test]
    fn closing_the_window_tells_the_page_it_is_left_once() {
        let (mut window, mut host, left) = spied();
        let before = left.get();
        window.handle(WindowInput::Closed, &mut host);
        assert_eq!(left.get(), before + 1);
        window.handle(WindowInput::Closed, &mut host);
        assert_eq!(left.get(), before + 1, "no page is left to tell");
    }

    #[test]
    fn the_header_tiling_switch_submits_the_change_whatever_page_is_shown() {
        let (mut window, mut host) = opened_on(SectionId::About);
        let switch = NodeId::root(Surface::Preferences)
            .child("window")
            .child("header")
            .keyed("row", crate::preferences::edit::ControlId::Tiling.id());
        window.handle(WindowInput::Edit(switch, Edit::Toggle(true)), &mut host);
        assert_eq!(
            host.first(),
            Some(&WindowCommand::Submit(PreferencesChange::SetTilingEnabled(
                true
            )))
        );
    }

    fn about_button(action: crate::preferences::pages::about::Action) -> NodeId {
        let page = content().keyed("page", SectionId::About.id());
        let mut window = controller();
        let mut host = Vec::new();
        window.handle(
            WindowInput::Open {
                page: Some(SectionId::About.id().to_owned()),
            },
            &mut host,
        );
        window
            .page()
            .expect("about")
            .tree()
            .nodes()
            .find(|node| {
                crate::preferences::pages::about::action_of(&page, &node.id) == Some(action)
            })
            .expect("the button")
            .id
            .clone()
    }

    #[test]
    fn refresh_and_report_copy_tell_their_outcome() {
        use crate::preferences::pages::about::Action;
        let (mut window, mut host) = opened_on(SectionId::About);
        window.handle(
            WindowInput::Edit(about_button(Action::Refresh), Edit::Press),
            &mut host,
        );
        assert!(host.contains(&WindowCommand::Submit(
            PreferencesChange::ReloadConfiguration
        )));
        assert!(!host.iter().any(|c| matches!(c, WindowCommand::Announce(_))));
        window.handle(
            WindowInput::ChangeAnswered(PreferencesChange::ReloadConfiguration, Ok(())),
            &mut host,
        );
        assert_eq!(
            host.iter()
                .filter(|c| matches!(c, WindowCommand::Announce(_)))
                .count(),
            1
        );
        let shows = |window: &WindowController, text: TextRef, level| {
            window
                .page()
                .unwrap()
                .tree()
                .nodes()
                .any(|node| node.text.as_ref() == Some(&text) && node.level == level)
        };
        assert!(shows(
            &window,
            TextRef::new(tessera_i18n::ids::UI_DEBUG_SNAPSHOT_MISSING),
            Level::Failure
        ));
        host.clear();
        window.handle(
            WindowInput::Edit(about_button(Action::CopyReport), Edit::Press),
            &mut host,
        );
        assert_eq!(host, vec![WindowCommand::About(Action::CopyReport)]);
        host.clear();
        window.handle(WindowInput::Copied(Ok(())), &mut host);
        assert!(
            host.contains(&WindowCommand::Announce(TextRef::new(
                tessera_i18n::ids::UI_DEBUG_COPY_CONFIRMED
            ))),
            "{host:?}"
        );
        let copied = TextRef::new(tessera_i18n::ids::UI_DEBUG_COPY_CONFIRMED);
        assert!(shows(&window, copied.clone(), Level::Success));
        window.handle(
            WindowInput::Edit(about_button(Action::CopyReport), Edit::Press),
            &mut host,
        );
        window.handle(
            WindowInput::Copied(Err("clipboard unavailable".into())),
            &mut host,
        );
        let shows_failure = |window: &WindowController| {
            window.page().unwrap().tree().nodes().any(|node| {
            node.level == Level::Failure && matches!(&node.state, crate::toolkit::component::NodeState::Text(reason) if reason == "clipboard unavailable")
        })
        };
        assert!(shows_failure(&window));
        assert!(!shows(&window, copied, Level::Success));
        window.handle(WindowInput::Closed, &mut host);
        window.handle(
            WindowInput::Open {
                page: Some(SectionId::About.id().into()),
            },
            &mut host,
        );
        assert!(!shows_failure(&window));
    }

    #[test]
    fn about_license_open_refusal_is_cleared_by_success() {
        use crate::preferences::pages::about::Action;

        let (mut window, mut host) = opened_on(SectionId::About);
        window.handle(
            WindowInput::SearchHit {
                section: SectionId::About,
                anchor: "about.license-view".into(),
            },
            &mut host,
        );
        let request = |action, window: &mut WindowController, host: &mut Vec<WindowCommand>| {
            host.clear();
            window.handle(WindowInput::Edit(about_button(action), Edit::Press), host);
            let [WindowCommand::OpenPageTarget(id, target)] = host.as_slice() else {
                panic!("license request did not ask for an outcome: {host:?}");
            };
            let expected = match action {
                Action::ViewLicense => OpenTarget::Url("https://tesseratiling.app/license/".into()),
                Action::ThirdPartyLicenses => OpenTarget::ThirdPartyLicenses,
                _ => unreachable!(),
            };
            assert_eq!(target, &expected);
            *id
        };
        let refusal = |window: &WindowController| {
            window.page().unwrap().tree().nodes().any(|node| {
                node.id.to_string().ends_with("/license/body/open-failure")
                    && node.level == Level::Failure
                    && node.text.as_ref().is_some_and(|text| {
                        text.resolve(&window.localizer).contains("launcher refused")
                    })
            })
        };
        for action in [Action::ViewLicense, Action::ThirdPartyLicenses] {
            let first = request(action, &mut window, &mut host);
            window.handle(
                WindowInput::PageTargetOpened(
                    first,
                    Err(OpenError::Io(std::io::Error::other("launcher refused"))),
                ),
                &mut host,
            );
            assert!(refusal(&window));
            let retry = request(action, &mut window, &mut host);
            window.handle(WindowInput::PageTargetOpened(retry, Ok(())), &mut host);
            assert!(!refusal(&window));
        }
    }

    #[test]
    fn an_areas_move_expires_undo_without_reversing_the_move() {
        use crate::preferences::{OpenWindowRow, OpenWindows, WindowPlacement, WorkspaceLayoutRow};
        use tessera_core::layout::WindowId;

        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.general.follow_space_thrown_windows = false;
        model.workspace_layout_rows = [0, 1]
            .map(|workspace| WorkspaceLayoutRow {
                workspace,
                name: workspace.to_string(),
                layout: model.selected_layout,
            })
            .to_vec();
        let id = WindowId::new(10);
        let record = OpenWindowRow {
            identity: Default::default(),
            app_name: None,
            size: None,
            app: "Firefox".into(),
            instance: String::new(),
            title: None,
            placement: Some(WindowPlacement::new(id, 0)),
            workspace: Some(0),
        };
        let other_id = WindowId::new(11);
        let other = OpenWindowRow {
            placement: Some(WindowPlacement::new(other_id, 0)),
            ..record.clone()
        };
        let parent = content();
        let window = NodeId::root(Surface::Preferences).child("window");
        let changes = Rc::new(RefCell::new(Vec::new()));
        let sent = Rc::clone(&changes);
        let session = WindowSession::new(
            Rc::clone(&localizer),
            Rc::new(move |change| {
                sent.borrow_mut().push(change);
                Ok(())
            }),
            Rc::new(move || model.clone()),
            NoticesState::new(window.clone(), parent.clone(), true, false),
        )
        .with_open_windows(Rc::new(move || {
            OpenWindows::Listed(vec![record.clone(), other.clone()])
        }));
        let mut driver =
            WindowController::sharing(session.shared_notices(), SessionTerms::default(), localizer)
                .with_pages(Box::new(PageSet::<UnitProfile>::new(
                    session, window, parent,
                )));
        let mut host = Vec::new();
        driver.handle(
            WindowInput::Open {
                page: Some(SectionId::Session.id().into()),
            },
            &mut host,
        );
        let page = driver.page().unwrap().tree().root().id.clone();
        let move_to_area =
            |driver: &mut WindowController, host: &mut Vec<WindowCommand>, id: &str| {
                let move_control = page
                    .child("windows")
                    .keyed("row", id)
                    .child("controls")
                    .child("move");
                let tree = driver.page().unwrap().tree();
                let destination = tree
                    .get(&move_control)
                    .unwrap()
                    .options
                    .iter()
                    .position(|option| option.key == "1")
                    .unwrap();
                host.clear();
                driver.handle(
                    WindowInput::Edit(move_control, Edit::Choice(destination)),
                    host,
                );
                let change = host
                    .iter()
                    .find_map(|command| match command {
                        WindowCommand::Submit(change) => Some(change.clone()),
                        _ => None,
                    })
                    .expect("move submitted");
                changes.borrow_mut().push(change.clone());
                driver.handle(WindowInput::ChangeAnswered(change, Ok(())), host);
            };
        move_to_area(&mut driver, &mut host, "10");
        let undo = page.keyed("toast", "moved").child("action");
        let offers_undo =
            |driver: &WindowController| driver.page().unwrap().tree().get(&undo).is_some();
        assert!(offers_undo(&driver));
        let armed = |host: &[WindowCommand]| {
            host.iter()
                .rev()
                .find_map(|command| match command {
                    WindowCommand::ArmTimer(id, after) => Some((*id, *after)),
                    _ => None,
                })
                .expect("a move notice must arm its expiry timer")
        };
        let (timer, duration) = armed(&host);
        let toast = driver.page_toast_id().unwrap();
        driver.handle(WindowInput::PageToastHeld { toast, held: true }, &mut host);
        driver.handle(WindowInput::Timer(timer), &mut host);
        assert!(
            offers_undo(&driver),
            "the old timer cannot expire held Undo"
        );

        host.clear();
        driver.handle(WindowInput::PageToastHeld { toast, held: false }, &mut host);
        let (resumed, after) = armed(&host);
        assert_ne!(resumed, timer);
        assert_eq!(after, duration);
        driver.handle(WindowInput::Timer(timer), &mut host);
        assert!(offers_undo(&driver));
        move_to_area(&mut driver, &mut host, "11");
        let (replacement, _) = armed(&host);
        assert_ne!(driver.page_toast_id(), Some(toast));
        driver.handle(WindowInput::PageToastHeld { toast, held: true }, &mut host);
        driver.handle(WindowInput::Timer(resumed), &mut host);
        assert!(
            offers_undo(&driver),
            "an expired timer cannot hide its successor"
        );
        driver.handle(WindowInput::Timer(replacement), &mut host);
        assert!(
            !offers_undo(&driver),
            "a stale hold cannot keep its successor alive"
        );
        assert_eq!(
            *changes.borrow(),
            [
                PreferencesChange::MoveWindowToArea {
                    window: id,
                    area: 1
                },
                PreferencesChange::MoveWindowToArea {
                    window: other_id,
                    area: 1
                },
            ]
        );
    }

    #[test]
    fn a_reopened_window_keeps_the_width_and_the_permissions_row_the_host_posted() {
        let mut window = controller();
        let mut host = Vec::new();
        window.handle(WindowInput::Open { page: None }, &mut host);
        window.handle(WindowInput::Escape, &mut host);
        window.handle(WindowInput::Width(2000), &mut host);
        window.set_permission_listed(true);
        window.handle(WindowInput::Open { page: None }, &mut host);
        assert!(!window.shell().narrow());
        assert!(window.shell().permission_row().is_some());
        assert_eq!(window.shown(), OPENING_PAGE);
    }
}

#[test]
fn setting_values_round_trip_every_control() {
    use crate::preferences::PreferencesModel;
    let m = PreferencesModel::new(&Localizer::with_locale("en"));
    for &control in ControlId::ALL {
        if let Some(change) = values::control_value(control, &m) {
            let keys = values::settings_of(&change, &m);
            assert!(!keys.is_empty(), "{control:?}");
            assert_eq!(keys[0].value_of(&m), Some(change));
        }
    }
}
#[test]
fn restore_page_lists_only_changed_values() {
    let mut m = crate::preferences::PreferencesModel::new(&Localizer::with_locale("en"));
    let section = SectionId::Layouts;
    assert!(restore::changes(section, &[], &m).is_empty());
    m.main_pane_ratio_percent = 77;
    assert_eq!(restore::changes(section, &[], &m).len(), 1);
}
