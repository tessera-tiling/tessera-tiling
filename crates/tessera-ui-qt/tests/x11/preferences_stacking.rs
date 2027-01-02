// SPDX-License-Identifier: GPL-3.0-or-later
//! The stacking contract through the Qt/X11 path (`hud.rs` is the model of this setup): a
//! Preferences window opens on the normal layer — the library maps nothing for it, so the
//! manager never sets `_NET_WM_STATE_ABOVE` — and the HUD above it — the library maps the
//! declared `Stacking::Above` to the window level Qt owns (`Qt::WindowStaysOnTopHint`) and the
//! manager sets `_NET_WM_STATE_ABOVE` on the shown card. The observed state is the proof: a
//! delivered hint is not an applied change.
//!
//! What stays UNRUN the move by the composition root itself (`tessera-app`), the stacking on
//! a compositor other than xfwm4, and a layer-shell surface on a live KWin Wayland.

use crate::{support, x11};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::hud::{CardContent, load_window};

fn line(title: &str) -> String {
    CardContent {
        title: title.to_owned(),
        ..CardContent::default()
    }
    .json()
}

crate::support::qt_tests! {
    /// A Preferences window opens on the normal layer and the HUD above it: the two surfaces
    /// `tessera-ui` declares (`Stacking::Normal`, `Stacking::Above`), realized by the Qt/X11
    /// path and read back from the window manager's state.
    fn a_preferences_window_opens_on_the_normal_layer_and_the_hud_above_it() {
        let (_state, root) = crate::window::open("en", |_| Ok(()));
        let id = root.window_id();
        assert_ne!(id, 0, "a shown window has an X window id");
        support::settle();
        let state = x11::xprop(id, "_NET_WM_STATE");
        assert!(
            !state.contains("_NET_WM_STATE_ABOVE"),
            "the preferences window is kept above: {state}"
        );
        // Hidden before the HUD loads: a window still shown races its render thread.
        assert!(root.set_bool("visible", false));
        support::settle();

        let root = support::track(load_window(&DrawnValues::DEFAULT)).expect("the HUD window loads");
        assert!(root.invoke_text("present", &line("Layout: columns"), 5000));
        support::settle();
        let id = root.window_id();
        assert_ne!(id, 0);
        // The hint a window manager honours: `_NET_WM_STATE_ABOVE` is set by the manager once
        // the window maps, so wait for it.
        assert!(
            support::until(|| x11::xprop(id, "_NET_WM_STATE").contains("_NET_WM_STATE_ABOVE")),
            "the HUD is not kept above: {}",
            x11::xprop(id, "_NET_WM_STATE")
        );
        root.invoke("dismiss");
    }
}
