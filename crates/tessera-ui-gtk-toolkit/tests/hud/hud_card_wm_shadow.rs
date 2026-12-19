// SPDX-License-Identifier: GPL-3.0-or-later
//! The rounded HUD card under the compositor of xfwm4, the one most Xfce
//! desktops run: its shadow must fade out inside the window, with no square
//! behind the round card.
//!
//! GTK paints the card's shadow only inside the window. A window as large as
//! the card clipped the shadow at its edge, and what was left of it filled the
//! transparent corners of the card with a straight-cornered grey rectangle
//! (213 and 183 against a 224 desktop). The card now sits in a transparent
//! margin that holds the shadow. The test runs on a private display with
//! `xfwm4 --compositor=on`, paints a light desktop, shows the card, reads the
//! whole outer edge of the window back from the root window and expects the
//! desktop there, and expects the shadow to be there under the card. With
//! `TESSERA_HUD_CAPTURE_DIR` it also saves PNGs.
//!
//! Needs ImageMagick `import` and `xwininfo`:
//! the `x11-xfwm4-compositor` live session runs `cargo test -p tessera-ui-gtk --test hud hud_card_wm_shadow::`.

use std::process::Command;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudCard, HudSurface};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::{GtkHud, hud_shadow_margin};

use crate::support;
use crate::test_env;

/// The desktop behind the card; light, so a grey shadow stands out.
const DESKTOP: [u8; 3] = [0xe0, 0xe0, 0xe0];
/// Pixels of root window kept around the card.
const MARGIN: u32 = 4;
/// Allowed distance between a corner pixel and the desktop, per channel.
const TOLERANCE: i32 = 3;
/// How long the card stays on screen before it is read: the compositor draws a
/// window's shadow a few frames after the map.
const SETTLE: Duration = Duration::from_millis(1500);

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_corners_show_the_desktop_under_the_xfwm4_compositor() {
    if !test_env::require_profile("hud_card_wm_shadow", &["x11-xfwm4-compositor"]) {
        return;
    }
    gtk4::test_synced(run_card_shadow_test);
}

/// The window's size, from `xwininfo`: the card and the margin of its shadow.
fn size(id: u64) -> (u32, u32) {
    let (_, _, width, height) = support::xwininfo_rect_u32(id);
    (width, height)
}

fn run_card_shadow_test() {
    let drawn = DrawnValues::DEFAULT;
    let card: HudCard = drawn.hud;
    gtk4::init().expect("GTK display is available");
    let app = gtk4::Application::builder()
        .application_id("app.tesseratiling.test.hud_card_wm_shadow")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the test application registers");
    let display = gtk4::gdk::Display::default().expect("a display");
    if !display.is_composited() {
        eprintln!("SKIP hud_card_wm_shadow: display has no compositor");
        return;
    }

    // The desktop: a screen-sized window of one light colour.
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(&format!(
        "window.desktop {{ background-color: rgb({}, {}, {}); }}",
        DESKTOP[0], DESKTOP[1], DESKTOP[2]
    ));
    gtk4::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    // Not full-screen: xfwm4 keeps a full-screen window above the card.
    let desktop = gtk4::Window::builder()
        .decorated(false)
        .default_width(1920)
        .default_height(1080)
        .build();
    desktop.add_css_class("desktop");
    desktop.present();

    let deadline = Instant::now() + Duration::from_secs(15);
    while !display.is_composited() {
        assert!(
            Instant::now() < deadline,
            "the display never got a compositor"
        );
        support::spin(Duration::from_millis(50));
    }

    let hud = GtkHud::with_options(
        &app,
        drawn,
        Duration::from_secs(120),
        &Localizer::with_locale("en"),
    );
    hud.place_within(crate::work_area());
    support::show_card(&hud, LayoutId::Tall, "Work");
    let native = loop {
        support::spin(Duration::from_millis(50));
        if let Some(native) = HudSurface::placement(&hud)
            .window()
            .filter(|n| n.width > 1 && n.height > 1)
        {
            break native;
        }
        assert!(Instant::now() < deadline, "the HUD never got a size");
    };
    support::spin(SETTLE);
    let id = native.id as u64;
    let (x, y) = support::origin(id);
    let (width, height) = size(id);
    assert!(
        x >= MARGIN && y >= MARGIN,
        "no room to read the desktop around the card"
    );
    // For the eye: with `TESSERA_HUD_CAPTURE_DIR` set, the card and 60 px of the
    // desktop around it are saved as `hud-<look>.png`, plus a 4x enlargement.
    if let Some(dir) = std::env::var_os("TESSERA_HUD_CAPTURE_DIR") {
        let look = "wm-shadow";
        let pad = 60;
        let crop = format!(
            "{}x{}+{}+{}",
            width + 2 * pad,
            height + 2 * pad,
            x.saturating_sub(pad),
            y.saturating_sub(pad)
        );
        let base = std::path::Path::new(&dir);
        for (name, extra) in [
            (format!("hud-{look}.png"), vec![]),
            (
                format!("hud-{look}-4x.png"),
                vec!["-filter", "point", "-resize", "400%"],
            ),
        ] {
            let status = Command::new("import")
                .args(["-window", "root", "-crop", &crop, "+repage"])
                .args(&extra)
                .arg(base.join(name))
                .status()
                .expect("import runs");
            assert!(status.success(), "the capture is saved");
        }
    }
    let bytes = support::capture(
        x - MARGIN,
        y - MARGIN,
        width + 2 * MARGIN,
        height + 2 * MARGIN,
    );
    let stride = ((width + 2 * MARGIN) * 3) as usize;
    let pixel = |px: u32, py: u32| -> [u8; 3] {
        let at = (py + MARGIN) as usize * stride + (px + MARGIN) as usize * 3;
        [bytes[at], bytes[at + 1], bytes[at + 2]]
    };
    // The card sits in a transparent margin that holds its shadow; GTK draws
    // nothing outside the window, so the shadow has to fade out inside it.
    let margin = hud_shadow_margin(card);
    assert!(
        width > 2 * margin && height > 2 * margin,
        "the window {width}x{height} holds no card in a margin of {margin}"
    );
    let (card_left, card_top) = (margin, margin);
    let (card_right, card_bottom) = (width - margin - 1, height - margin - 1);
    let off_desktop = |seen: [u8; 3]| {
        seen.iter()
            .zip(DESKTOP)
            .any(|(s, d)| (i32::from(*s) - i32::from(d)).abs() > TOLERANCE)
    };
    let mut wrong = Vec::new();
    // The whole outer edge of the window shows the desktop: a shadow that is
    // clipped by the window, as it was when the window was the card's size,
    // is cut off at this edge.
    for px in 0..width {
        for py in [0, height - 1] {
            if off_desktop(pixel(px, py)) {
                wrong.push(format!("window edge {:?}: {:?}", (px, py), pixel(px, py)));
            }
        }
    }
    for py in 0..height {
        for px in [0, width - 1] {
            if off_desktop(pixel(px, py)) {
                wrong.push(format!("window edge {:?}: {:?}", (px, py), pixel(px, py)));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "the shadow is cut off by the window edge, a square behind the round card: {wrong:#?}"
    );

    // The design keeps its shadow: just under the middle of the card the desktop
    // is clearly darker, and the round corners are not darker than that.
    let luma = |px: [u8; 3]| i32::from(px[0]) + i32::from(px[1]) + i32::from(px[2]);
    let below = pixel((card_left + card_right) / 2, card_bottom + 2);
    assert!(
        luma(below) < luma(DESKTOP) - 3 * 8,
        "no shadow under the card: {below:?}, desktop {DESKTOP:?}"
    );
    for (name, at) in [
        ("card top left", (card_left, card_top)),
        ("card top right", (card_right, card_top)),
        ("card bottom left", (card_left, card_bottom)),
        ("card bottom right", (card_right, card_bottom)),
    ] {
        let seen = pixel(at.0, at.1);
        assert!(
            luma(seen) >= luma(below) - 3 * TOLERANCE,
            "{name} {at:?} is darker than the shadow under the card: {seen:?}, under {below:?}"
        );
    }
    hud.destroy();
    desktop.destroy();
}
