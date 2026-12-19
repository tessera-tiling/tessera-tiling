// SPDX-License-Identifier: GPL-3.0-or-later
//! What stays UNRUN the move by the composition root itself (`tessera-app`), the stacking on
//! a compositor other than xfwm4, and a layer-shell surface on a live KWin Wayland.

use crate::{support, x11};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::hud::{CardContent, load_window};
use tessera_ui_qt::platform::shim;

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
        let root = load_window(&DrawnValues::DEFAULT).expect("the HUD window loads");
        assert!(
            !root.has_layer_shell(),
            "an X11 session must not get the layer-shell overlay"
        );
    }

    fn the_shown_card_is_an_x_window_of_the_reported_size() {
        let root = load_window(&DrawnValues::DEFAULT).expect("the HUD window loads");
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
        let root = load_window(&DrawnValues::DEFAULT).expect("the HUD window loads");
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
