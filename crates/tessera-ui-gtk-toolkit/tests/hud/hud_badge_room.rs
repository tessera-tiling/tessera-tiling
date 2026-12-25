// SPDX-License-Identifier: GPL-3.0-or-later
//! The room around a card with a button and around the shortcuts panel, where half of the badge
//! stands: one sees the window below through it, and that window takes the click.
//!
//! With `TESSERA_HUD_CAPTURE_DIR` the card and the panel are also saved as PNGs.

use std::cell::Cell;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::hud::HudSurface;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::working_set::Card;
use tessera_ui::{AppLifecycle, HudHost};
use tessera_ui_gtk_toolkit::{GtkHud, GtkRuntimeAdapter, preferences::PlainLook};

use crate::{support, test_env};

const DESKTOP: [u8; 3] = [0x60, 0x90, 0xc0];
const SETTLE: Duration = Duration::from_millis(1500);

/// A plain window under everything, and how many presses it took.
fn desktop() -> (gtk4::Window, Rc<Cell<u32>>) {
    let provider = gtk4::CssProvider::new();
    let [red, green, blue] = DESKTOP;
    provider.load_from_string(&format!(
        "window.desktop {{ background: rgb({red}, {green}, {blue}); }}"
    ));
    let window = gtk4::Window::builder()
        .decorated(false)
        .default_width(1920)
        .default_height(1080)
        .css_classes(["desktop"])
        .build();
    gtk4::style_context_add_provider_for_display(
        &WidgetExt::display(&window),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let presses = Rc::new(Cell::new(0));
    let click = gtk4::GestureClick::new();
    let count = Rc::clone(&presses);
    click.connect_pressed(move |_, _, _, _| count.set(count.get() + 1));
    window.add_controller(click);
    window.present();
    support::spin(SETTLE);
    (window, presses)
}

/// Where a window stands on the root, and its badge and card in it.
struct Place {
    origin: (u32, u32),
    badge: tessera_core::geometry::Rect,
    card: tessera_core::geometry::Rect,
}

fn place(window: &gtk4::Window) -> Place {
    let over = window
        .child()
        .and_downcast::<gtk4::Overlay>()
        .expect("the card and its badge");
    let whole = window.upcast_ref();
    let badge = support::descendants(whole)
        .into_iter()
        .find(|widget| widget.is::<gtk4::Image>())
        .expect("the badge");
    Place {
        origin: support::origin(support::x11_window_id(window)),
        badge: support::bounds_in(&badge, whole),
        card: support::bounds_in(&over.child().expect("the card"), whole),
    }
}

/// Clicks beside the badge and on its outer half, which the window below takes, then inside the
/// card, which it does not.
fn check(name: &str, window: &gtk4::Window, presses: &Cell<u32>) {
    let at = place(window);
    let (x, y) = at.origin;
    let root = |dx: i32, dy: i32| (x.strict_add_signed(dx), y.strict_add_signed(dy));
    let (left, top) = (at.badge.x(), at.badge.y());
    let half = at.badge.width() as i32 / 2;
    if let Some(dir) = std::env::var_os("TESSERA_HUD_CAPTURE_DIR") {
        let (width, height) = (window.width() as u32, window.height() as u32);
        let status = Command::new("import")
            .args(["-window", "root", "-crop"])
            .arg(format!("{width}x{height}+{x}+{y}"))
            .arg("+repage")
            .arg(std::path::Path::new(&dir).join(format!("badge-{name}.png")))
            .status()
            .expect("import runs");
        assert!(status.success(), "the capture is saved");
    }
    let seen = |(x, y): (u32, u32)| support::capture(x, y, 1, 1);
    assert_eq!(seen(root(1, 1)), DESKTOP, "{name}: the room is see-through");
    let outer = root(left + half, top + half / 2);
    assert_ne!(seen(outer), DESKTOP, "{name}: the badge is over the edge");

    let middle = at.card.x() + at.card.width() as i32 / 2;
    presses.set(0);
    support::click_root(
        root(middle, at.card.y() - 4).0,
        root(middle, at.card.y() - 4).1,
    );
    assert_eq!(
        presses.get(),
        1,
        "{name}: a click over the card is the desktop's"
    );
    support::click_root(outer.0, outer.1);
    assert_eq!(
        presses.get(),
        2,
        "{name}: the outer half of the badge takes no click"
    );
}

fn composited(test: &str) -> bool {
    if !test_env::require_profile(test, &["x11", "x11-xfwm4-compositor", "all"]) {
        return false;
    }
    let display = gtk4::gdk::Display::default().expect("a display");
    if !display.is_composited() {
        test_env::skip(
            test,
            "a display without a compositor has no see-through room",
        );
        return false;
    }
    true
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_click_in_the_room_of_a_card_with_a_button_reaches_the_window_below() {
    const TEST: &str = "a_click_in_the_room_of_a_card_with_a_button_reaches_the_window_below";
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        if !composited(TEST) {
            return;
        }
        let app = support::application("app.tesseratiling.test.hud_badge_room");
        let (below, presses) = desktop();
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        let input = hud.input().expect("a card takes a press");
        input.bind(std::sync::Arc::new(|_| {}));
        hud.place_within(crate::work_area());
        let card = Card {
            title: "Desk".into(),
            placed: 0,
            total: 1,
            lines: vec!["Mail".into()],
            action: Some("Try again".into()),
            close: Some("Close".into()),
            speak: true,
        };
        hud.show(&card.tree());
        support::spin(SETTLE);
        check("card", hud.window(), &presses);
        // The card itself keeps its press.
        let at = place(hud.window());
        support::click_root(
            at.origin.0 + (at.card.x() + at.card.width() as i32 / 2) as u32,
            at.origin.1 + (at.card.y() + 4) as u32,
        );
        assert_eq!(presses.get(), 2, "a click on the card is the card's");
        hud.destroy();
        below.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_click_in_the_room_of_the_shortcuts_panel_reaches_the_window_below() {
    const TEST: &str = "a_click_in_the_room_of_the_shortcuts_panel_reaches_the_window_below";
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        if !composited(TEST) {
            return;
        }
        let runtime = GtkRuntimeAdapter::new(Rc::new(PlainLook::xfce()));
        runtime.register().expect("the test application registers");
        let (below, presses) = desktop();
        let mut guide = runtime.create_panel().expect("GTK has a panel");
        guide.show(&tessera_ui_test_support::conformance::guide::fixture(
            "dark",
        ));
        support::spin(SETTLE);
        let window = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|window| window.downcast::<gtk4::Window>().ok())
            .find(|window| window.is_visible() && *window != below)
            .expect("the panel");
        // The first press takes the activation away, which closes the panel.
        let at = place(&window);
        let (x, y) = at.origin;
        assert_eq!(support::capture(x + 1, y + 1, 1, 1), DESKTOP);
        let half = at.badge.width() / 2;
        support::click_root(
            x + at.badge.x() as u32 + half,
            y + at.badge.y() as u32 + half / 2,
        );
        assert_eq!(
            presses.get(),
            1,
            "the outer half of the badge takes no click"
        );
        guide.close();
        below.destroy();
    });
}
