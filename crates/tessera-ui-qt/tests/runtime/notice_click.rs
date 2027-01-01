// SPDX-License-Identifier: GPL-3.0-or-later
//! KWin's own pointer on the notice cards in their layer surface, with another window in use.

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use tessera_app_test_support::undo_input::KwinPointer;
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::HudHost;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::shim;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, CreateWindowAux, WindowClass};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

#[path = "../support/notice_press.rs"]
mod notice_press;

use crate::support;

crate::support::qt_tests! {
    /// Red when a click on a button runs nothing, the wrong action or two, when a click on the
    /// text runs one or closes the card, and when a card takes the focus of the window in use.
    fn only_the_buttons_of_a_notice_act_and_the_window_in_use_keeps_the_focus() {
        let (desktop, screen) = RustConnection::connect(None).expect("XWayland");
        let screen = &desktop.setup().roots[screen];
        let in_use = desktop.generate_id().expect("an id");
        desktop
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT, in_use, screen.root, 0, 0, 400, 300, 0,
                WindowClass::INPUT_OUTPUT, screen.root_visual,
                &CreateWindowAux::new().background_pixel(screen.white_pixel),
            )
            .expect("a window");
        desktop.map_window(in_use).expect("a shown window");
        desktop.sync().expect("the X server");

        let runtime = QtRuntime::new("en", SchemeChoice::System).expect("Qt starts");
        shim::process_events(Duration::from_secs(1));
        let at = desktop
            .translate_coordinates(in_use, screen.root, 200, 150)
            .expect("a window")
            .reply()
            .expect("a place");
        let pointer = RefCell::new(KwinPointer::start());
        pointer.borrow_mut().click_at(at.dst_x.into(), at.dst_y.into());
        let focus = || {
            let focus = desktop.get_input_focus().expect("a focus").reply();
            focus.expect("a reply").focus
        };
        assert!(support::until(|| focus() == in_use), "KWin never gave the focus to the window");

        let hud = runtime.create_hud(
            Duration::from_secs(60),
            Arc::new(Localizer::with_locale("en")),
            DrawnValues::DEFAULT,
        );
        hud.place_within(Rect::new(0, 0, 800, 600).expect("a work area"));
        notice_press::assert_notice_clicks(
            hud.as_ref(),
            || {
                // The compositor makes a new surface for each card.
                shim::process_events(Duration::from_millis(600));
                assert_eq!(focus(), in_use, "a card took the focus");
            },
            |root, (x, y)| {
                let place = |property: &str| -> f64 {
                    let text = root.text_of("hud", property).expect("a property");
                    text.parse().expect("a number")
                };
                pointer.borrow_mut().click_at(
                    (place("placeLeft") + x) as i32,
                    (place("placeTop") + y) as i32,
                );
            },
        );
        hud.destroy();
    }
}
