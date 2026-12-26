// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD the window manager places gets the area of the output holding the
//! focused window, as a HUD that places itself does: the app names the area,
//! the strategy hands it over.

#[allow(unused_imports)]
use crate::ui_and_parity::common;
use common::*;

use std::cell::RefCell;
use std::rc::Rc;
use tessera_backend::{BackendEvent, WindowId};
use tessera_core::geometry::{Point, Rect};
use tessera_ui::hud::{Hud, HudNotice, HudPlacement, centered_origin};
use tessera_ui::{HudNotificationStrategy, NotificationStrategy};

/// The area a surface with `placement` is given while window 3, on `OUTPUT_B_FRAME`,
/// holds the focus.
fn given_with_focus_on_output_b(placement: HudPlacement) -> Option<Rect> {
    let mut inventory = snapshot();
    inventory.active_window = Some(WindowId::new(3));
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    fx.tick();
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(3)));

    let area = fx.session.hud_area();
    let (surface, told, _cards) = RecordingSurface::new(placement);
    let hud = Hud::from_surface(Box::new(surface));
    HudNotificationStrategy::new(Rc::new(RefCell::new(Some(hud))), move || area)
        .try_deliver(
            "Tessera",
            &HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Tall"),
        )
        .expect("the HUD exists");
    told.borrow().iter().find_map(|call| match call {
        Told::PlacedWithin(area) => Some(*area),
        Told::Shown => None,
    })
}

#[test]
fn a_hud_the_window_manager_places_gets_the_output_of_the_focused_window() {
    assert_eq!(
        given_with_focus_on_output_b(HudPlacement::WindowManager(HUD_CARD)),
        Some(OUTPUT_B_FRAME)
    );
}
#[test]
fn a_hud_that_places_itself_gets_the_output_of_the_focused_window() {
    assert_eq!(
        given_with_focus_on_output_b(HudPlacement::Surface),
        Some(OUTPUT_B_FRAME)
    );
}

/// `OUTPUT_B_FRAME` with a 40 px panel on top and a 20 px dock at the bottom,
/// and window 3 holding the focus.
fn fixture_with_focus_on_output_b_and_struts() -> Fixture {
    let mut inventory = snapshot();
    inventory.active_window = Some(WindowId::new(3));
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    fx.shared.work_areas.lock().unwrap().insert(
        SCREEN_B,
        rect(OUTPUT_B_FRAME.x(), 40, OUTPUT_B_FRAME.width(), 740),
    );
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.tick();
    assert_eq!(fx.session.state().active_window(), Some(WindowId::new(3)));
    fx
}

#[test]
fn both_placements_put_the_card_at_the_same_core_rect_on_the_focused_output() {
    let fx = fixture_with_focus_on_output_b_and_struts();

    // The surface that places itself fits the card to the area the core names.
    let area = fx.session.hud_area().expect("a connected output");
    assert_eq!(
        area,
        rect(OUTPUT_B_FRAME.x(), 40, OUTPUT_B_FRAME.width(), 740)
    );
    let middle = Point::new(area.x() + HUD_CARD.width as i32 / 2, area.y() + 370);
    let origin = centered_origin(&[area], middle, HUD_CARD.width, HUD_CARD.height).expect("fits");

    // The window-manager path moves the card to the same rect.
    fx.shared.take();
    assert!(fx.session.place_hud(HUD_CARD));
    assert_eq!(
        fx.shared.take(),
        [format!(
            "geometry:{}:{},{},{}x{}",
            HUD_CARD.id, origin.x, origin.y, HUD_CARD.width, HUD_CARD.height
        )]
    );
}

/// `OUTPUT_A_FRAME` is primary and holds the focused output; the pointer
/// is at `pointer`, if the backend reports one. No window is active.
fn area_with_pointer(pointer: Option<Point>) -> Option<Rect> {
    let mut inventory = snapshot();
    inventory.active_window = None;
    let fx = fixture_with("layouts:\n  - tall\n", Some(inventory));
    *fx.shared.pointer.lock().unwrap() = pointer;
    fx.session.hud_area()
}

#[test]
fn the_hud_goes_to_the_output_holding_the_pointer_when_no_window_has_the_focus() {
    assert_eq!(
        area_with_pointer(Some(Point::new(1500, 300))),
        Some(OUTPUT_B_FRAME)
    );
}

#[test]
fn without_a_pointer_facet_the_hud_goes_to_the_primary_output() {
    assert_eq!(area_with_pointer(None), Some(OUTPUT_A_FRAME));
}

#[test]
fn the_focused_window_wins_over_the_pointer() {
    // Window 1 holds the focus on output A; the pointer is on output B.
    let fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    *fx.shared.pointer.lock().unwrap() = Some(Point::new(1500, 300));
    assert_eq!(fx.session.hud_area(), Some(OUTPUT_A_FRAME));
}
