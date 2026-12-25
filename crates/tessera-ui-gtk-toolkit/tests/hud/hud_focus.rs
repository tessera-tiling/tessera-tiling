// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD announces over the session and never takes the keyboard focus from
//! the window the user types in.
//!
//! An announcement is feedback, not a window the user works in: the next
//! keystroke has to land where the user left it (WCAG 3.2.1, 3.2.2).
//!
//! The HUD also has to be seen: an announcement over a window that appeared
//! meanwhile must land above it, and it must survive the hide the auto-hide
//! timeout performs before the next announcement.
//!
//! Needs a display with a window manager: the `x11` live session runs `cargo test -p
//! tessera-ui-gtk --test hud hud_focus:: -- --test-threads=1`.

use crate::support;
use crate::test_env;

use std::process::Command;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::hud::HudSurface;
use tessera_ui::panel::PanelEvent;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{AppLifecycle, HudHost};
use tessera_ui_gtk_toolkit::{GtkHud, GtkRuntimeAdapter, preferences::PlainLook};

/// The plain windows a test opens beside the HUD. They live on the display every other test
/// of the target shares, so they are destroyed when the test ends, even when it fails: a
/// window left behind covers the card a later capture reads.
#[derive(Default)]
struct Opened(Vec<gtk4::Window>);

impl Opened {
    fn open(&mut self, title: &str) -> gtk4::Window {
        let window = gtk4::Window::builder().title(title).build();
        self.0.push(window.clone());
        window
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        for window in &self.0 {
            window.destroy();
        }
    }
}

/// The X11 window id of `window`.
fn xid(window: &gtk4::Window) -> u64 {
    window
        .surface()
        .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
        .expect("the window sits on an X11 surface")
        .xid()
}

/// Gives the keyboard to `window` the way the pointer does, and waits until the
/// toolkit reports it active.
fn take_keyboard(window: &gtk4::Window) {
    let status = Command::new("xdotool")
        .args(["windowfocus", &xid(window).to_string()])
        .status()
        .expect("xdotool is required to move the keyboard focus");
    assert!(status.success(), "xdotool windowfocus failed");
    assert!(
        support::wait_until(|| window.is_active()),
        "the window takes the keyboard focus"
    );
}

/// The managed windows in bottom-to-top stacking order, from
/// `_NET_CLIENT_LIST_STACKING` (xfwm4 4.20.0 `src/stacking.c:431`).
fn stacking_order() -> Vec<u64> {
    let output = Command::new("xprop")
        .args(["-root", "_NET_CLIENT_LIST_STACKING"])
        .output()
        .expect("xprop reads the stacking order");
    let text = String::from_utf8_lossy(&output.stdout);
    let mut ids = Vec::new();
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at..].starts_with(b"0x") {
            let end = at
                + 2
                + bytes[at + 2..]
                    .iter()
                    .take_while(|byte| byte.is_ascii_hexdigit())
                    .count();
            let id = u64::from_str_radix(&text[at + 2..end], 16)
                .unwrap_or_else(|_| panic!("xprop reports a window id: {text}"));
            ids.push(id);
            at = end;
        } else {
            at += 1;
        }
    }
    ids
}

/// Where `window` sits in the stacking order, counted from the bottom.
fn stack_position(window: &gtk4::Window) -> usize {
    let id = xid(window);
    let order = stacking_order();
    order
        .iter()
        .position(|entry| *entry == id)
        .unwrap_or_else(|| panic!("the window manager manages the window: {order:?}"))
}

/// Reads the last hex number xprop prints for `property` of `id`.
fn xprop_hex(id: u64, property: &str) -> u64 {
    let output = Command::new("xprop")
        .args(["-id", &id.to_string(), property])
        .output()
        .expect("xprop reads the property");
    let text = String::from_utf8_lossy(&output.stdout);
    let hex = text
        .rsplit([' ', '='])
        .next()
        .unwrap_or_default()
        .trim()
        .trim_start_matches("0x");
    u64::from_str_radix(hex, 16).unwrap_or_else(|_| panic!("xprop reports {property}: {text}"))
}

/// The `_NET_WM_USER_TIME` of `window`, which the window manager reads when
/// the window is mapped (xfwm4 4.20.0 `src/netwm.c:1590-1599`). GDK keeps it
/// on the window named by `_NET_WM_USER_TIME_WINDOW`.
fn user_time(window: &gtk4::Window) -> u64 {
    let holder = xprop_hex(xid(window), "_NET_WM_USER_TIME_WINDOW");
    xprop_hex(holder, "_NET_WM_USER_TIME")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hud_announcements_never_take_the_keyboard_focus() {
    if !test_env::require_profile("hud_focus", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.hud_focus");
        let mut opened = Opened::default();

        // The HUD of the composition root: its window is built, never shown.
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        hud.place_within(crate::work_area());

        // The window the user types in.
        let victim = opened.open("victim");
        victim.set_default_size(200, 100);
        victim.present();
        support::settle_for(10, Duration::from_millis(10));
        take_keyboard(&victim);

        // The first announcement: the card appears, the keyboard stays where it is.
        support::show_text(&hud, "Layout: Tall");
        support::settle_for(60, Duration::from_millis(10));
        assert!(hud.window().is_visible(), "the HUD is on screen");
        assert!(hud.window().is_mapped(), "the HUD is mapped");
        assert!(
            victim.is_active(),
            "the first announcement took the keyboard focus"
        );

        // A window that opens while the announcement is on screen covers it.
        let cover = opened.open("cover");
        cover.set_default_size(200, 100);
        cover.present();
        support::settle_for(60, Duration::from_millis(10));
        assert!(
            stack_position(hud.window()) < stack_position(&cover),
            "the window that opened covers the announcement"
        );

        // The second announcement, with the HUD already on screen: it lands above
        // the window that covered it, and the keyboard stays where it is.
        take_keyboard(&victim);
        support::show_text(&hud, "Layout: Wide");
        support::settle_for(60, Duration::from_millis(10));
        assert!(hud.window().is_visible(), "the HUD is still on screen");
        assert!(hud.window().is_mapped(), "the HUD remains mapped");
        assert!(
            victim.is_active(),
            "the second announcement took the keyboard focus"
        );
        assert!(
            stack_position(hud.window()) > stack_position(&cover),
            "the announcement stayed under the window that covered it"
        );

        // The auto-hide timeout hides the HUD before the next announcement, so the
        // next one maps it again. The keyboard has to stay where it is across that
        // map: xfwm4 raises a newly mapped window without focusing it, because the
        // HUD asks for a zero user time (xfwm4 4.20.0 `src/focus.c:164-174`).
        hud.set_timeout(Duration::from_millis(150));
        support::show_text(&hud, "Layout: Medium");
        assert!(
            support::wait_until(|| !hud.window().is_visible()),
            "the HUD hides itself after its timeout"
        );
        assert!(!hud.window().is_mapped(), "the hidden HUD is still mapped");
        // The long timeout keeps the HUD on screen while the next announcement is
        // checked.
        hud.set_timeout(Duration::from_secs(30));
        take_keyboard(&victim);
        support::show_text(&hud, "Layout: Compact");
        support::settle_for(60, Duration::from_millis(10));
        assert!(hud.window().is_visible(), "the HUD is on screen again");
        assert!(hud.window().is_mapped(), "the HUD is mapped again");
        assert!(
            victim.is_active(),
            "the announcement after the auto-hide took the keyboard focus"
        );
        // The user time is what keeps the manager from focusing the remapped HUD,
        // and the manager reads it on the map (xfwm4 4.20.0 `src/netwm.c:1590-1599`),
        // so the hint has to survive the remap.
        assert_eq!(
            user_time(hud.window()),
            0,
            "the remapped HUD asks the manager not to focus it"
        );

        // The control: a plain toplevel does take the keyboard, so the
        // assertions above can fail.
        let plain = opened.open("plain");
        plain.present();
        support::settle_for(60, Duration::from_millis(10));
        assert!(
            !victim.is_active(),
            "the harness cannot see a window taking the keyboard"
        );

        hud.destroy();
    });
}

/// The states the window manager holds for `window`.
fn assert_unlisted(what: &str, window: &gtk4::Window) {
    let output = Command::new("xprop")
        .args(["-id", &xid(window).to_string(), "_NET_WM_STATE"])
        .output()
        .expect("xprop reads the states");
    let states = String::from_utf8_lossy(&output.stdout);
    for state in ["_NET_WM_STATE_SKIP_TASKBAR", "_NET_WM_STATE_SKIP_PAGER"] {
        assert!(states.contains(state), "{what} without {state}: {states}");
    }
}

/// A card and the panel come and go by themselves: they are no windows to choose from. The
/// panel still takes the keyboard, and Escape closes it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_taskbar_lists_neither_a_card_nor_the_panel_which_keeps_the_keyboard() {
    if !test_env::require_profile("unlisted", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.unlisted");
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        hud.place_within(crate::work_area());
        for text in ["Mail", "Music"] {
            support::show_text(&hud, text);
            support::settle_for(60, Duration::from_millis(10));
            assert_unlisted("the card", hud.window());
            // The next announcement maps the same window again.
            hud.window().set_visible(false);
        }
        hud.destroy();

        let runtime = GtkRuntimeAdapter::new(std::rc::Rc::new(PlainLook::xfce()));
        runtime.register().expect("the test application registers");
        let mut panel = runtime.create_panel().expect("GTK has a panel");
        panel.show(&tessera_ui_test_support::conformance::guide::fixture(
            "dark",
        ));
        support::settle_for(60, Duration::from_millis(10));
        let window = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|window| window.downcast::<gtk4::Window>().ok())
            .find(gtk4::Window::is_visible)
            .expect("the panel");
        assert_unlisted("the panel", &window);
        assert!(window.is_active(), "the panel takes the keyboard");
        let pressed = Command::new("xdotool")
            .args(["key", "Escape"])
            .status()
            .expect("xdotool presses a key");
        assert!(pressed.success());
        // The panel hands an event out once.
        let mut closed = false;
        assert!(
            support::wait_until(|| {
                closed |= matches!(panel.event(), Some(PanelEvent::Closed));
                closed
            }),
            "Escape closes the panel"
        );
        panel.close();
    });
}
