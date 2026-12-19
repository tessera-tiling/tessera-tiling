// SPDX-License-Identifier: GPL-3.0-or-later
//! `NativeWindow` promises device pixels: under a 2x scale the reported size is
//! twice the surface's application-pixel size.
//!
//! GDK_SCALE is read when the toolkit starts, so the assertion runs in a child
//! process that receives it; the parent never sets it. Needs an X11 display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test hud hud_device_pixels::`.

use crate::child;
use crate::support;
use crate::test_env;

use std::process::Command;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::hud::HudSurface;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::GtkHud;

const CHILD_ENV: &str = "TESSERA_HUD_DEVICE_PIXELS_CHILD";
const TEST_NAME: &str = "scaled_hud_reports_device_pixels";

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn scaled_hud_reports_device_pixels() {
    if std::env::var_os(CHILD_ENV).is_some() {
        return run_scaled_child();
    }
    if !test_env::require_profile("hud_device_pixels", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let output = Command::new(std::env::current_exe().expect("test binary path"))
            .args([
                "--exact",
                "--include-ignored",
                &child::exact_name(module_path!(), TEST_NAME),
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD_ENV, "1")
            .env("GDK_SCALE", "2")
            .output()
            .expect("the scaled child runs");
        child::assert_ran_one_test(&output, "the GDK_SCALE=2 child");
    });
}

fn run_scaled_child() {
    gtk4::init().expect("GTK display is available");
    let app = support::application("app.tesseratiling.test.hud_device_pixels");
    let hud = GtkHud::with_options(
        &app,
        DrawnValues::DEFAULT,
        Duration::from_secs(60),
        &Localizer::with_locale("en"),
    );
    hud.place_within(crate::work_area());
    support::show_text(&hud, "device pixels");

    let mut native = None;
    let found = support::wait_until_within(Duration::from_secs(5), || {
        native = HudSurface::placement(&hud).window();
        native.is_some()
    });
    assert!(found, "the HUD never received an X11 surface");
    let native = native.expect("found above");

    // The surface takes the announced size on the next layout; the reported
    // size is the one it settles at (hud_native_window_size.rs).
    support::pump_for(Duration::from_millis(500));
    let surface = hud
        .window()
        .surface()
        .expect("a presented HUD has a surface");
    assert_eq!(
        surface.scale_factor(),
        2,
        "GDK_SCALE=2 must reach the toolkit"
    );
    assert_eq!(native.width, 2 * surface.width() as u32);
    assert_eq!(native.height, 2 * surface.height() as u32);
    hud.destroy();
}
