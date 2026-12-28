// SPDX-License-Identifier: GPL-3.0-or-later
//! The session's single entry point: every input from outside
//! the session is an [`Input`], and [`App::handle`] is the only door.
//!
//! A recorded sequence of inputs replays to the same session, and no input is
//! swallowed: each one comes back applied, with an effect, or refused with an
//! error.

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

use std::time::Duration;

use tessera_app::message_ids;
use tessera_app::wiring::{Announcement, Handled, Input, PickState, Reply};
use tessera_backend::facets::ShortcutAction;
use tessera_backend::{BackendEvent, GeometryStatus, WindowId};
use tessera_core::Command;
use tessera_core::layout::LayoutId;
use tessera_core::timing::POLL_INTERVAL;
use tessera_ui::preferences::ClickPickOutcome;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::tray::TrayAction;
use tessera_ui::{PreferencesChange, ScopeChoice};

/// One recorded input: how long after the previous one it arrived, and the
/// backend events pending when it did.
type Recorded = (Duration, Vec<BackendEvent>, Input);

/// A session's life from the controller start to its shutdown, touching every
/// input origin. Time is part of the recording: one tick comes a minute
/// after the previous input, so the frames still awaited are overdue and
/// sent again.
fn recording() -> Vec<Recorded> {
    vec![
        (POLL_INTERVAL, Vec::new(), Input::Start),
        (
            POLL_INTERVAL,
            vec![BackendEvent::WindowFrameChanged {
                window: WindowId::new(2),
                frame: rect(40, 40, 300, 200),
            }],
            Input::Tick,
        ),
        (
            POLL_INTERVAL,
            vec![BackendEvent::ShortcutTriggered(ShortcutAction::ToggleFloat)],
            Input::Tick,
        ),
        (
            POLL_INTERVAL,
            Vec::new(),
            Input::Action("toggle-float".into()),
        ),
        (
            POLL_INTERVAL,
            Vec::new(),
            Input::Preferences(PreferencesChange::SelectLayout(LayoutId::Wide)),
        ),
        (
            POLL_INTERVAL,
            Vec::new(),
            Input::Tray(TrayAction::ResetLayouts),
        ),
        (Duration::from_secs(60), Vec::new(), Input::Tick),
        (POLL_INTERVAL, Vec::new(), Input::Language("pt-BR".into())),
        (POLL_INTERVAL, Vec::new(), Input::Reload),
        (
            POLL_INTERVAL,
            vec![BackendEvent::ActiveWindowChanged(Some(WindowId::new(2)))],
            Input::Tick,
        ),
        (
            POLL_INTERVAL,
            Vec::new(),
            Input::Tray(TrayAction::ToggleTiling),
        ),
        (POLL_INTERVAL, Vec::new(), Input::Shutdown),
    ]
}

/// What one input left behind: the answer, and what the backend was asked.
type Step = (Handled, Vec<String>);

/// Replays `recording` on a session that reads only `clock`, which the
/// recording moves: no step depends on the wall time.
fn replay(fx: &mut Fixture, clock: &ManualClock, recording: &[Recorded]) -> Vec<Step> {
    recording
        .iter()
        .map(|(after, events, input)| {
            clock.advance(*after);
            fx.shared.events.lock().unwrap().extend(events.clone());
            let handled = fx.session.handle(input.clone());
            (handled, fx.shared.take())
        })
        .collect()
}

#[test]
fn a_recorded_input_sequence_replays_to_the_same_state() {
    let recording = recording();
    let mut first = fixture_off_plan(CONFIG);
    let first_clock = first.manual_clock();
    let mut second = fixture_off_plan(CONFIG);
    let second_clock = second.manual_clock();

    let first_steps = replay(&mut first, &first_clock, &recording);
    let second_steps = replay(&mut second, &second_clock, &recording);

    for (index, ((input, first), second)) in recording
        .iter()
        .map(|(_, _, input)| input)
        .zip(&first_steps)
        .zip(&second_steps)
        .enumerate()
    {
        assert_eq!(first, second, "step {index} ({input:?}) diverged");
    }
    assert_eq!(first.session.state(), second.session.state());
    assert!(
        first_steps.iter().any(|(_, requests)| !requests.is_empty()),
        "the recording reaches the backend, so equal effects are not vacuous"
    );
}

/// What a case expects of the input it hands the session.
enum Expect {
    /// Applied: the answer the caller gets, and the effect the session or the
    /// backend must show.
    Applied(fn(&Reply) -> bool, fn(&Fixture, &[String]) -> bool),
    /// Refused with this message id.
    Refused(tessera_i18n::Message),
}

struct Case {
    name: &'static str,
    prepare: fn(&mut Fixture),
    input: Input,
    expect: Expect,
}

fn no_preparation(_: &mut Fixture) {}

/// Every variant of [`Input`], so a new one cannot skip the table below: this
/// `match` stops compiling until it is listed.
fn variant(input: &Input) -> &'static str {
    match input {
        Input::Tick => "tick",
        Input::Start => "start",
        Input::Action(_) => "action",
        Input::Command(_) => "command",
        Input::Preferences(_) => "preferences",
        Input::Tray(_) => "tray",
        Input::Shutdown => "shutdown",
        Input::Reload => "reload",
        Input::Language(_) => "language",
        Input::BeginPick => "begin-pick",
        Input::TakePick => "take-pick",
        Input::CancelPick => "cancel-pick",
    }
}

const VARIANTS: [&str; 12] = [
    "tick",
    "start",
    "action",
    "command",
    "preferences",
    "tray",
    "shutdown",
    "reload",
    "language",
    "begin-pick",
    "take-pick",
    "cancel-pick",
];

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "a tick applies the backend events, shortcuts included",
            prepare: |fx| {
                fx.shared
                    .events
                    .lock()
                    .unwrap()
                    .push(BackendEvent::ShortcutTriggered(
                        ShortcutAction::ToggleTiling,
                    ));
            },
            input: Input::Tick,
            expect: Expect::Applied(
                |reply| {
                    matches!(
                        reply,
                        Reply::Ticked {
                            inventory_failure: None
                        }
                    )
                },
                |fx, _| !fx.session.state().policy.tiling_enabled,
            ),
        },
        Case {
            name: "a tick that lost the inventory says so",
            prepare: |fx| *fx.shared.faults.fail_snapshot.lock().unwrap() = true,
            input: Input::Tick,
            expect: Expect::Applied(
                |reply| {
                    matches!(
                        reply,
                        Reply::Ticked {
                            inventory_failure: Some(error),
                        } if error.message_id() == message_ids::BACKEND_RUNTIME
                    )
                },
                |_, _| true,
            ),
        },
        Case {
            name: "the start identifies the built-in display",
            prepare: |fx| *fx.shared.builtin_output.lock().unwrap() = Some(SCREEN_B),
            input: Input::Start,
            expect: Expect::Applied(
                |reply| matches!(reply, Reply::Started { shortcuts: Ok(_) }),
                |fx, _| fx.session.state().outputs.iter().any(|o| o.builtin),
            ),
        },
        Case {
            name: "the start reports a lost connection",
            prepare: |fx| {
                // The frames the load requested are overdue, so the first
                // layout pass sends them again, over a lost connection.
                fx.manual_clock()
                    .advance(std::time::Duration::from_secs(60));
                *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;
            },
            input: Input::Start,
            expect: Expect::Refused(message_ids::OPERATION_REQUEST_FAILED),
        },
        Case {
            name: "an action runs its command",
            prepare: no_preparation,
            input: Input::Action("toggle-tiling".into()),
            expect: Expect::Applied(
                |reply| *reply == Reply::Applied,
                |fx, _| !fx.session.state().policy.tiling_enabled,
            ),
        },
        Case {
            name: "an unknown action is refused",
            prepare: no_preparation,
            input: Input::Action("no-such-action".into()),
            expect: Expect::Refused(message_ids::USAGE),
        },
        Case {
            name: "a command runs through the reducer",
            prepare: no_preparation,
            input: Input::Command(Command::ToggleTiling),
            expect: Expect::Applied(
                |reply| *reply == Reply::Applied,
                |fx, _| !fx.session.state().policy.tiling_enabled,
            ),
        },
        Case {
            name: "a command the session cannot carry out is refused",
            prepare: no_preparation,
            input: Input::Command(Command::FocusWindow(WindowId::new(0xdead))),
            expect: Expect::Refused(tessera_i18n::ids::ERROR_APP_COMMAND_NO_WINDOW),
        },
        Case {
            name: "a preferences change is announced",
            prepare: no_preparation,
            input: Input::Preferences(PreferencesChange::SelectLayout(LayoutId::Wide)),
            expect: Expect::Applied(
                |reply| *reply == Reply::Announce(Announcement::Layout(LayoutId::Wide)),
                |fx, _| fx.session.state().effective(None).layout() == LayoutId::Wide,
            ),
        },
        Case {
            name: "a preferences change for a missing output is refused",
            prepare: no_preparation,
            input: Input::Preferences(PreferencesChange::SelectScope(ScopeChoice::Output(
                "NONEXISTENT_SCREEN".into(),
            ))),
            expect: Expect::Refused(message_ids::PREFERENCES_CHANGE),
        },
        Case {
            name: "the tray toggles tiling",
            prepare: no_preparation,
            input: Input::Tray(TrayAction::ToggleTiling),
            expect: Expect::Applied(
                |reply| *reply == Reply::Applied,
                |fx, _| !fx.session.state().policy.tiling_enabled,
            ),
        },
        Case {
            name: "the tray asks the caller to open the preferences",
            prepare: no_preparation,
            input: Input::Tray(TrayAction::OpenPreferences),
            expect: Expect::Applied(
                |reply| *reply == Reply::OpenPage(SectionId::Session),
                |_, _| true,
            ),
        },
        Case {
            name: "the tray asks the caller to quit",
            prepare: no_preparation,
            input: Input::Tray(TrayAction::Quit),
            expect: Expect::Applied(|reply| *reply == Reply::Quit, |_, _| true),
        },
        Case {
            name: "the shutdown releases the shortcuts and restores the windows",
            prepare: |fx| {
                fx.session.handle(Input::Start).result.unwrap();
            },
            input: Input::Shutdown,
            expect: Expect::Applied(
                |reply| *reply == Reply::Applied,
                |_, requests| count(requests, "shortcuts:unregister") == 1,
            ),
        },
        Case {
            name: "a shutdown that cannot release the shortcuts says so",
            prepare: |fx| {
                fx.session.handle(Input::Start).result.unwrap();
                *fx.shared.faults.fail_shortcut_unregister.lock().unwrap() = true;
            },
            input: Input::Shutdown,
            expect: Expect::Refused(message_ids::OPERATION_REQUEST_FAILED),
        },
        Case {
            name: "a reload reads the file again",
            prepare: |fx| std::fs::write(&fx.config, "layouts:\n  - wide\n").unwrap(),
            input: Input::Reload,
            expect: Expect::Applied(
                |reply| matches!(reply, Reply::Reloaded(_)),
                |fx, _| fx.session.config().layouts == [LayoutId::Wide],
            ),
        },
        Case {
            name: "a reload of a broken file is refused",
            prepare: |fx| std::fs::write(&fx.config, "layouts: [\n").unwrap(),
            input: Input::Reload,
            expect: Expect::Refused(
                tessera_config::ConfigError::Parse {
                    line: None,
                    path: Default::default(),
                    message: String::new(),
                }
                .message_id(),
            ),
        },
        Case {
            name: "a language switch changes the session language",
            prepare: no_preparation,
            input: Input::Language("pt-BR".into()),
            expect: Expect::Applied(
                |reply| *reply == Reply::Applied,
                |fx, _| fx.session.localizer().locale() == "pt-BR",
            ),
        },
        Case {
            name: "a pick by click without a picker facet is refused",
            prepare: no_preparation,
            input: Input::BeginPick,
            expect: Expect::Refused(message_ids::BACKEND_UNSUPPORTED),
        },
        Case {
            name: "a pick check with no pick running ends the wait",
            prepare: no_preparation,
            input: Input::TakePick,
            expect: Expect::Applied(
                |reply| *reply == Reply::PickEnded(ClickPickOutcome::Cancelled),
                |fx, _| fx.session.pick_state() == PickState::Idle,
            ),
        },
        Case {
            name: "a pick cancel with no pick armed asks the backend nothing",
            prepare: no_preparation,
            input: Input::CancelPick,
            expect: Expect::Applied(
                |reply| *reply == Reply::Applied,
                |fx, requests| {
                    fx.session.pick_state() == PickState::Idle
                        && requests.iter().all(|request| !request.starts_with("pick:"))
                },
            ),
        },
    ]
}

#[test]
fn handle_rejects_nothing_silently() {
    let cases = cases();
    for name in VARIANTS {
        assert!(
            cases.iter().any(|case| variant(&case.input) == name),
            "no case covers Input::{name}"
        );
    }

    for case in cases {
        let mut fx = fixture_off_plan(CONFIG);
        (case.prepare)(&mut fx);
        let handled = fx.session.handle(case.input);
        let requests = fx.shared.take();
        match (handled.result, case.expect) {
            (Ok(reply), Expect::Applied(answer, effect)) => {
                assert!(answer(&reply), "{}: unexpected answer {reply:?}", case.name);
                assert!(effect(&fx, &requests), "{}: no effect", case.name);
            }
            (Err(error), Expect::Refused(message_id)) => {
                assert_eq!(error.message_id(), message_id, "{}", case.name);
            }
            (result, _) => panic!("{}: unexpected {result:?}", case.name),
        }
    }
}

/// A tick re-reads the built-in display: a panel the backend
/// identifies only after the start reaches the core state, and its padding
/// policy moves the frames in the same input.
#[test]
fn a_tick_refreshes_the_built_in_display() {
    let mut fx = fixture_off_plan(
        "layouts:\n  - tall\n\
         screen-padding-top: 20\n\
         screen-padding-right: 20\n\
         screen-padding-bottom: 20\n\
         screen-padding-left: 20\n\
         disable-padding-on-builtin-display: true\n",
    );
    fx.session.handle(Input::Start).result.unwrap();
    fx.tick();
    assert!(fx.session.state().outputs.iter().all(|o| !o.builtin));

    *fx.shared.builtin_output.lock().unwrap() = Some(SCREEN_B);
    let handled = fx.session.handle(Input::Tick);

    assert_eq!(
        handled.result,
        Ok(Reply::Ticked {
            inventory_failure: None
        })
    );
    assert!(fx.session.state().outputs.iter().any(|o| o.builtin));
    let requests = fx.shared.take();
    assert!(
        requests
            .iter()
            .any(|entry| entry == "geometry:3:1000,0,1000x800"),
        "the built-in output drops its padding: {requests:?}"
    );
}

/// The feedback an input produces comes back with its answer, once: nothing
/// is left in the session for a later input to hand out.
#[test]
fn the_feedback_an_input_produces_comes_back_with_its_answer() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-hud-warning: true\n");
    fx.shared
        .geometry_answers
        .lock()
        .unwrap()
        .insert(WindowId::new(2), GeometryStatus::Clamped);
    fx.shared.take();

    let handled = fx.session.handle(Input::Action("expand-main".into()));

    assert_eq!(handled.result, Ok(Reply::Applied));
    // The adjustment is announced, but the unconfirmed clamp has not re-tiled the output.
    assert_eq!(handled.feedback.len(), 1, "{:?}", handled.feedback);
    assert!(
        fx.session
            .state()
            .minimum_floor(WindowId::new(2))
            .is_unknown()
    );
    assert!(
        handled.feedback[0].text.contains("x"),
        "the clamped frame is announced: {:?}",
        handled.feedback
    );
    assert!(fx.session.drain_feedback().is_empty(), "handed out once");
}

/// The tray takes the paths the preferences window and GActions take:
/// the same activation from either origin leaves the same
/// answer, the same backend requests, the same state and the same file.
#[test]
fn the_tray_reaches_the_preferences_and_action_paths() {
    #[cfg_attr(target_os = "macos", allow(unused_mut))]
    let mut pairs = vec![
        (
            Input::Tray(TrayAction::SelectLayout(LayoutId::Wide)),
            Input::Preferences(PreferencesChange::SelectLayout(LayoutId::Wide)),
        ),
        (
            Input::Tray(TrayAction::ToggleTiling),
            Input::Action("toggle-tiling".into()),
        ),
    ];
    // macOS refuses relaunch on every path, checked in `commands_dispatch`.
    #[cfg(not(target_os = "macos"))]
    pairs.push((
        Input::Tray(TrayAction::Relaunch),
        Input::Action("relaunch-controller".into()),
    ));
    for (tray, other) in pairs {
        let mut from_tray = fixture_off_plan(CONFIG);
        let mut from_other = fixture_off_plan(CONFIG);
        // Both sessions are past the wait for their first frames, however slow this computer is.
        for fixture in [&mut from_tray, &mut from_other] {
            fixture.manual_clock().advance(Duration::from_mins(1));
        }

        let tray_handled = from_tray.session.handle(tray.clone());
        let other_handled = from_other.session.handle(other.clone());

        assert!(tray_handled.result.is_ok(), "{tray:?}: {tray_handled:?}");
        assert_eq!(tray_handled, other_handled, "{tray:?} against {other:?}");
        assert_eq!(
            from_tray.shared.take(),
            from_other.shared.take(),
            "{tray:?}"
        );
        assert_eq!(
            from_tray.session.state(),
            from_other.session.state(),
            "{tray:?}"
        );
        assert_eq!(
            from_tray.session.relaunch_requested(),
            from_other.session.relaunch_requested(),
            "{tray:?}"
        );
        assert_eq!(
            std::fs::read_to_string(&from_tray.config).unwrap(),
            std::fs::read_to_string(&from_other.config).unwrap(),
            "{tray:?}"
        );
    }
}

/// The start registers the global shortcuts: the controller has
/// no other way to grab them.
#[test]
fn the_start_registers_the_shortcuts() {
    let mut fx = fixture(CONFIG);
    *fx.shared.faults.shortcut_collision.lock().unwrap() = true;

    let handled = fx.session.handle(Input::Start);

    let Ok(Reply::Started {
        shortcuts: Ok(collisions),
    }) = handled.result
    else {
        panic!("the start registers the shortcuts: {handled:?}");
    };
    assert_eq!(
        collisions.len(),
        1,
        "the collisions come back to the caller"
    );
    assert_eq!(fx.shared.shortcut_registrations.lock().unwrap().len(), 1);
}

/// A registration failure does not stop the start: the layout pass still
/// runs, so the controller may become ready, and the failure comes back
/// through the single entry point for the caller to report.
#[test]
fn a_start_that_cannot_register_the_shortcuts_reports_it_through_handle() {
    let mut fx = fixture_off_plan(CONFIG);
    *fx.shared.faults.fail_shortcut_register.lock().unwrap() = true;
    fx.manual_clock()
        .advance(std::time::Duration::from_secs(60));

    let handled = fx.session.handle(Input::Start);

    let Ok(Reply::Started {
        shortcuts: Err(error),
    }) = handled.result
    else {
        panic!("the start reports the registration failure: {handled:?}");
    };
    assert_eq!(error.message_id(), message_ids::OPERATION_REQUEST_FAILED);
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|request| request.starts_with("geometry:")),
        "the layout pass still ran"
    );
}
