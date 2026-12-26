// SPDX-License-Identifier: GPL-3.0-or-later
//! Every HUD surface says how it gets to the output that holds the focus, and a
//! surface nobody can place is reported, never silently left where it lands.
//! The strategy hands the area the core named to every surface, whoever moves it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use tessera_ui::toolkit::component::Level;

use tessera_core::geometry::Rect;
use tessera_ui::hud::{HudNotice, HudPlacement, NativeWindow};
use tessera_ui::{Hud, HudNotificationStrategy, HudSurface, NotificationStrategy};

const WINDOW: NativeWindow = NativeWindow {
    id: 7,
    width: 300,
    height: 80,
};

struct Surface {
    placement: HudPlacement,
    areas: Rc<RefCell<Vec<Rect>>>,
}

impl HudSurface for Surface {
    fn show(&self, _tree: &tessera_ui::toolkit::component::Tree) {}
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: Duration) {}
    fn placement(&self) -> HudPlacement {
        self.placement
    }
    fn place_within(&self, area: Rect) {
        self.areas.borrow_mut().push(area);
    }
}

struct Outcome {
    delivered: bool,
    moved: Vec<NativeWindow>,
    areas: Vec<Rect>,
    unplaced: u32,
}

fn announce(placement: HudPlacement) -> Outcome {
    let areas = Rc::new(RefCell::new(Vec::new()));
    let moved = Rc::new(RefCell::new(Vec::new()));
    let unplaced = Rc::new(Cell::new(0));
    let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(Surface {
        placement,
        areas: Rc::clone(&areas),
    })))));
    let strategy = HudNotificationStrategy::new(hud, || Rect::new(0, 0, 1000, 800))
        .with_placer({
            let moved = Rc::clone(&moved);
            move |window| moved.borrow_mut().push(window)
        })
        .with_unplaced({
            let unplaced = Rc::clone(&unplaced);
            move || unplaced.set(unplaced.get() + 1)
        });
    let delivered = strategy
        .try_deliver(
            "Tessera",
            &HudNotice::told(Level::Info, String::from("layout")),
        )
        .is_ok();
    Outcome {
        delivered,
        moved: moved.borrow().clone(),
        areas: areas.borrow().clone(),
        unplaced: unplaced.get(),
    }
}

#[test]
fn a_window_the_backend_moves_goes_to_the_placer_and_gets_the_area() {
    let outcome = announce(HudPlacement::WindowManager(WINDOW));
    assert!(outcome.delivered);
    assert_eq!(outcome.moved, [WINDOW]);
    assert_eq!(outcome.areas, [Rect::new(0, 0, 1000, 800).unwrap()]);
    assert_eq!(outcome.unplaced, 0);
}

#[test]
fn a_surface_that_places_itself_gets_the_area_and_no_placer_call() {
    let outcome = announce(HudPlacement::Surface);
    assert!(outcome.delivered);
    assert!(outcome.moved.is_empty());
    assert_eq!(outcome.areas, [Rect::new(0, 0, 1000, 800).unwrap()]);
    assert_eq!(outcome.unplaced, 0);
}

#[test]
fn a_surface_nobody_can_place_is_shown_and_reported() {
    let outcome = announce(HudPlacement::Unsupported);
    assert!(outcome.delivered);
    assert!(outcome.moved.is_empty());
    assert_eq!(outcome.areas, [Rect::new(0, 0, 1000, 800).unwrap()]);
    assert_eq!(outcome.unplaced, 1);
}

struct Shows(Rc<std::cell::Cell<u32>>);

impl HudSurface for Shows {
    fn show(&self, _tree: &tessera_ui::toolkit::component::Tree) {
        self.0.set(self.0.get() + 1);
    }
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: std::time::Duration) {}
    fn placement(&self) -> HudPlacement {
        HudPlacement::Surface
    }
    fn place_within(&self, _area: Rect) {}
}

#[test]
fn without_a_screen_the_hud_is_not_shown_and_the_delivery_fails() {
    let shown = Rc::new(std::cell::Cell::new(0));
    let hud = Hud::from_surface(Box::new(Shows(Rc::clone(&shown))));
    let strategy = HudNotificationStrategy::new(Rc::new(RefCell::new(Some(hud))), || None);
    assert_eq!(
        strategy.try_deliver(
            "Tessera",
            &HudNotice::told(Level::Info, String::from("layout"))
        ),
        Err(tessera_ui::NotificationError::HudUnavailable)
    );
    assert_eq!(shown.get(), 0);
}

type Reports = Rc<RefCell<Vec<Box<dyn FnOnce()>>>>;

struct Delayed {
    reports: Reports,
    width: Cell<u32>,
}

impl HudSurface for Delayed {
    fn show(&self, _: &tessera_ui::toolkit::component::Tree) {
        self.width.set(self.width.get() + 1);
    }
    fn destroy(&self) {}
    fn set_timeout(&self, _: Duration) {}
    fn place_within(&self, _: Rect) {}
    fn placement(&self) -> HudPlacement {
        HudPlacement::WindowManager(NativeWindow {
            width: self.width.get(),
            ..WINDOW
        })
    }
    fn after_map(&self, place: Box<dyn FnOnce()>) {
        self.reports.borrow_mut().push(place);
    }
}

#[test]
fn only_the_latest_notice_places_the_window_in_either_map_report_order() {
    for reverse in [false, true] {
        let reports = Reports::default();
        let surface = Delayed {
            reports: reports.clone(),
            width: Cell::new(WINDOW.width),
        };
        let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(surface)))));
        let moves = Rc::new(RefCell::new(Vec::new()));
        let strategy = HudNotificationStrategy::new(hud, || Rect::new(0, 0, 1000, 800))
            .with_placer({
                let moves = moves.clone();
                move |window| moves.borrow_mut().push(window)
            });
        for text in ["Wide", "Medium"] {
            strategy
                .try_deliver("Tessera", &HudNotice::told(Level::Info, text.to_owned()))
                .unwrap();
        }
        assert!(moves.borrow().is_empty());
        let mut pending = reports.take();
        if reverse {
            pending.reverse();
        }
        for report in pending {
            report();
        }
        assert_eq!(
            *moves.borrow(),
            [NativeWindow {
                width: WINDOW.width + 2,
                ..WINDOW
            }]
        );
    }
}
