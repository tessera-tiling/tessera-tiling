// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session does with the custom-layout engine behind its port: the
//! core build has none, an installed one is offered, gated and polled.

use tessera_app::wiring::Clock;
use tessera_app_test_support::FakeCustomLayouts;
use tessera_backend::MinimumClientSize;
use tessera_backend::facets::WindowMetadata;
use tessera_core::timing::POLL_INTERVAL;
use tessera_ui::preferences::CustomLayoutStatus;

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
