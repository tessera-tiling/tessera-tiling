// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session does with the custom-layout engine behind its port: the
//! core build has none, an installed one is offered, gated and polled.

use tessera_app::wiring::Clock;
use tessera_app::{EvaluationOutcome, LayoutResult};
use tessera_app_test_support::{FakeCustomLayouts, LayoutAnswers};
use tessera_backend::facets::WindowMetadata;
use tessera_backend::{MaximumClientSize, MinimumClientSize};
use tessera_core::timing::POLL_INTERVAL;
use tessera_ui::preferences::CustomLayoutStatus::{self, Fails, Loads};

use super::*;

/// A Pro session whose engine `layouts` offers `spiral`.
fn session_with(layouts: FakeCustomLayouts) -> Fixture {
    let mut fx = fixture(CONFIG);
    fx.session.install_custom_layouts(Box::new(layouts));
    fx.session.with_feature_access(pro());
    fx
}

#[test]
fn the_core_build_offers_no_custom_layout_and_refuses_selecting_one() {
    let mut fx = fixture(CONFIG);
    fx.session.with_feature_access(pro());

    assert!(fx.session.available_custom_layouts().is_empty());
    assert!(
        tessera_app::wiring::tray_model(&fx.session)
            .custom_layouts
            .is_empty()
    );
    let error = fx
        .session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap_err();
    assert_eq!(error.message_id(), message_ids::COMMAND_UNAVAILABLE);
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
}

#[test]
fn an_installed_engine_is_offered_in_the_tray_and_selected_with_pro() {
    let mut fx = session_with(FakeCustomLayouts::with_scripts(&[("spiral", "x")]));

    let model = tessera_app::wiring::tray_model(&fx.session);
    assert_eq!(model.custom_layouts, vec!["spiral"]);
    assert_eq!(model.active_custom_layout, None);

    fx.session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .map(|layout| layout.key.as_str()),
        Some("spiral")
    );
}

#[test]
fn a_saved_custom_layout_keeps_declared_minimum_and_maximum_limits() {
    use tessera_core::overflow::{LearnedMaximum, LearnedMinimum};

    let (mut fx, _) = a_script_on_each_monitor("rows");
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(1),
        WindowMetadata {
            minimum_size: Some(MinimumClientSize {
                width: 500,
                height: 300,
            }),
            maximum_size: Some(MaximumClientSize {
                width: 800,
                height: 600,
            }),
            ..WindowMetadata::default()
        },
    );
    fx.handle(Input::Tick).unwrap();
    fx.write_scheduled_save();

    let answers = LayoutAnswers::default();
    let mut restored = reopen(&fx.config, &fx.shared);
    restored.install_custom_layouts(Box::new(
        FakeCustomLayouts::with_scripts(&[("rows", "y"), ("spiral", "x")]).answered_by(&answers),
    ));
    restored.handle(Input::Reload).result.unwrap();
    restored.handle(Input::Tick).result.unwrap();

    let output = output_id(&restored, "A");
    assert_eq!(
        restored.state().minimum_floor(WindowId::new(1)),
        LearnedMinimum {
            width: 500,
            height: 300,
        }
    );
    assert_eq!(
        restored.state().maximum_ceiling(WindowId::new(1)),
        LearnedMaximum {
            width: 800,
            height: 600,
        }
    );
    assert_eq!(
        restored
            .custom_layout_of(Some(output))
            .map(|layout| layout.key.as_str()),
        Some("spiral")
    );
}

#[test]
fn without_pro_selecting_a_custom_layout_is_refused() {
    let mut fx = session_with(FakeCustomLayouts::with_scripts(&[("spiral", "x")]));
    fx.session.with_feature_access(free());

    assert!(
        fx.session
            .handle(Input::Action("select-custom-spiral".into()))
            .result
            .is_err()
    );
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
}

#[test]
fn a_refused_native_layout_leaves_the_custom_layout_in_force() {
    let mut fx = session_with(FakeCustomLayouts::with_scripts(&[("spiral", "x")]));
    fx.session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    for id in 1..=2 {
        let minimum_size = Some(MinimumClientSize {
            width: 5000,
            height: 100,
        });
        let known = WindowMetadata {
            minimum_size,
            ..WindowMetadata::default()
        };
        let mut metadata = fx.shared.metadata.lock().unwrap();
        metadata.insert(WindowId::new(id), known);
    }
    fx.tick();
    let refused = Command::SelectLayout(tessera_core::layout::LayoutId::Column);
    assert!(fx.session.handle(Input::Command(refused)).result.is_err());
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .map(|layout| layout.key.as_str()),
        Some("spiral")
    );
}

/// Without a waker nothing announces a finished evaluation: the session
/// asks for the fixed poll while one runs.
#[test]
fn a_running_evaluation_without_a_waker_asks_for_the_fixed_poll() {
    let mut fx = session_with(FakeCustomLayouts::with_scripts(&[("spiral", "x")]));
    let clock = fx.manual_clock();
    fx.session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    assert!(fx.session.pending_custom_layouts() > 0);

    let deadline = fx.session.next_deadline().expect("a poll deadline");
    assert!(deadline <= clock.now() + POLL_INTERVAL);
}

/// With a waker the engine announces each finished evaluation itself: a
/// running one asks for no poll.
#[test]
fn a_running_evaluation_with_a_waker_asks_for_no_poll() {
    let mut fx = session_with(FakeCustomLayouts::with_scripts(&[("spiral", "x")]).waking());
    fx.session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    // The save of the choice has a deadline of its own.
    fx.write_scheduled_save();
    assert!(fx.session.pending_custom_layouts() > 0);

    assert_eq!(fx.session.next_deadline(), None);
}

/// The state the Layouts page shows of each script.
fn statuses(fx: &Fixture) -> Vec<(String, CustomLayoutStatus)> {
    tessera_app::wiring::preferences_model(&fx.session)
        .layouts
        .custom_layouts
        .into_iter()
        .map(|row| (row.name, row.status))
        .collect()
}

/// The Layouts page lists the scripts the tray offers, and says which one cannot be read. The
/// one that can be read has no state until the engine answers, and an open page hears of it.
#[test]
fn the_layouts_page_lists_the_discovered_scripts_with_their_state() {
    let mut fx =
        session_with(FakeCustomLayouts::with_scripts(&[("spiral", "x")]).with_unreadable("broken"));
    let unreadable = |row: &(String, CustomLayoutStatus)| {
        row.0 == "broken.js"
            && matches!(&row.1, CustomLayoutStatus::Fails(why) if why.contains("broken"))
    };

    let rows = statuses(&fx);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], ("spiral.js".into(), CustomLayoutStatus::Unknown));
    assert!(unreadable(&rows[1]), "{rows:?}");

    fx.session.take_preferences_changes();
    fx.handle(Input::Tick).unwrap();
    let rows = statuses(&fx);
    assert_eq!(rows[0], ("spiral.js".into(), CustomLayoutStatus::Loads));
    assert!(unreadable(&rows[1]), "{rows:?}");
    assert!(!fx.session.take_preferences_changes().is_empty());
}

/// Without Pro no script is loaded, so none has a state, and one that lost Pro loses it.
#[test]
fn without_pro_no_script_is_loaded() {
    let mut fx =
        session_with(FakeCustomLayouts::with_scripts(&[("spiral", "x")]).with_unreadable("broken"));
    fx.handle(Input::Tick).unwrap();

    fx.session.with_feature_access(free());
    fx.handle(Input::Tick).unwrap();

    let rows = statuses(&fx);
    assert_eq!(rows[0].1, CustomLayoutStatus::Unknown);
    assert!(matches!(rows[1].1, CustomLayoutStatus::Fails(_)));
}

/// A load that nothing announces is polled for, like an evaluation.
#[test]
fn a_running_load_check_without_a_waker_asks_for_the_fixed_poll() {
    let mut fx = session_with(FakeCustomLayouts::with_scripts(&[("spiral", "x")]));
    let clock = fx.manual_clock();

    let deadline = fx.session.next_deadline().expect("a poll deadline");
    assert!(deadline <= clock.now() + POLL_INTERVAL);
    fx.handle(Input::Tick).unwrap();
    assert_eq!(fx.session.next_deadline(), None);
}

/// `spiral` on monitor A and `on_b` on monitor B, both loaded, with the answers the engine gives.
fn a_script_on_each_monitor(on_b: &str) -> (Fixture, LayoutAnswers) {
    let answers = LayoutAnswers::default();
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let scripts = FakeCustomLayouts::with_scripts(&[("rows", "y"), ("spiral", "x")]);
    fx.session
        .install_custom_layouts(Box::new(scripts.answered_by(&answers)));
    fx.session.with_feature_access(pro());
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .unwrap();
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .active_window = Some(WindowId::new(3));
    fx.handle(Input::Tick).unwrap();
    fx.handle(Input::Action(format!("select-custom-{on_b}")))
        .unwrap();
    fx.handle(Input::Tick).unwrap();
    assert_eq!(marks(&fx), [Loads, Loads]);
    (fx, answers)
}

fn marks(fx: &Fixture) -> Vec<CustomLayoutStatus> {
    statuses(fx).into_iter().map(|(_, status)| status).collect()
}

/// The engine ends the evaluation that runs on `monitor`, with the feedback when it failed.
fn evaluated(fx: &mut Fixture, answers: &LayoutAnswers, monitor: &str, failure: Option<&str>) {
    let result = match failure {
        Some(feedback) => LayoutResult::Failed {
            feedback: feedback.to_owned(),
        },
        None => LayoutResult::Done(EvaluationOutcome {
            main_window: None,
            placements: Vec::new(),
            state: None,
        }),
    };
    let output = output_id(&fx.session, monitor);
    answers.lock().unwrap().push((output, result));
    fx.handle(Input::Tick).unwrap();
}

/// A script that loads and fails later is marked, an open page hears of it, and the script of the
/// other monitor keeps its own state.
#[test]
fn a_script_that_fails_while_it_runs_is_marked_until_it_works_again() {
    let (mut fx, answers) = a_script_on_each_monitor("rows");
    let failed = || Fails("too slow".into());

    fx.session.take_preferences_changes();
    evaluated(&mut fx, &answers, "A", Some("too slow"));
    assert_eq!(marks(&fx), [Loads, failed()]);
    assert!(!fx.session.take_preferences_changes().is_empty());

    evaluated(&mut fx, &answers, "B", None);
    assert_eq!(
        marks(&fx),
        [Loads, failed()],
        "the good script is another one"
    );

    // The failed evaluation is over: only a new layout pass starts the script again.
    fx.handle(Input::Action("reevaluate-windows".into()))
        .unwrap();
    evaluated(&mut fx, &answers, "A", None);
    assert_eq!(marks(&fx), [Loads, Loads]);
    assert!(!fx.session.take_preferences_changes().is_empty());
}

/// The same script fails on one monitor and works on the other: it stays marked.
#[test]
fn a_script_that_fails_on_one_of_its_monitors_stays_marked() {
    let (mut fx, answers) = a_script_on_each_monitor("spiral");
    evaluated(&mut fx, &answers, "A", Some("too slow"));
    evaluated(&mut fx, &answers, "B", None);
    assert_eq!(marks(&fx), [Loads, Fails("too slow".into())]);
}

#[test]
fn a_removed_script_takes_its_mark_with_it() {
    let (mut fx, answers) = a_script_on_each_monitor("rows");
    evaluated(&mut fx, &answers, "A", Some("too slow"));
    assert_eq!(marks(&fx), [Loads, Fails("too slow".into())]);

    let without = FakeCustomLayouts::with_scripts(&[("rows", "y")]);
    fx.session.install_custom_layouts(Box::new(without));
    fx.handle(Input::Tick).unwrap();

    assert_eq!(statuses(&fx), [("rows.js".into(), Loads)]);
}

/// The load check answers after the script failed on a monitor: the failure stays.
#[test]
fn a_late_load_check_keeps_the_mark_of_a_failure() {
    let answers = LayoutAnswers::default();
    let mut fx = session_with(
        FakeCustomLayouts::with_scripts(&[("spiral", "x")])
            .answered_by(&answers)
            .checking_last(),
    );
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    evaluated(&mut fx, &answers, "A", Some("too slow"));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(marks(&fx), [Fails("too slow".into())]);
}

#[test]
fn a_script_without_a_target_refuses_the_per_monitor_choice() {
    let mut desktop = snapshot();
    desktop.active_window = None;
    // An X11 session can have no primary monitor.
    for output in &mut desktop.outputs {
        output.primary = false;
    }
    let mut fx = fixture_with(CONFIG, Some(desktop));
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral", "x",
        )])));
    fx.session.with_feature_access(pro());
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .unwrap();
    assert_eq!(fx.session.state().command_output(), None);
    let error = fx
        .session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap_err();
    assert_eq!(
        error.message_id(),
        tessera_i18n::ids::ERROR_APP_COMMAND_NO_WINDOW
    );
    assert!(fx.session.custom_layout_of(None).is_none());
}
