// SPDX-License-Identifier: GPL-3.0-or-later
//! The pick as the session sees it: the state machine, the outcome the editors
//! receive and the refusals it words in the session language.

use std::sync::atomic::Ordering;

use tessera_app::wiring::{Input, PickState, Reply};
use tessera_backend::{BackendEvent, WindowDebugInfo, WindowId, WindowMetadata};
use tessera_ui::preferences::ClickPickOutcome;

use crate::window_pick::common;
use crate::window_pick::fake::{
    UNREADABLE_WINDOW, deliver, open_denying_session_in, open_picking_session,
    open_picking_session_in, picking_session,
};

use super::mousepad_row;
#[test]
fn picking_moves_through_idle_picking_and_picked() {
    let (mut session, shared, _dir) = picking_session();
    assert_eq!(session.pick_state(), PickState::Idle);
    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickEnded(ClickPickOutcome::Cancelled)),
        "nothing to take while idle: no editor keeps waiting"
    );

    session
        .handle(Input::BeginPick)
        .result
        .expect("the facet starts the pick");
    assert_eq!(session.pick_state(), PickState::Picking);
    assert_eq!(common::count(&shared.take(), "pick:begin"), 1);

    // An ordinary tick does not end the pick.
    session.handle(Input::Tick).result.unwrap();
    assert_eq!(session.pick_state(), PickState::Picking);
    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickRunning),
        "still waiting for the click"
    );

    let window = WindowId::new(2);
    deliver(&mut session, &shared, BackendEvent::WindowPicked { window });
    assert_eq!(session.pick_state(), PickState::Picked(window));

    // The result is handed out once, and the session is idle again.
    // The picked window is handed out once; this one names no application.
    let taken = session.handle(Input::TakePick).result;
    assert!(
        matches!(taken, Ok(Reply::PickEnded(ClickPickOutcome::Failed(_)))),
        "{taken:?}"
    );
    assert_eq!(session.pick_state(), PickState::Idle);
    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickEnded(ClickPickOutcome::Cancelled))
    );

    // A late event after the pick ended does not start a new one.
    deliver(&mut session, &shared, BackendEvent::WindowPicked { window });
    assert_eq!(session.pick_state(), PickState::Idle);
}

#[test]
fn escape_cancels_and_returns_to_idle() {
    let (mut session, shared, _dir) = picking_session();
    session
        .handle(Input::BeginPick)
        .result
        .expect("the facet starts the pick");

    // Escape (or the deadline) makes the backend report a cancelled pick.
    deliver(&mut session, &shared, BackendEvent::PickCancelled);
    assert_eq!(session.pick_state(), PickState::Cancelled);

    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickEnded(ClickPickOutcome::Cancelled))
    );
    assert_eq!(session.pick_state(), PickState::Idle);

    // A cancel the session asks for goes to the facet; the state moves when
    // the backend reports it, like Escape.
    session
        .handle(Input::BeginPick)
        .result
        .expect("a new pick starts");
    session
        .handle(Input::CancelPick)
        .result
        .expect("the facet cancels the pick");
    assert_eq!(common::count(&shared.take(), "pick:cancel"), 1);
    assert_eq!(session.pick_state(), PickState::Picking);
    deliver(&mut session, &shared, BackendEvent::PickCancelled);
    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickEnded(ClickPickOutcome::Cancelled))
    );
    assert_eq!(session.pick_state(), PickState::Idle);
}

/// A pick the backend has no picker facet for is an unsupported operation: the
/// session stays idle and asks the backend nothing.
#[test]
fn without_the_facet_a_pick_is_refused_and_the_session_stays_idle() {
    let mut fx = common::fixture(common::CONFIG);

    let error = fx
        .session
        .handle(Input::BeginPick)
        .result
        .expect_err("a backend without the picker cannot start a pick");

    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::BACKEND_UNSUPPORTED
    );
    assert_eq!(fx.session.pick_state(), PickState::Idle);
    assert_eq!(common::count(&fx.shared.take(), "pick:"), 0);
}

#[test]
fn a_permission_gated_absent_picker_reports_permission_required() {
    use std::sync::Arc;
    use tessera_backend::{
        BackendError, BackendFactory, BackendOperation, Probe, SessionDriver, UnsupportedReason,
    };

    struct PermissionGated;
    impl BackendFactory for PermissionGated {
        fn id(&self) -> tessera_backend::BackendSlug {
            tessera_backend::BackendSlug::new("xfwm4")
        }

        fn probe(&self) -> Probe {
            Probe::available(common::FULL_X11_OPERATIONS).with_unavailable_reasons([(
                BackendOperation::WindowPick,
                UnsupportedReason::PermissionRequired,
            )])
        }

        fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
            common::Factory(Arc::new(common::Shared::default())).open(probe)
        }
    }

    let shared = Arc::new(common::Shared::default());
    static FACTORY: PermissionGated = PermissionGated;
    let mut fixture = common::load_fixture_in(
        tempfile::tempdir().unwrap(),
        common::CONFIG,
        None,
        shared,
        &FACTORY,
        "en",
    );
    let error = fixture.session.handle(Input::BeginPick).result.unwrap_err();
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::OPERATION_PERMISSION_REQUIRED
    );
    assert!(error.needs_permission());
    assert_eq!(fixture.session.pick_state(), PickState::Idle);
}

#[test]
fn a_picked_window_names_its_application_to_the_editors() {
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::{ClickPickOutcome, OpenWindowRow};

    let (session, shared, _dir) = picking_session();
    let localizer = Localizer::with_locale("en");
    let metadata = |title: &str, instance: &str, class: &str| WindowMetadata {
        title: title.into(),
        instance: instance.into(),
        class: class.into(),
        ..WindowMetadata::default()
    };
    {
        let mut known = shared.metadata.lock().unwrap();
        known.insert(
            WindowId::new(1),
            metadata("notes.txt", "mousepad", "Mousepad"),
        );
        known.insert(WindowId::new(2), metadata("", "xterm", ""));
        known.insert(WindowId::new(3), metadata("Mystery", "", ""));
    }

    assert_eq!(
        session.click_pick_outcome(PickState::Picked(WindowId::new(1)), &localizer),
        ClickPickOutcome::Picked(Box::new(mousepad_row(
            None,
            Some((500, 800)),
            Some("notes.txt"),
        )))
    );
    // Without a class the instance is the id, as in the open-window list.
    assert_eq!(
        session.click_pick_outcome(PickState::Picked(WindowId::new(2)), &localizer),
        ClickPickOutcome::Picked(Box::new(OpenWindowRow {
            app_name: None,
            identity: tessera_core::ApplicationIdentity::default(),
            size: Some((500, 800)),
            app: "xterm".into(),
            instance: "xterm".into(),
            title: None,
            placement: None,
            workspace: None,
        }))
    );
    // A window that names no application cannot fill the field.
    for unnamed in [3, 99] {
        assert_eq!(
            session.click_pick_outcome(PickState::Picked(WindowId::new(unnamed)), &localizer),
            ClickPickOutcome::Failed(localizer.text("ui-click-pick-unnamed"))
        );
    }
    assert_eq!(
        session.click_pick_outcome(PickState::Cancelled, &localizer),
        ClickPickOutcome::Cancelled
    );
}

/// A click on one of Tessera's own windows (the Preferences window the pick
/// started from, say) names no rule target: it ends like a click on no
/// window. The window is Tessera's when its `_NET_WM_PID` is this process.
#[test]
fn a_click_on_a_tessera_window_picks_nothing() {
    use tessera_core::geometry::Rect;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::ClickPickOutcome;

    let (session, shared, _refuse, inspected, _dir) = open_picking_session();
    let localizer = Localizer::with_locale("en");
    let window = |id: u64, class: &str, pid: Option<u32>| WindowDebugInfo {
        id,
        title: String::new(),
        app_name: class.to_owned(),
        application_instance: class.to_lowercase(),
        frame: Rect::new(0, 0, 800, 600).unwrap(),
        frame_extents: None,
        is_managed: true,
        unmanaged_reason: None,
        placement: tessera_core::rules::WindowPlacementClass::Tiled,
        fullscreen: tessera_core::observed::Observed::Unknown(
            tessera_core::observed::Unobserved::Unread,
        ),
        pid,
    };
    *inspected.lock().unwrap() = vec![
        window(5, "tessera", Some(std::process::id())),
        window(6, "Mousepad", Some(std::process::id().wrapping_add(1))),
    ];
    for (id, class) in [(5, "tessera"), (6, "Mousepad")] {
        shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            WindowMetadata {
                instance: class.to_lowercase(),
                class: class.to_owned(),
                ..WindowMetadata::default()
            },
        );
    }

    assert_eq!(
        session.click_pick_outcome(PickState::Picked(WindowId::new(5)), &localizer),
        ClickPickOutcome::Cancelled,
        "the Preferences window is not a rule target"
    );
    assert_eq!(
        session.click_pick_outcome(PickState::Picked(WindowId::new(6)), &localizer),
        ClickPickOutcome::Picked(Box::new(mousepad_row(None, None, None))),
        "another process's window is picked"
    );
}

/// A picked window whose metadata cannot be read ends the pick with a reason
/// in the session's language, not the backend's English error text.
#[test]
fn a_failed_metadata_read_is_worded_in_the_session_language() {
    use tessera_app::wiring::{Input, Reply};
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::ClickPickOutcome;

    let (mut session, shared, _refuse, _inspected, _dir) = open_picking_session_in("pt-BR");
    assert_eq!(session.handle(Input::BeginPick).result, Ok(Reply::Applied));
    deliver(
        &mut session,
        &shared,
        BackendEvent::WindowPicked {
            window: UNREADABLE_WINDOW,
        },
    );

    let expected = Localizer::with_locale("pt-BR").text_with(
        "ui-window-list-error-protocol",
        &tessera_i18n::fluent_args!["operation" => "window_inspect", "detail" => "BadWindow"],
    );
    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickEnded(ClickPickOutcome::Failed(expected)))
    );
}

/// A pick the backend refuses to start is explained in the session's
/// language too; the editor shows that text beside the button.
#[test]
fn a_refused_pick_is_worded_in_the_session_language() {
    use tessera_app::wiring::Input;
    use tessera_i18n::Localizer;

    let (mut session, _shared, refuse, _inspected, _dir) = open_picking_session_in("pt-BR");
    refuse.store(true, Ordering::SeqCst);
    let portuguese = Localizer::with_locale("pt-BR");

    let refused = session
        .handle(Input::BeginPick)
        .result
        .expect_err("the backend refused the pick")
        .render(&portuguese);

    let reason = portuguese.text_with(
        "ui-window-list-error-protocol",
        &tessera_i18n::fluent_args!["operation" => "window_pick", "detail" => "AlreadyGrabbed"],
    );
    assert!(refused.contains(&reason), "{refused}");
    assert!(
        !refused.contains("X11 request"),
        "no English backend text: {refused}"
    );
}

/// A pick that waits on the Accessibility permission says so: the refusal
/// carries the permission context, and the editor's text names Accessibility.
#[test]
fn a_pick_refused_for_permission_names_accessibility() {
    use tessera_app::wiring::Input;
    use tessera_i18n::Localizer;

    let (mut session, _shared, _refuse, deny, _inspected, _dir) = open_denying_session_in("en");
    deny.store(true, Ordering::SeqCst);

    let handled = session.handle(Input::BeginPick);
    assert!(
        handled
            .feedback
            .iter()
            .any(|line| line.text.contains("Accessibility")),
        "feedback names Accessibility: {:?}",
        handled.feedback
    );
    let error = handled.result.expect_err("the permission is missing");
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::OPERATION_PERMISSION_REQUIRED
    );

    assert!(error.needs_permission());
    let notice = error
        .permission_notice(&Localizer::with_locale("en"))
        .expect("a permission notice");
    assert!(notice.contains("Accessibility"), "{notice}");
}

/// Closing the Preferences window, or leaving the editor that started a pick,
/// sends `Input::CancelPick`: during an armed pick it reaches
/// `PickerFacet::cancel_pick` once, and the state moves when the backend
/// reports the cancellation.
#[test]
fn a_close_during_an_armed_pick_cancels_it_once() {
    use tessera_app::wiring::{Input, Reply};

    let (mut session, shared, _dir) = picking_session();
    assert_eq!(session.handle(Input::BeginPick).result, Ok(Reply::Applied));
    shared.take();

    let closed = session.handle(Input::CancelPick);

    assert_eq!(closed.result, Ok(Reply::Applied));
    let requests = shared.take();
    assert_eq!(common::count(&requests, "pick:cancel"), 1, "{requests:?}");
    assert_eq!(
        common::count(&requests, "pick:"),
        1,
        "nothing else: {requests:?}"
    );
    deliver(&mut session, &shared, BackendEvent::PickCancelled);
    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickEnded(
            tessera_ui::preferences::ClickPickOutcome::Cancelled
        ))
    );
}

/// A close with no pick armed asks the backend nothing.
#[test]
fn a_close_with_no_pick_armed_cancels_nothing() {
    use tessera_app::wiring::{Input, Reply};

    let (mut session, shared, _dir) = picking_session();

    assert_eq!(session.handle(Input::CancelPick).result, Ok(Reply::Applied));
    assert_eq!(common::count(&shared.take(), "pick:"), 0);
    assert_eq!(session.pick_state(), PickState::Idle);
}
