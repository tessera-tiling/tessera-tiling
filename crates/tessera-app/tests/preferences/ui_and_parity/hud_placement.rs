// SPDX-License-Identifier: GPL-3.0-or-later
//! The app places the card with its centre at the vertical percentage declared
//! by [`tessera_ui::hud::HUD_CARD`]. On an 800 px tall output a 100 px card sits at
//! y = 800 * HUD_CARD.vertical_center_percent / 100 - 100 / 2 = 302.
//!
//! 1. Target output resolution order:
//!    - The connected output containing the active window's frame.
//!    - When no window is active or its frame lies off all connected outputs:
//!      the session runtime's `focused_output` work area.
//!    - If `focused_output` is disconnected or cannot fit the card: primary output.
//!    - If no primary output is designated: the first connected output.
//! 2. Work area & struts:
//!    - When centering on an output without an active window, the HUD centres
//!      within the output's `work_area` (respecting panel/dock struts).
//! 3. Keyboard focus isolation:
//!    - Placement must never steal or alter window focus: the session sends no
//!      focus request. This file checks that against the fake backend log. The
//!      toolkit side, that the HUD takes no keyboard focus, lives in
//!      `tessera-ui-gtk-toolkit/tests/hud_focus.rs` (X11 `_NET_WM_USER_TIME`) and in the
//!      Qt provider's layer-shell surface, `tessera-ui-qt/qml/HudLayer.qml`.
//! 4. Geometry constraints:
//!    - Supports multi-monitor arrangements with arbitrary or negative origins.
//!    - A card exceeding an output falls back to candidate outputs that fit it.
//!    - When no connected output can fit the card, placement is a safe no-op.
//!
//! Pure centring arithmetic is covered by `tessera-ui/tests/hud_card.rs`; this
//! file covers how the session chooses the output.

#[allow(unused_imports)]
use crate::ui_and_parity::common;
use common::*;

use std::cell::RefCell;
use std::rc::Rc;
use tessera_backend::{BackendEvent, WindowId};
use tessera_core::geometry::{Point, Rect};
use tessera_ui::hud::{Hud, HudNotice, HudPlacement, NativeWindow};
use tessera_ui::{HudNotificationStrategy, NotificationError, NotificationStrategy};

const HUD: NativeWindow = HUD_CARD;

fn placed(fx: &Fixture) -> Vec<String> {
    fx.shared
        .take()
        .into_iter()
        .filter(|line| line.starts_with("geometry:900:"))
        .collect()
}

#[test]
fn the_hud_is_centred_on_the_focused_output() {
    let fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    fx.shared.take();
    // Window 1 holds the focus on `OUTPUT_A_FRAME`.
    assert!(fx.session.place_hud(HUD));
    assert_eq!(placed(&fx), [hud_geometry(300, 302)]);
}

#[test]
fn a_self_placing_hud_gets_the_output_frame_holding_the_focus() {
    let fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    assert_eq!(fx.session.hud_area(), Some(OUTPUT_A_FRAME));
}

#[test]
fn a_self_placing_hud_falls_back_to_the_primary_output_without_focus() {
    let mut inventory = snapshot();
    inventory.active_window = None;
    inventory.outputs[0].primary = false;
    inventory.outputs[1].primary = true;
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    assert_eq!(fx.session.hud_area(), Some(OUTPUT_B_FRAME));
}

#[test]
fn the_hud_follows_the_focus_to_an_output_at_negative_origin() {
    let mut inventory = snapshot();
    inventory.outputs[0].frame = Some(rect(-1000, 0, 1000, 800));
    inventory.outputs[1].frame = Some(rect(0, 0, 1000, 800));
    inventory.windows[0].frame = rect(-1000, 0, 500, 800);
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    fx.shared.take();
    assert!(fx.session.place_hud(HUD));
    assert_eq!(placed(&fx), [hud_geometry(-700, 302)]);
}

#[test]
fn the_hud_centres_on_primary_output_when_no_window_is_active() {
    let mut inventory = snapshot();
    inventory.active_window = None;
    // `OUTPUT_B_FRAME` is primary; `OUTPUT_A_FRAME` is secondary.
    inventory.outputs[0].primary = false;
    inventory.outputs[1].primary = true;
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    fx.shared.take();
    assert!(
        fx.session.place_hud(HUD),
        "HUD should be placed even when no window has focus"
    );
    // Expected placement on `OUTPUT_B_FRAME` for `HUD_CARD`.
    assert_eq!(placed(&fx), [hud_geometry(1300, 302)]);
}

#[test]
fn the_hud_centres_on_the_first_output_when_no_window_and_no_primary() {
    let mut inventory = snapshot();
    inventory.active_window = None;
    inventory.outputs[0].primary = false;
    inventory.outputs[1].primary = false;
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    fx.shared.take();
    assert!(fx.session.place_hud(HUD));
    // Expected placement on `OUTPUT_A_FRAME` for `HUD_CARD`.
    assert_eq!(placed(&fx), [hud_geometry(300, 302)]);
}

/// Focuses output B through the user's next-screen action, which records B
/// as the focused output and makes window 3 (on B) the active window.
fn focus_output_b() -> Fixture {
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    fx.tick();
    fx.session
        .handle(Input::Action("focus-screen-cw".to_owned()))
        .result
        .unwrap();
    let mut focused = snapshot();
    focused.active_window = Some(WindowId::new(3));
    *fx.shared.inventory.lock().unwrap() = Some(focused);
    fx.tick();
    fx
}

/// Focuses output B through the user's next-screen action, then closes
/// window 3 before its focus is confirmed, leaving no active window while
/// output B holds the user's focus choice.
fn focus_empty_output_b() -> Fixture {
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    fx.tick();
    fx.session
        .handle(Input::Action("focus-screen-cw".to_owned()))
        .result
        .unwrap();
    let mut closed = snapshot();
    closed.active_window = None;
    closed.windows.retain(|window| window.window.raw() != 3);
    *fx.shared.inventory.lock().unwrap() = Some(closed);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(3)));
    fx.tick();
    fx
}

#[test]
fn the_hud_centres_on_the_focused_output_when_no_window_is_active() {
    let fx = focus_empty_output_b();
    fx.shared.take();
    assert_eq!(fx.session.state().active_window(), None, "precondition");
    assert!(fx.session.place_hud(HUD));
    // Output B holds the focus although primary A is the first candidate:
    // x = 1000 + (1000-400)/2 = 1300, y = 800*44/100 - 100/2 = 302.
    assert_eq!(placed(&fx), [hud_geometry(1300, 302)]);
}

#[test]
fn the_hud_uses_the_focused_output_when_the_active_window_is_off_every_output() {
    let mut fx = focus_output_b();
    // Window 3 stays active on output B, but its frame lies outside every output.
    let mut inventory = snapshot();
    inventory.active_window = Some(WindowId::new(3));
    inventory.windows[2].frame = rect(5000, 5000, 100, 100);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.tick();
    fx.shared.take();
    assert_eq!(
        fx.session.state().active_window(),
        Some(WindowId::new(3)),
        "precondition"
    );
    assert!(fx.session.place_hud(HUD));
    assert_eq!(placed(&fx), [hud_geometry(1300, 302)]);
}

#[test]
fn the_hud_follows_an_observed_focus_change_to_the_new_output() {
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    // Window 1 holds the focus on output A (the primary).
    fx.tick();
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(1)));

    // The user moves the focus to window 3 on output B; the backend reports
    // it, no request of ours is involved.
    let mut moved = snapshot();
    moved.active_window = Some(WindowId::new(3));
    *fx.shared.inventory.lock().unwrap() = Some(moved);
    fx.tick();
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(3)));

    // Window 3 closes, the last one on B: nothing is active any more, yet the
    // user's last observed focus is on B, not on the primary output A.
    let mut closed = snapshot();
    closed.active_window = None;
    closed.windows.retain(|window| window.window.raw() != 3);
    *fx.shared.inventory.lock().unwrap() = Some(closed);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(3)));
    fx.tick();
    fx.shared.take();
    assert_eq!(fx.session.state().active_window(), None, "precondition");
    assert!(fx.session.place_hud(HUD));
    // x = 1000 + (1000-400)/2 = 1300, y = 800*44/100 - 100/2 = 302.
    assert_eq!(placed(&fx), [hud_geometry(1300, 302)]);
}

#[test]
fn the_hud_centres_within_work_area_struts_on_focused_output() {
    let mut fx = focus_empty_output_b();
    // Inset output B's work area with panel struts (e.g. top panel of 40 px, bottom dock of 20 px).
    fx.shared.work_areas.lock().unwrap().insert(
        SCREEN_B,
        rect(OUTPUT_B_FRAME.x(), 40, OUTPUT_B_FRAME.width(), 740),
    );
    let mut updated = snapshot();
    updated.active_window = None;
    updated.windows.retain(|window| window.window.raw() != 3);
    *fx.shared.inventory.lock().unwrap() = Some(updated);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.tick();
    fx.shared.take();
    assert_eq!(fx.session.state().active_window(), None, "precondition");
    assert!(fx.session.place_hud(HUD));
    // The focused output's work area is inset from `OUTPUT_B_FRAME`.
    // Expected placement on that work area for `HUD_CARD`.
    assert_eq!(placed(&fx), [hud_geometry(1300, 315)]);
}

#[test]
fn the_hud_falls_back_when_focused_output_is_too_small_for_card() {
    let mut fx = focus_empty_output_b();
    // Output B's work area cannot fit `HUD_CARD`.
    fx.shared.work_areas.lock().unwrap().insert(
        SCREEN_B,
        rect(OUTPUT_B_FRAME.x(), 0, 300, OUTPUT_B_FRAME.height()),
    );
    let mut updated = snapshot();
    updated.active_window = None;
    updated.windows.retain(|window| window.window.raw() != 3);
    *fx.shared.inventory.lock().unwrap() = Some(updated);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.tick();
    fx.shared.take();
    assert_eq!(fx.session.state().active_window(), None, "precondition");
    assert!(fx.session.place_hud(HUD));
    // Focused output B cannot fit `HUD_CARD`; fallback uses `OUTPUT_A_FRAME`.
    assert_eq!(placed(&fx), [hud_geometry(300, 302)]);
}

#[test]
fn the_hud_falls_back_to_primary_when_focused_output_is_disconnected() {
    let fx = focus_output_b();
    // Output B disconnects, but the session has not observed it yet: no tick
    // runs, so its state still holds B as the focused output and B's work
    // area, and window 3 stays active on B. Only the connected-output filter
    // in `place_hud` keeps the card off B.
    let mut inv = snapshot();
    inv.outputs[1].connected = false;
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.shared.take();
    assert_eq!(
        fx.session.state().active_window(),
        Some(WindowId::new(3)),
        "precondition"
    );
    assert!(fx.session.place_hud(HUD));
    // The disconnected focused output falls back to `OUTPUT_A_FRAME` for `HUD_CARD`.
    assert_eq!(placed(&fx), [hud_geometry(300, 302)]);
}

#[test]
fn the_hud_returns_false_when_card_exceeds_all_connected_outputs() {
    let fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    fx.shared.take();
    const HUGE_HUD: NativeWindow = NativeWindow {
        id: 900,
        width: 5000,
        height: 4000,
    };
    assert!(!fx.session.place_hud(HUGE_HUD));
    assert!(placed(&fx).is_empty());
}

#[test]
fn the_hud_returns_false_and_does_not_panic_when_all_outputs_disconnected() {
    let mut inv = snapshot();
    inv.active_window = None;
    inv.outputs[0].connected = false;
    inv.outputs[1].connected = false;
    let fx = fixture_with("layouts:\n  - tall\n", Some(inv));
    fx.shared.take();
    assert!(!fx.session.place_hud(HUD));
    assert!(placed(&fx).is_empty());
}

#[test]
fn the_hud_placement_sends_only_the_geometry_request() {
    let fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    fx.shared.take();
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(1)));

    // The whole log must be exactly the geometry request. Any `focus:` or
    // other request placement sends would show up here and fail the match.
    assert!(fx.session.place_hud(HUD));
    assert_eq!(fx.shared.take(), [hud_geometry(300, 302)]);
}

/// Shows two notices through the strategy the root builds over `fx`'s session:
/// what the surface was told, and how each delivery ended.
fn show_twice(fx: Fixture) -> (Vec<Told>, Vec<Result<(), NotificationError>>) {
    let session = Rc::new(RefCell::new(fx.session));
    let (surface, told, _cards) = RecordingSurface::new(HudPlacement::Surface);
    let hud = Hud::from_surface(Box::new(surface));
    let strategy = HudNotificationStrategy::new(
        Rc::new(RefCell::new(Some(hud))),
        tessera_app::wiring::App::hud_area_source(&session),
    );
    let notice = HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Tall");
    let results = vec![
        strategy.try_deliver("Tessera", &notice),
        strategy.try_deliver("Tessera", &notice),
    ];
    (told.take(), results)
}

fn placed_then_shown_twice(area: Rect) -> Vec<Told> {
    [Told::PlacedWithin(area), Told::Shown]
        .into_iter()
        .chain([Told::PlacedWithin(area), Told::Shown])
        .collect()
}

#[test]
fn every_show_is_preceded_by_the_area_of_the_focused_windows_screen() {
    // Window 1 holds the focus on output A; the pointer is on B and loses.
    let fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    *fx.shared.pointer.lock().unwrap() = Some(Point::new(1500, 300));
    let (told, results) = show_twice(fx);
    assert_eq!(told, placed_then_shown_twice(OUTPUT_A_FRAME));
    assert!(results.iter().all(Result::is_ok));
}

#[test]
fn without_a_focused_window_the_area_is_the_screen_holding_the_pointer() {
    let mut inventory = snapshot();
    inventory.active_window = None;
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    *fx.shared.pointer.lock().unwrap() = Some(Point::new(1500, 300));
    let (told, _) = show_twice(fx);
    assert_eq!(told, placed_then_shown_twice(OUTPUT_B_FRAME));
}

#[test]
fn without_a_window_or_a_pointer_the_area_is_the_first_screen() {
    let mut inventory = snapshot();
    inventory.active_window = None;
    inventory.outputs[0].primary = false;
    inventory.outputs[1].primary = true;
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    let (told, _) = show_twice(fx);
    assert_eq!(told, placed_then_shown_twice(OUTPUT_B_FRAME));
}

#[test]
fn with_no_screen_at_all_the_hud_is_not_shown_and_the_notice_goes_elsewhere() {
    let mut inventory = snapshot();
    inventory.outputs[0].connected = false;
    inventory.outputs[1].connected = false;
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    let (told, results) = show_twice(fx);
    assert_eq!(told, []);
    assert_eq!(results, vec![Err(NotificationError::HudUnavailable); 2]);
}

#[test]
fn a_pointer_that_fails_to_read_is_logged_and_the_first_screen_still_wins() {
    let mut inventory = snapshot();
    inventory.active_window = None;
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    *fx.shared.pointer.lock().unwrap() = Some(Point::new(1500, 300));
    *fx.shared.faults.fail_pointer_read.lock().unwrap() = true;
    let ((told, _), log) = capture_logs("debug", || show_twice(fx));
    assert_eq!(told, placed_then_shown_twice(OUTPUT_A_FRAME));
    let expected =
        tessera_i18n::Localizer::with_locale("en").text("log-debug-hud-pointer-unreadable");
    assert!(log.contains(&expected), "{log}");
}
#[test]
fn a_fullscreen_focused_window_on_the_only_output_suppresses_hud_notifications() {
    let mut win = window(1, SCREEN_A, OUTPUT_A_FRAME);
    win.state.fullscreen = tessera_core::observed::Observed::Known(true);
    let inventory = single_output_snapshot(OUTPUT_A_FRAME, vec![win], 1);
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    let (told, results) = show_twice(fx);
    assert_eq!(told, []);
    assert_eq!(results, vec![Err(NotificationError::HudUnavailable); 2]);
}

#[test]
fn a_fullscreen_focused_window_moves_hud_notifications_to_the_free_output() {
    let mut inventory = snapshot();
    inventory.windows[0].state.fullscreen = tessera_core::observed::Observed::Known(true);
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    let (told, results) = show_twice(fx);
    assert_eq!(told, placed_then_shown_twice(OUTPUT_B_FRAME));
    assert!(results.iter().all(Result::is_ok));
}

/// The panel stands in the middle of the area, where a card sits above it, and shrinks to it.
#[test]
fn the_shortcuts_panel_goes_to_the_middle_of_the_area() {
    let fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    fx.shared.take();
    let area = rect(0, 0, 1000, 800);
    assert!(fx.session.place_panel(HUD, area));
    assert_eq!(placed(&fx), [hud_geometry(300, 350)]);
    let tall = NativeWindow { height: 900, ..HUD };
    assert!(fx.session.place_panel(tall, area));
    assert_eq!(
        placed(&fx).len(),
        1,
        "a panel higher than the area is placed too"
    );
}
