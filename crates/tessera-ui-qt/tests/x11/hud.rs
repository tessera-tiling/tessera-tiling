// SPDX-License-Identifier: GPL-3.0-or-later
//! What stays UNRUN the move by the composition root itself (`tessera-app`), the stacking on
//! a compositor other than xfwm4, and a layer-shell surface on a live KWin Wayland.

use crate::{support, x11};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::hud::{CardContent, load_window};
use tessera_ui_qt::platform::shim;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt;
use x11rb::rust_connection::RustConnection;

fn line(title: &str) -> String {
    CardContent {
        title: title.to_owned(),
        ..CardContent::default()
    }
    .json()
}

crate::support::qt_tests! {
    fn the_session_picks_the_plain_window_on_x11() {
        assert_eq!(shim::platform_name().as_deref(), Some("xcb"));
        let root = support::track(load_window(&DrawnValues::DEFAULT)).expect("the HUD window loads");
        assert!(
            !root.has_layer_shell(),
            "an X11 session must not get the layer-shell overlay"
        );
    }

    fn the_shown_card_is_an_x_window_of_the_reported_size() {
        let root = support::track(load_window(&DrawnValues::DEFAULT)).expect("the HUD window loads");
        assert!(root.invoke_text("present", &line("Layout: columns"), 5000));
        support::settle();
        let id = root.window_id();
        assert_ne!(id, 0, "a shown window has an X window id to place");
        let pixel = |property: &str| {
            root.text_of("hud", property)
                .and_then(|text| text.parse::<f64>().ok())
                .map_or(0, |value| value.round() as u32)
        };
        let (width, height) = x11::geometry(id);
        assert_eq!(
            (width, height),
            (pixel("pixelWidth"), pixel("pixelHeight")),
            "the size the composition root places by differs from the X window"
        );
        root.invoke("dismiss");
    }

    fn the_card_is_a_frameless_window_kept_above_the_others() {
        let root = support::track(load_window(&DrawnValues::DEFAULT)).expect("the HUD window loads");
        assert!(root.invoke_text("present", &line("Above"), 5000));
        support::settle();
        let id = root.window_id();
        assert_ne!(id, 0);
        let kind = x11::xprop(id, "_NET_WM_WINDOW_TYPE");
        assert!(
            kind.contains("_NET_WM_WINDOW_TYPE_UTILITY"),
            "the window is not a tool window: {kind}"
        );
        // `_MOTIF_WM_HINTS = flags, functions, decorations, input mode, status`: the
        // decorations flag (0x2) is set and the decorations field is 0, no frame.
        let hints = x11::xprop(id, "_MOTIF_WM_HINTS");
        let fields: Vec<&str> = hints
            .split('=')
            .nth(1)
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .collect();
        assert!(
            fields.first() == Some(&"0x2") && fields.get(2) == Some(&"0x0"),
            "the window asks for decorations: {hints}"
        );
        // The hint a window manager honours: `_NET_WM_STATE_ABOVE` is set by the manager once the
        // window maps, so wait for it.
        assert!(
            support::until(|| x11::xprop(id, "_NET_WM_STATE").contains("_NET_WM_STATE_ABOVE")),
            "the window is not kept above: {}",
            x11::xprop(id, "_NET_WM_STATE")
        );
        root.invoke("dismiss");
    }

    /// A press held on the button of the card leaves the keyboard with the window in use, for two
    /// cards in a row, and its release runs the action.
    fn a_press_on_the_card_does_not_take_the_focus() {
        use tessera_ui::hud::{Hud, HudNotice, HudSurface, NoticeAction};
        use tessera_ui::toolkit::component::TextRef;
        use tessera_ui::tray::TrayAction;

        let xdotool = |args: &[&str]| {
            let output = std::process::Command::new("xdotool")
                .args(args)
                .output()
                .expect("xdotool runs");
            assert!(output.status.success(), "xdotool {args:?}: {}", output.status);
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        };
        let focus = || (xdotool(&["getwindowfocus", "-f"]), xdotool(&["getactivewindow"]));
        let en = tessera_i18n::Localizer::with_locale("en");
        let problem = Hud::tree(&HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Problem").with_actions(
            NoticeAction {
                label: TextRef::verbatim("Open"),
                action: TrayAction::OpenPreferences,
            },
            None,
            &en,
        ));
        let (_state, in_use) = crate::window::open("en", |_| Ok(()));
        let hud = tessera_ui_qt::hud::QtHud::detached(
            std::time::Duration::from_secs(8),
            std::sync::Arc::new(en),
            DrawnValues::DEFAULT,
        );
        let (pressed, actions) = std::sync::mpsc::channel();
        hud.input().expect("the card hears a press").bind(std::sync::Arc::new(move |action| {
            let _ = pressed.send(action);
        }));
        hud.place_within(tessera_core::geometry::Rect::new(0, 0, 800, 600).expect("a work area"));
        for card in ["first card", "second card"] {
            xdotool(&["windowfocus", "--sync", &in_use.window_id().to_string()]);
            support::settle();
            let before = focus();
            hud.show(&problem);
            support::settle();
            let root = support::track(shim::top_window("hud")).expect("the HUD window is loaded");
            let id = root.window_id();
            let [left, top, width, height] =
                root.item_rect("hudButton0").expect("the card has a button");
            let window: f64 = root
                .text_of("hud", "width")
                .and_then(|text| text.parse().ok())
                .expect("the card has a width");
            let scale = f64::from(x11::geometry(id).0) / window;
            let middle = |start: f64, size: f64| ((start + size / 2.0) * scale).round().to_string();
            xdotool(&[
                "mousemove",
                "--window",
                &id.to_string(),
                &middle(left, width),
                &middle(top, height),
            ]);
            support::settle();
            xdotool(&["mousedown", "1"]);
            support::settle();
            let held = focus();
            xdotool(&["mouseup", "1"]);
            support::settle();
            assert_eq!(held, before, "{card}: the held press took the focus");
            assert_eq!(focus(), before, "{card}: the press took the focus");
            assert_eq!(actions.try_recv(), Ok(TrayAction::OpenPreferences), "{card}");
            assert_eq!(root.text_of("hud", "visible").as_deref(), Some("false"), "{card}");
        }
        use tessera_ui::working_set::{Card, CardEvent};
        let before = focus();
        let progress = Card {
            title: "Desk".into(), placed: 0, total: 1, lines: vec![],
            action: Some("Cancel".into()), close: None, speak: true,
        };
        hud.show(&progress.tree());
        support::settle();
        assert_eq!(focus(), before);
        let root = shim::top_window("hud").expect("session card");
        assert!(root.invoke_text("clickButton", "Cancel", 0));
        support::settle();
        assert_eq!(actions.try_recv(), Ok(TrayAction::SessionCard(CardEvent::Cancel)));
        assert_eq!(focus(), before);
        hud.destroy();
        assert!(in_use.set_bool("visible", false));
        support::settle();
    }

    /// The card with a button takes the mouse; the clear room around it and the half of the badge
    /// over it do not. The X server names the window a click there reaches.
    fn only_the_card_takes_the_mouse() {
        use crate::support::badge;
        use tessera_ui::hud::{Hud, HudNotice, HudSurface, NoticeAction};
        use tessera_ui::toolkit::component::TextRef;
        use tessera_ui::tray::TrayAction;

        let en = tessera_i18n::Localizer::with_locale("en");
        let notice = Hud::tree(&HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Problem").with_actions(
            NoticeAction {
                label: TextRef::verbatim("Open"),
                action: TrayAction::OpenPreferences,
            },
            None,
            &en,
        ));
        let hud = tessera_ui_qt::hud::QtHud::detached(
            std::time::Duration::from_secs(8),
            std::sync::Arc::new(en),
            DrawnValues::DEFAULT,
        );
        hud.place_within(tessera_core::geometry::Rect::new(0, 0, 800, 600).expect("a work area"));
        hud.show(&notice);
        let root = support::track(shim::top_window("hud")).expect("the HUD window is loaded");
        assert!(root.set_text("hud", "lessMotion", "true"));
        hud.show(&notice);
        support::settle();
        let shown = badge::drawn(root);
        let id = root.window_id() as u32;
        let scale = f64::from(x11::geometry(root.window_id()).0) / f64::from(shown.window.width());
        let (conn, screen) = RustConnection::connect(None).expect("the X display");
        let desktop = conn.setup().roots[screen].root;
        let takes = |x: i32, y: i32| {
            let pixel = |at: i32| (f64::from(at) * scale).round() as i16;
            conn.warp_pointer(x11rb::NONE, id, 0, 0, 0, 0, pixel(x), pixel(y)).expect("a pointer");
            // The windows that hold the pointer, from the desktop down.
            let under = |window: u32| {
                let child = conn.query_pointer(window).expect("a pointer").reply().expect("a reply").child;
                (child != x11rb::NONE).then_some(child)
            };
            std::iter::successors(under(desktop), |window| under(*window)).any(|window| window == id)
        };
        let (card, mark) = (shown.card, shown.badge);
        let middle = card.x() + card.width() as i32 / 2;
        assert!(takes(middle, card.y() + 4), "the card");
        assert!(takes(mark.x() + 20, card.y() + 4), "the badge inside the card");
        assert!(!takes(mark.x() + 20, card.y() - 4), "the badge over the card");
        assert!(!takes(middle, card.y() - 4), "the room over the card");
        assert!(!takes(card.x() - 4, card.y() + 20), "the room beside the card");
        hud.destroy();
    }

    /// The Preferences window is an ordinary window: the core gives only the HUD the stacking
    /// above, so the manager never sets `_NET_WM_STATE_ABOVE` on it (the window is shown, and
    /// the HUD test above proves the manager sets that state when the hint is asked for).
    fn the_preferences_window_is_not_kept_above_the_others() {
        use tessera_ui::stacking::Stacking;
        use tessera_ui::toolkit::id::Surface;
        assert_eq!(Surface::Preferences.stacking(), Stacking::Normal);
        let (_state, root) = crate::window::open("pt-BR", |_| Ok(()));
        let id = root.window_id();
        assert_ne!(id, 0);
        support::settle();
        let state = x11::xprop(id, "_NET_WM_STATE");
        assert!(
            !state.contains("_NET_WM_STATE_ABOVE"),
            "the Preferences window is kept above: {state}"
        );
        assert!(root.set_bool("visible", false));
        support::settle();
    }
}
