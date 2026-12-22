// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session does with the custom-layout engine behind its port: the
//! core build has none, an installed one is offered, gated and polled.

use tessera_app::wiring::Clock;
use tessera_app_test_support::FakeCustomLayouts;
use tessera_backend::MinimumClientSize;
use tessera_backend::facets::WindowMetadata;
use tessera_core::timing::POLL_INTERVAL;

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
    assert!(fx.session.custom_layout().is_none());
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
        fx.session.custom_layout().map(|layout| layout.key.as_str()),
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
    assert!(fx.session.custom_layout().is_none());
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
        fx.session.custom_layout().map(|layout| layout.key.as_str()),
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

/// The Layouts page lists the scripts the tray offers, and says which one cannot be read.
#[test]
fn the_layouts_page_lists_the_discovered_scripts_with_their_state() {
    let fx =
        session_with(FakeCustomLayouts::with_scripts(&[("spiral", "x")]).with_unreadable("broken"));

    let rows = tessera_app::wiring::preferences_model(&fx.session)
        .layouts
        .custom_layouts;

    assert_eq!(rows.len(), 2);
    assert_eq!(
        (rows[0].id.as_str(), rows[0].name.as_str()),
        ("spiral", "spiral.js")
    );
    assert_eq!(rows[0].error, None);
    assert_eq!(rows[1].id, "broken");
    assert!(
        rows[1]
            .error
            .as_ref()
            .is_some_and(|why| why.contains("broken"))
    );
}
