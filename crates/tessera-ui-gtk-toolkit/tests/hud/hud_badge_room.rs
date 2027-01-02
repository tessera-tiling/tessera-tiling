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

/// Clicks inside the card, which the window below does not take, then beside the badge and on
/// its outer half, which it takes.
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
    // The card first: a press on the window below raises it over the card.
    presses.set(0);
    let inside = root(middle, at.card.y() + 4);
    support::click_root(inside.0, inside.1);
    assert_eq!(
        presses.get(),
        0,
        "{name}: a click on the card is the card's"
    );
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

fn card_with_a_button() -> Card {
    Card {
        title: "Desk".into(),
        placed: 0,
        total: 1,
        lines: vec!["Mail".into()],
        action: Some("Try again".into()),
        close: Some("Close".into()),
        speak: true,
    }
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
        let card = card_with_a_button();
        hud.show(&card.tree());
        support::spin(SETTLE);
        check("card", hud.window(), &presses);
        hud.destroy();
        below.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_uncomposited_badge_shape_survives_resize_and_a_second_card() {
    use x11rb::protocol::shape::{ConnectionExt as _, SK};

    const TEST: &str = "the_uncomposited_badge_shape_survives_resize_and_a_second_card";
    if !test_env::require_profile(TEST, &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let display = gtk4::gdk::Display::default().expect("a display");
        assert!(
            !display.is_composited(),
            "the test requires an uncomposited desktop"
        );
        let app = support::application("app.tesseratiling.test.hud_bounding_shape");
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        hud.input()
            .expect("card input")
            .bind(std::sync::Arc::new(|_| {}));
        hud.place_within(crate::work_area());
        let window = hud.window();
        let (x11, _) = x11rb::connect(Some(display.name().as_str())).expect("the X display");
        let shape = || {
            let at = place(window);
            let id = support::x11_window_id(window)
                .parse()
                .expect("the window id");
            let contains = |kind, x, y| {
                x11.shape_get_rectangles(id, kind)
                    .expect("query X Shape")
                    .reply()
                    .expect("read X Shape")
                    .rectangles
                    .iter()
                    .any(|r| {
                        let (left, top) = (i32::from(r.x), i32::from(r.y));
                        (left..left + i32::from(r.width)).contains(&x)
                            && (top..top + i32::from(r.height)).contains(&y)
                    })
            };
            let scale = window.scale_factor();
            let x = (at.badge.x() + at.badge.width() as i32 / 2) * scale;
            let y = (at.badge.y() + at.badge.height() as i32 / 4) * scale;
            let card_y = at.card.y() * scale;
            assert!(y < card_y, "the badge crosses the top edge");
            assert!(contains(SK::BOUNDING, x, y), "the outer badge is visible");
            assert!(!contains(SK::INPUT, x, y), "the outer badge takes no click");
            assert!(
                !contains(
                    SK::BOUNDING,
                    (at.card.x() + at.card.width() as i32 - 2) * scale,
                    y
                ),
                "the room is clear"
            );
            assert!(
                contains(SK::INPUT, x, card_y + scale),
                "the card takes input"
            );
        };
        let mut card = card_with_a_button();
        hud.show(&card.tree());
        support::spin(SETTLE);
        shape();
        let first = window.width();
        window.set_resizable(true);
        window.set_default_size(first + 40, window.height());
        support::spin(SETTLE);
        assert!(window.width() > first, "the test resized the live window");
        shape();
        window.set_resizable(false);
        card.title = "A different working set and a larger window".into();
        hud.show(&card.tree());
        support::spin(SETTLE);
        shape();
        hud.destroy();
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

const REGION_CHILD: &str = "TESSERA_BADGE_REGION_CHILD";

/// The last input region the client named in a log of `WAYLAND_DEBUG`: its rectangles.
fn last_input_region(log: &str) -> Option<Vec<String>> {
    let (before, named) = log.rsplit_once(".set_input_region(wl_region#")?;
    let id = named.split_once(')')?.0;
    let made = before.rfind(&format!("create_region(new id wl_region#{id})"))?;
    let add = format!("wl_region#{id}.add(");
    Some(
        before[made..]
            .lines()
            .filter_map(|line| Some(line.split_once(&add)?.1.trim_end_matches(')').to_owned()))
            .collect(),
    )
}

/// A test cannot click at a place under Wayland, so it reads what the compositor received: a
/// click outside the input region of a surface belongs to the window below.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn on_wayland_only_a_card_with_a_button_takes_a_click_and_never_its_room() {
    const TEST: &str = "on_wayland_only_a_card_with_a_button_takes_a_click_and_never_its_room";
    if !test_env::require_profile(TEST, &["gnome-wayland"]) {
        return;
    }
    if let Ok(button) = std::env::var(REGION_CHILD) {
        support::synced(move || {
            let app = support::application("app.tesseratiling.test.hud_badge_region");
            let hud = GtkHud::with_options(
                &app,
                DrawnValues::DEFAULT,
                Duration::from_secs(60),
                &Localizer::with_locale("en"),
            );
            hud.place_within(crate::work_area());
            if button == "yes" {
                let input = hud.input().expect("a card takes a press");
                input.bind(std::sync::Arc::new(|_| {}));
                hud.show(&card_with_a_button().tree());
            } else {
                support::show_text(&hud, "Mail");
            }
            support::spin(SETTLE);
            let over = hud.window().child().and_downcast::<gtk4::Overlay>();
            let card = over.and_then(|over| over.child()).expect("the card");
            let card = support::bounds_in(&card, hud.window().upcast_ref());
            assert!(card.y() > 0, "the badge has room above the card");
            println!(
                "CARD {}, {}, {}, {}",
                card.x(),
                card.y(),
                card.width(),
                card.height()
            );
            hud.destroy();
        });
        return;
    }
    for button in ["yes", "no"] {
        let output = Command::new(std::env::current_exe().expect("the test program"))
            .args(["--exact", &crate::child::exact_name(module_path!(), TEST)])
            .args(["--ignored", "--nocapture"])
            .env(REGION_CHILD, button)
            .env("WAYLAND_DEBUG", "client")
            .output()
            .expect("the child runs");
        crate::child::assert_ran_one_test(&output, "the card");
        let out = String::from_utf8_lossy(&output.stdout);
        let card = out
            .lines()
            .find_map(|line| Some(line.split_once("CARD ")?.1.to_owned()))
            .expect("the child names the card");
        let expected = if button == "yes" { vec![card] } else { vec![] };
        let region = last_input_region(&String::from_utf8_lossy(&output.stderr));
        assert_eq!(region, Some(expected), "a card with a button: {button}");
    }
}
