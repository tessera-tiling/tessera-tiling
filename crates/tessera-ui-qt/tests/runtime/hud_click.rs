// SPDX-License-Identifier: GPL-3.0-or-later
//! The mouse on the HUD card under KWin's own pointer: a press in the clear room of the window, or
//! on the half of the badge over the card, reaches the XWayland window below; the card keeps its own.

use std::sync::Arc;
use std::time::Duration;

use tessera_app_test_support::undo_input::KwinPointer;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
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

fn capture(root: shim::Root, name: &str) -> (usize, f64, Vec<u8>) {
    use std::io::BufReader;

    let scratch = tempfile::tempdir().expect("a capture directory");
    let path = scratch.path().join("card.png");
    assert!(root.grab_png(&path), "{name}: scene rendered");
    let decoder = png::Decoder::new(BufReader::new(
        std::fs::File::open(&path).expect("a capture"),
    ));
    let mut decoder = decoder.read_info().expect("a PNG");
    let mut pixels = vec![0; decoder.output_buffer_size().expect("PNG dimensions")];
    let info = decoder.next_frame(&mut pixels).expect("capture pixels");
    assert_eq!(
        info.color_type,
        png::ColorType::Rgba,
        "{name}: a clear scene needs alpha"
    );
    let window_width: f64 = root
        .text_of("hud", "width")
        .expect("HUD width")
        .parse()
        .expect("a number");
    let scale = f64::from(info.width) / window_width;
    (info.width as usize, scale, pixels)
}

fn check_clear_room(root: shim::Root, name: &str) {
    let (stride, scale, pixels) = capture(root, name);
    let [x, y, width, height] = root.item_rect("card").expect("the card");
    let alpha = |x: f64, y: f64| {
        let (x, y) = ((x * scale) as usize, (y * scale) as usize);
        pixels[4 * (y * stride + x) + 3]
    };
    assert_eq!(alpha(0.0, 0.0), 0, "{name}: the remote corner is clear");
    assert!(
        alpha(x + width / 2.0, y + height + 8.0) > 0,
        "{name}: the shadow is below the card"
    );
    assert_ne!(
        alpha(x + width / 2.0, y + height / 2.0),
        0,
        "{name}: the card is painted"
    );
}

fn contrast_samples(
    root: shim::Root,
    light: bool,
) -> tessera_ui_test_support::conformance::hud::PaintedHudContrast {
    use tessera_ui_test_support::conformance::hud::{PaintedHudContrast, painted_label_pair};
    let (stride, scale, pixels) = capture(root, "layout contrast");
    let paper = if light { 255 } else { 0 };
    let at = |x: usize, y: usize| {
        let i = 4 * (y * stride + x);
        let alpha = u32::from(pixels[i + 3]);
        std::array::from_fn(|c| {
            ((u32::from(pixels[i + c]) * alpha + paper * (255 - alpha) + 127) / 255) as u8
        })
    };
    let px = |n: f64| (n * scale) as usize;
    let [bx, by, bw, bh] = root.item_rect("hudButton0").expect("the button");
    let label = painted_label_pair(
        (px(by + bh / 4.0)..px(by + 3.0 * bh / 4.0))
            .flat_map(|y| (px(bx + bw / 8.0)..px(bx + 7.0 * bw / 8.0)).map(move |x| at(x, y))),
    );
    let [tx, ty, _, th] = root.item_rect("thumbnail").expect("the thumbnail");
    let frames: Vec<serde_json::Value> =
        serde_json::from_str(&root.text_of("thumbnail", "frames").expect("tile geometry"))
            .expect("tiles");
    let tile = frames
        .iter()
        .find(|tile| tile["main"].as_bool() == Some(true))
        .expect("the main tile");
    let n = |field| tile[field].as_f64().expect("a tile coordinate");
    let drawing = [
        at(
            px(tx + n("x") + n("w") / 2.0),
            px(ty + n("y") + n("h") / 2.0),
        ),
        at(px(tx + 1.0), px(ty + th / 2.0)),
    ];
    PaintedHudContrast { label, drawing }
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

        let runtime = QtRuntime::new("de", SchemeChoice::System).expect("Qt starts");
        let de = Localizer::with_locale("de");
        let layout = HudNotice::layout_card(LayoutId::Tall, Some("Arbeitsbereich"), Some(3), &de);
        let notice = Hud::tree(&layout.clone().with_actions(
            NoticeAction {
                label: TextRef::verbatim("Open"),
                action: TrayAction::OpenPreferences,
            },
            None,
            &de,
        ));
        let drawn = DrawnValues::DEFAULT;
        let content = card_content(&notice, &de, &drawn);
        let hud = runtime.create_hud(Duration::from_secs(60), Arc::new(de), drawn);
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
            show_card(&Default::default(), root, &content, &drawn, direction, Some(work), 60_000);
            shim::process_events(Duration::from_secs(1));
            for (label, expected) in [("message", layout.title.as_deref()), ("detail", layout.detail.as_deref())] {
                assert_eq!(root.text_of(label, "text").as_deref(), expected, "{card}: German {label}");
                let [x, y, width, height] = root.item_rect(label).expect("a rendered label");
                let [cx, cy, cw, ch] = root.item_rect("card").expect("a rendered card");
                assert!(real(label, "contentWidth") <= width + 1.0);
                assert!(real(label, "contentHeight") <= height + 1.0);
                assert!(x >= cx && y >= cy && x + width <= cx + cw + 1.0 && y + height <= cy + ch + 1.0, "{card}: {label} fits");
            }
            if !on_the_edge {
                check_clear_room(root, &card);
            }
            let left = number("hud", "placeLeft") + number("card", "x");
            let top = number("hud", "placeTop") + number("card", "y");
            assert_eq!(top == drawn.hud.badge_outside as i32, on_the_edge, "{card}: its place");
            let middle = left + number("card", "width") / 2;
            let badge = left + number("badge", "x") + number("badge", "width") / 2;
            let ratio = real("hud", "pixelWidth") / real("hud", "width");
            println!("{card}: card at {left},{top}, badge at {badge}, pixel ratio {ratio}");
            assert!(reaches_below(&below, &mut pointer, (20, 20)), "{card}: the probe");
            assert!(reaches_below(&below, &mut pointer, (middle, top - 8)), "{card}: over it");
            assert!(reaches_below(&below, &mut pointer, (badge, top - 8)), "{card}: the badge");
            assert!(reaches_below(&below, &mut pointer, (left - 8, top + 20)), "{card}: beside");
            assert!(!reaches_below(&below, &mut pointer, (middle, top + 6)), "{card}: the card");
            assert!(!reaches_below(&below, &mut pointer, (badge, top + 6)), "{card}: the badge in it");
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
        tessera_ui_test_support::conformance::hud::assert_painted_hud_contrast(|scheme, accent| {
            use tessera_ui::plugin::{notify_accent, notify_scheme};
            let dark = scheme.is_dark();
            notify_scheme(if dark { SchemeChoice::Dark } else { SchemeChoice::Light });
            notify_accent(Some(accent));
            hud.show(&notice);
            shim::process_events(Duration::from_secs(1));
            contrast_samples(shim::top_window("hud").expect("a card"), !dark)
        });
        tessera_ui::plugin::notify_accent(None);
        hud.destroy();
    }
}
