// SPDX-License-Identifier: GPL-3.0-or-later
//! The core names the screen the HUD appears on (`hud_screen`) and hands its
//! area to the surface for both placements: a surface the window manager
//! places receives the area as well as one that places itself.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use tessera_core::geometry::Rect;
use tessera_ui::hud::{Hud, HudNotice, HudPlacement, HudScreen, NativeWindow, hud_screen};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::{HudNotificationStrategy, HudSurface, NotificationStrategy};

const CARD: NativeWindow = NativeWindow {
    id: 7,
    width: 400,
    height: 100,
};

struct Surface {
    placement: HudPlacement,
    given: Rc<Cell<Option<Rect>>>,
}

impl HudSurface for Surface {
    fn show(&self, _tree: &Tree) {}
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: Duration) {}
    fn placement(&self) -> HudPlacement {
        self.placement
    }
    fn place_within(&self, area: Rect) {
        self.given.set(Some(area));
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("a non-empty rect")
}

/// Two outputs side by side, the focused window on the second one.
fn area_of_the_focused_window() -> Option<Rect> {
    let screens = [rect(0, 0, 1000, 800), rect(1000, 0, 1000, 800)].map(|rect| HudScreen {
        rect,
        focused: false,
        primary: false,
    });
    let focused = rect(1200, 100, 400, 300);
    hud_screen(&screens, Some(focused), None)
}

fn given_to(placement: HudPlacement) -> Option<Rect> {
    let given = Rc::new(Cell::new(None));
    let hud = Hud::from_surface(Box::new(Surface {
        placement,
        given: Rc::clone(&given),
    }));
    let strategy =
        HudNotificationStrategy::new(Rc::new(RefCell::new(Some(hud))), area_of_the_focused_window);
    strategy
        .try_deliver(
            "Tessera",
            &HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Tall"),
        )
        .expect("the HUD exists");
    given.get()
}

#[test]
fn a_surface_that_places_itself_gets_the_area_of_the_focused_windows_output() {
    assert_eq!(
        given_to(HudPlacement::Surface),
        Some(rect(1000, 0, 1000, 800))
    );
}

#[test]
fn a_surface_the_window_manager_places_gets_the_area_of_the_focused_windows_output() {
    assert_eq!(
        given_to(HudPlacement::WindowManager(CARD)),
        Some(rect(1000, 0, 1000, 800))
    );
}
