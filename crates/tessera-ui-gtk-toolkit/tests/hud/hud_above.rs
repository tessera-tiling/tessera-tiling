// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD realizes the stacking its surface declares: on X11 it names its window to the
//! composition root's `WindowStacking` port before and after an announcement maps it, and the
//! port is never asked about anything else (the Preferences window declares `Normal`).
//!
//! Needs a display with a window manager: the `x11` live session runs `cargo test -p
//! tessera-ui-gtk --test hud hud_above:: -- --test-threads=1`.

use crate::support;
use crate::test_env;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice};
use tessera_ui::stacking::StackingOutcome;
use tessera_ui::{AppLifecycle, HudHost};
use tessera_ui_gtk_toolkit::{GtkRuntimeAdapter, preferences::PlainLook};
use tessera_ui_test_support::adapters::RecordingStacking;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hud_asks_the_port_to_keep_its_window_above_on_every_map() {
    if !test_env::require_profile("hud_above", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let runtime = GtkRuntimeAdapter::new(Rc::new(PlainLook));
        runtime.register().expect("the application registers");
        let stacking = Rc::new(RecordingStacking::new(StackingOutcome::Applied));
        runtime.set_window_stacking(stacking.clone());
        let hud = runtime.create_hud(
            Duration::from_secs(60),
            Arc::new(Localizer::with_locale("en")),
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        );
        hud.place_within(crate::work_area());

        hud.show(&Hud::tree(&HudNotice::from("Layout: Tall".to_owned())));
        support::settle_for(60, Duration::from_millis(10));
        let first = stacking.calls();
        assert_eq!(
            first.len(),
            2,
            "one request on each side of the map: {first:?}"
        );
        assert!(first[0].is_some(), "the request names the X11 window");

        // A second announcement withdraws and maps the window again: it asks again.
        hud.show(&Hud::tree(&HudNotice::from("Layout: Wide".to_owned())));
        support::settle_for(60, Duration::from_millis(10));
        assert_eq!(stacking.calls(), [first[0]; 4]);
        hud.destroy();
    });
}
