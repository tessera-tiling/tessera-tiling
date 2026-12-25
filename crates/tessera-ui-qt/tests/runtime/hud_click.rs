// SPDX-License-Identifier: GPL-3.0-or-later
//! The mouse on the HUD card under KWin's own pointer: a press in the clear room of the window, or
//! on the half of the badge over the card, reaches the XWayland window below; the card keeps its own.

use std::sync::Arc;
use std::time::Duration;

use tessera_app_test_support::undo_input::KwinPointer;
use tessera_core::geometry::Rect;
use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::HudHost;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::hud::{Hud, HudNotice, NoticeAction};
use tessera_ui::toolkit::component::TextRef;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::TrayAction;
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::hud::{card_content, show_card};
use tessera_ui_qt::platform::shim;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ConnectionExt, CreateWindowAux, EventMask, WindowClass};
use x11rb::rust_connection::RustConnection;

/// Whether the window below hears a press; what it heard before is dropped first.
fn reaches_below(below: &RustConnection, pointer: &mut KwinPointer, (x, y): (i32, i32)) -> bool {
    while below.poll_for_event().expect("the X server").is_some() {}
    pointer.click_at(x, y);
    shim::process_events(Duration::from_millis(400));
    std::iter::from_fn(|| below.poll_for_event().expect("the X server"))
        .any(|event| matches!(event, Event::ButtonPress(_)))
}

crate::support::qt_tests! {
    fn a_press_beside_the_card_reaches_the_window_below() {
        let area = Rect::new(0, 0, 800, 600).expect("a work area");
        let (below, screen) = RustConnection::connect(None).expect("XWayland");
        let screen = &below.setup().roots[screen];
        let window = below.generate_id().expect("an id");
        below
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT, window, screen.root, 0, 0, 800, 600, 0,
                WindowClass::INPUT_OUTPUT, screen.root_visual,
                &CreateWindowAux::new()
                    .override_redirect(1)
                    .background_pixel(screen.white_pixel)
                    .event_mask(EventMask::BUTTON_PRESS),
            )
            .expect("a window");
        below.map_window(window).expect("a shown window");
        below.flush().expect("the X server");

        let runtime = QtRuntime::new("en", SchemeChoice::System).expect("Qt starts");
        let en = Localizer::with_locale("en");
        let notice = Hud::tree(&HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Problem").with_actions(
            NoticeAction {
                label: TextRef::verbatim("Open"),
                action: TrayAction::OpenPreferences,
            },
            None,
            &en,
        ));
        let drawn = DrawnValues::DEFAULT;
        let content = card_content(&notice, &en, &drawn);
        let hud = runtime.create_hud(Duration::from_secs(60), Arc::new(en), drawn);
        // A card nobody listens to takes no click at all, as a card without a button.
        let (pressed, actions) = std::sync::mpsc::channel();
        hud.input().expect("the card hears a press").bind(Arc::new(move |action| {
            let _ = pressed.send(action);
        }));
        hud.place_within(area);
        let mut pointer = KwinPointer::start();
        // The compositor makes a new surface for each card.
        for (direction, on_the_edge) in [
            (TextDirection::Ltr, false),
            (TextDirection::Ltr, true),
            (TextDirection::Rtl, false),
            (TextDirection::Rtl, true),
        ] {
            let card = format!("{direction:?}, on the edge: {on_the_edge}");
            hud.show(&notice);
            shim::process_events(Duration::from_secs(1));
            let root = shim::top_window("hud").expect("the HUD window");
            let real = |object: &str, property: &str| -> f64 {
                let text = root.text_of(object, property).expect("a property");
                text.parse().expect("a number")
            };
            let number = |object: &str, property: &str| real(object, property) as i32;
            // The lowest work area that holds the card puts its badge on the edge of the monitor.
            let height = if on_the_edge {
                number("card", "height") as u32 + drawn.hud.badge_outside
            } else {
                area.height()
            };
            let work = Rect::new(0, 0, area.width(), height).expect("a work area");
            show_card(root, &content, &drawn, direction, Some(work), 60_000);
            shim::process_events(Duration::from_secs(1));
            let left = number("hud", "placeLeft") + number("card", "x");
            let top = number("hud", "placeTop") + number("card", "y");
            assert_eq!(top == drawn.hud.badge_outside as i32, on_the_edge, "{card}: its place");
            let middle = left + number("card", "width") / 2;
            let mark = left + number("mark", "x") + number("mark", "width") / 2;
            let ratio = real("hud", "pixelWidth") / real("hud", "width");
            println!("{card}: card at {left},{top}, badge at {mark}, pixel ratio {ratio}");
            assert!(reaches_below(&below, &mut pointer, (20, 20)), "{card}: the probe");
            assert!(reaches_below(&below, &mut pointer, (middle, top - 8)), "{card}: over it");
            assert!(reaches_below(&below, &mut pointer, (mark, top - 8)), "{card}: the badge");
            assert!(reaches_below(&below, &mut pointer, (left - 8, top + 20)), "{card}: beside");
            assert!(!reaches_below(&below, &mut pointer, (middle, top + 6)), "{card}: the card");
            assert!(!reaches_below(&below, &mut pointer, (mark, top + 6)), "{card}: the badge in it");
            assert_eq!(actions.try_iter().count(), 0, "{card}: only the button acts");
            let [x, y, width, height] = root.item_rect("hudButton0").expect("a button");
            let button = (
                number("hud", "placeLeft") + (x + width / 2.0) as i32,
                number("hud", "placeTop") + (y + height / 2.0) as i32,
            );
            assert!(!reaches_below(&below, &mut pointer, button), "{card}: the button");
            assert_eq!(actions.try_recv(), Ok(TrayAction::OpenPreferences), "{card}: the button");
            shim::process_events(Duration::from_millis(300));
        }
        hud.destroy();
    }
}
