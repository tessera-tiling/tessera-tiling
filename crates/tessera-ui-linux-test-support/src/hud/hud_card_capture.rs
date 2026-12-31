// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD card on a real X server, captured from the root window with the
//! compositor off and then on: translucent rounded card when the display
//! composites, solid square card when it does not, in both looks and both
//! locales.
//!
//! GDK 4 reads `_NET_WM_CM_S0` once, when it opens the X display (the live
//! update landed after 4.18), so every compositor state gets its own child
//! process and picom must already own the selection when that child opens the
//! display. The live reload on a compositing change is covered by the unit
//! tests of `hud.rs`.
//!
//! Needs a private X display with a window manager and the `picom` and
//! ImageMagick `import` binaries:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test hud hud_card_capture::`.
//! The window manager of that profile (xfwm4) runs with its own compositor off,
//! so `picom` is the compositor of the "on" half.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::process::Command;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudCard, HudColor, HudMessage, HudSurface, hud_text};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::{GtkHud, hud_shadow_margin};

use super::{Harness, child};
use crate::gtk as support;
use tessera_ui_test_support::test_support::test_env;

const CHILD_ENV: &str = "TESSERA_HUD_CARD_CAPTURE_CHILD";
/// Exit code of a child that opened the display before picom owned its selection.
const RETRY: i32 = 75;
const LOCALES: [&str; 2] = ["en", "pt-BR"];
/// Pixels of root window kept around the card, to read the desktop behind it: wider than the
/// drop shadow a session compositor (xfwm4) casts around the window.
const MARGIN: u32 = 40;
const TOLERANCE: i32 = 6;

pub fn the_card_is_translucent_and_round_only_while_the_display_composites(harness: Harness) {
    super::require_toolkit_route();
    if std::env::var_os(CHILD_ENV).is_some() {
        return run_child(harness);
    }
    if !test_env::require_profile("hud_card_capture", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(move || {
        for composited in (harness.compositing_modes)("hud_card_capture") {
            let _compositor = (harness.compositor_for)(composited);
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                let output = Command::new(std::env::current_exe().expect("test binary path"))
                    .args([
                        "--exact",
                        "--include-ignored",
                        &child::exact_name(
                            harness.module,
                            "the_card_is_translucent_and_round_only_while_the_display_composites",
                        ),
                        "--nocapture",
                        "--test-threads=1",
                    ])
                    .env(CHILD_ENV, composited.to_string())
                    .env("DISPLAY", support::test_display())
                    .output()
                    .expect("the capture child runs");
                // picom registers its selection a moment after it starts; the child
                // reports that it opened the display too early and is run again.
                if output.status.code() == Some(RETRY) && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                }
                child::assert_ran_one_test(
                    &output,
                    &format!("the capture child (composited={composited})"),
                );
                break;
            }
        }
    });
}

/// Where the captures are kept, and the theme they are taken under, when the run is asked to
/// keep them (`TESSERA_HUD_CAPTURE_DIR`, `TESSERA_HUD_CAPTURE_THEME`); the run only checks
/// the pixels otherwise.
fn keep_dir() -> Option<(std::path::PathBuf, String)> {
    let dir = std::env::var_os("TESSERA_HUD_CAPTURE_DIR")?;
    let theme = std::env::var("TESSERA_HUD_CAPTURE_THEME").expect("the capture names its theme");
    Some((dir.into(), theme))
}

/// Saves the same root area as a PNG named `name` in the capture directory.
fn keep(name: &str, x: u32, y: u32, width: u32, height: u32) {
    let Some((dir, theme)) = keep_dir() else {
        return;
    };
    let status = Command::new("import")
        .args(["-window", "root", "-crop"])
        .arg(format!("{width}x{height}+{x}+{y}"))
        .arg("+repage")
        .arg(dir.join(format!("{name}-{theme}.png")))
        .status()
        .expect("import (ImageMagick) runs");
    assert!(status.success(), "import failed: {status:?}");
}

fn close(actual: [u8; 3], expected: [u8; 3]) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(a, e)| (i32::from(*a) - i32::from(e)).abs() <= TOLERANCE)
}

/// `colour` over `behind`, as a compositor blends it.
fn blend(colour: HudColor, behind: [u8; 3]) -> [u8; 3] {
    let alpha = f64::from(colour.alpha_percent) / 100.0;
    let mix = |front: u8, back: u8| {
        (f64::from(front) * alpha + f64::from(back) * (1.0 - alpha)).round() as u8
    };
    [
        mix(colour.red, behind[0]),
        mix(colour.green, behind[1]),
        mix(colour.blue, behind[2]),
    ]
}

/// What the card shows at its corner and just inside its left edge, once
/// the desktop behind it is known. Without a compositor the card is square
/// and opaque, so the corner is its fill.
fn expected(card: HudCard, composited: bool, behind: [u8; 3]) -> ([u8; 3], [u8; 3]) {
    if composited {
        (
            behind,
            blend(
                tessera_ui_tables::gtk::GnomeHig::resolve(card.background, true),
                behind,
            ),
        )
    } else {
        let solid = tessera_ui_tables::gtk::GnomeHig::resolve(card.background, true).opaque();
        let solid = [solid.red, solid.green, solid.blue];
        (solid, solid)
    }
}

/// Shows the card with `show` and captures it, retrying while the look is
/// still settling; returns a hash of the card pixels once the capture is
/// stable across consecutive samples and distinct from any previously
/// captured content (when provided). A composited capture is kept as
/// `kept_as` when the run is asked to keep them.
fn check(
    hud: &GtkHud,
    card: HudCard,
    composited: bool,
    show: &dyn Fn(&GtkHud),
    previous_text_hash: Option<u64>,
    kept_as: Option<&str>,
) -> u64 {
    show(hud);
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = String::from("the HUD has no X11 surface with a size yet");
    let mut last_stable_candidate: Option<u64> = None;
    loop {
        let context = gtk4::glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }
        // The surface reports 1x1 until its first layout, so read its size every pass.
        if let Some(native) = HudSurface::placement(hud)
            .window()
            .filter(|n| n.width > 1 && n.height > 1)
        {
            let (x, y) = support::origin(native.id);
            assert!(
                x >= MARGIN && y >= MARGIN,
                "the card is placed at {x},{y}, with no room to read the desktop behind it"
            );
            let (width, height) = (native.width, native.height);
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
            let behind = [bytes[0], bytes[1], bytes[2]];
            let (corner, inside) = expected(card, composited, behind);
            // Under a compositor the window carries a transparent margin for the shadow;
            // the card starts after it.
            let inset = if composited {
                hud_shadow_margin(card)
            } else {
                0
            };
            let (seen_corner, seen_inside) = (pixel(inset, inset), pixel(inset + 8, height / 2));
            if close(seen_corner, corner) && close(seen_inside, inside) {
                let mut hasher = DefaultHasher::new();
                bytes.hash(&mut hasher);
                let candidate = hasher.finish();

                // Stability check: candidate must match the previous sample.
                if last_stable_candidate == Some(candidate) {
                    // If a previous text's hash was provided, verify that the card
                    // has updated away from the prior text before returning.
                    if let Some(prev) = previous_text_hash.filter(|prev| *prev == candidate) {
                        last = format!(
                            "captured content is stable but matches prior text hash {prev:#x} (new text not yet painted)"
                        );
                    } else {
                        if let Some(name) = kept_as.filter(|_| composited) {
                            keep(
                                name,
                                x - MARGIN,
                                y - MARGIN,
                                width + 2 * MARGIN,
                                height + 2 * MARGIN,
                            );
                        }
                        return candidate;
                    }
                } else {
                    last_stable_candidate = Some(candidate);
                    last = format!("stabilizing capture candidate {candidate:#x}");
                }
            } else {
                last_stable_candidate = None;
                last = format!(
                    "corner {seen_corner:?} / inside {seen_inside:?}, neutral expected {corner:?} / {inside:?}; HUD origin ({x},{y}) size {width}x{height}, inset {inset}, desktop {behind:?}"
                );
            }
        }
        assert!(Instant::now() < deadline, "composited={composited}: {last}");
        support::spin(Duration::from_millis(50));
    }
}

fn run_child(harness: Harness) {
    let composited = std::env::var(CHILD_ENV).expect("the child is told its compositor") == "true";
    let drawn = DrawnValues::DEFAULT;
    let card = drawn.hud;
    gtk4::init().expect("GTK display is available");
    let app = gtk4::Application::builder()
        .application_id("app.tesseratiling.test.hud_card_capture")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the test application registers");
    let display = gtk4::gdk::Display::default().expect("a display");
    if display.is_composited() != composited {
        // GDK reads the compositor once, at display open: either picom has not yet
        // taken its selection (retry) or the profile has a compositor it must not.
        std::process::exit(if composited { RETRY } else { 1 });
    }
    let hud = GtkHud::with_options(
        &app,
        drawn,
        Duration::from_secs(120),
        &Localizer::with_locale("en"),
    );
    (harness.install_background)(&hud);
    hud.place_within((harness.work_area)());
    // A flat, mid-dark desktop behind the card: a session wallpaper is a gradient, and the desktop
    // read beside the card must be the desktop under it.
    let provider = gtk4::CssProvider::new();
    provider.load_from_string("window.desktop { background-color: rgb(96, 96, 96); }");
    gtk4::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let desktop = gtk4::Window::builder()
        .decorated(false)
        .default_width(1920)
        .default_height(1080)
        .build();
    desktop.add_css_class("desktop");
    desktop.present();
    support::spin(Duration::from_millis(800));

    let texts: Vec<String> = LOCALES
        .iter()
        .map(|tag| {
            hud_text(
                HudMessage::LayoutChanged(LayoutId::Tall),
                &Localizer::with_locale(tag),
            )
        })
        .collect();
    let mut hashes = Vec::with_capacity(texts.len());
    let mut prev_hash: Option<u64> = None;
    for (tag, text) in LOCALES.iter().zip(&texts) {
        let show = |hud: &GtkHud| support::show_text(hud, text);
        let kept = (*tag == "en").then_some("hud-compact");
        let h = check(&hud, card, composited, &show, prev_hash, kept);
        hashes.push(h);
        prev_hash = Some(h);
    }
    assert_ne!(hashes[0], hashes[1], "en and pt-BR look alike");

    // The card with its thumbnail and its detail line, the one the design shows.
    let full = |hud: &GtkHud| support::show_card(hud, LayoutId::Tall, "Work");
    check(&hud, card, composited, &full, prev_hash, Some("hud"));

    hud.destroy();
    desktop.close();
}
