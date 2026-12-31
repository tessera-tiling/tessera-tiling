// SPDX-License-Identifier: GPL-3.0-or-later
//! What the screen shows from the moment the HUD maps: never a black
//! rectangle and, without a compositor, never a card with no content.
//!
//! GTK maps the window before its first paint, and the entrance animation
//! fades the card only (not the window background), so a display without a
//! compositor showed a black rectangle, then the solid window colour as an
//! empty card, then the content. Without a compositor every frame that shows
//! the HUD must already be the finished card. `ffmpeg` grabs the card's
//! rectangle at 60 fps while the HUD maps, once per compositor state (GDK reads
//! the compositor when it opens the display, so each state has its own child).
//!
//! Needs a private X display with a window manager and the `picom`, `ffmpeg`,
//! ImageMagick `display` and `xwininfo` binaries:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test hud hud_first_frame::`.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HUD_CARD, HudMessage, HudSurface, hud_text};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::GtkHud;

use super::{Harness, child};
use crate::gtk as support;
use tessera_ui_test_support::test_support::test_env;

const CHILD_ENV: &str = "TESSERA_HUD_FIRST_FRAME_CHILD";
/// Exit code of a child that opened the display before picom owned its selection.
const RETRY: i32 = 75;
/// The desktop behind the card: light, so nothing the HUD paints can pass for it.
const DESKTOP: [u8; 3] = [0xe0, 0xe0, 0xe0];
const TOLERANCE: i32 = 6;
const FPS: u32 = 60;

pub fn the_first_frame_of_the_hud_is_never_black_or_an_empty_card(harness: Harness) {
    super::require_toolkit_route();
    if std::env::var_os(CHILD_ENV).is_some() {
        return run_child(harness);
    }
    if !test_env::require_profile("hud_first_frame", &["x11", "all"]) {
        return;
    }
    if !test_env::tool_installed("ffmpeg") {
        test_env::unrun(
            "hud_first_frame",
            "ffmpeg",
            "ffmpeg not installed (the grabber capture)",
        );
        return;
    }
    gtk4::test_synced(move || {
        for composited in (harness.compositing_modes)("hud_first_frame") {
            let _compositor = (harness.compositor_for)(composited);
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                let output = Command::new(std::env::current_exe().expect("test binary path"))
                    .args([
                        "--exact",
                        "--include-ignored",
                        &child::exact_name(
                            harness.module,
                            "the_first_frame_of_the_hud_is_never_black_or_an_empty_card",
                        ),
                        "--nocapture",
                        "--test-threads=1",
                    ])
                    .env(CHILD_ENV, composited.to_string())
                    .env("DISPLAY", support::test_display())
                    .output()
                    .expect("the capture child runs");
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

fn close(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter()
        .zip(b)
        .all(|(a, b)| (i32::from(*a) - i32::from(b)).abs() <= TOLERANCE)
}

fn run_child(harness: Harness) {
    let composited = std::env::var(CHILD_ENV).expect("the child is told its compositor") == "true";
    gtk4::init().expect("GTK display is available");
    let display = gtk4::gdk::Display::default().expect("a display");
    if display.is_composited() != composited {
        std::process::exit(if composited { RETRY } else { 1 });
    }
    let app = gtk4::Application::builder()
        .application_id("app.tesseratiling.test.hud_first_frame")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the test application registers");
    let hud = GtkHud::with_options(
        &app,
        DrawnValues::DEFAULT,
        Duration::from_secs(120),
        &Localizer::with_locale("en"),
    );
    (harness.install_background)(&hud);
    hud.place_within((harness.work_area)());
    let text = hud_text(
        HudMessage::LayoutChanged(LayoutId::Tall),
        &tessera_i18n::Localizer::with_locale("en"),
    );
    // A flat desktop, so a frame without the HUD is told from one with it: a screen-sized
    // window, which a compositor shows too (it ignores the root window's colour).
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
    let desktop = gtk4::Window::builder()
        .decorated(false)
        .default_width(1920)
        .default_height(1080)
        .build();
    desktop.add_css_class("desktop");
    desktop.present();
    support::spin(Duration::from_millis(800));

    // Warm-up: learn where the manager places the card and how big it is.
    support::show_text(&hud, &text);
    let deadline = Instant::now() + Duration::from_secs(15);
    let (x, y, width, height) = loop {
        support::spin(Duration::from_millis(50));
        if let Some(native) = HudSurface::placement(&hud)
            .window()
            .filter(|n| n.width > 1 && n.height > 1)
        {
            let found = support::xwininfo_rect_u32(native.id);
            if found.2 > 1 && found.3 > 1 {
                break found;
            }
        }
        assert!(Instant::now() < deadline, "the HUD never got a size");
    };
    support::spin(Duration::from_millis(500));
    hud.window().set_visible(false);
    support::spin(Duration::from_millis(500));

    let pad = 8;
    let (gx, gy) = (x.saturating_sub(pad), y.saturating_sub(pad));
    let (gw, gh) = ((width + 2 * pad) & !1, (height + 2 * pad) & !1);
    let mut grab = Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-f",
            "x11grab",
            "-draw_mouse",
            "0",
            "-framerate",
        ])
        .arg(FPS.to_string())
        .arg("-video_size")
        .arg(format!("{gw}x{gh}"))
        .arg("-i")
        .arg(format!("{}+{gx},{gy}", support::test_display()))
        .args(["-t", "1.5", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("ffmpeg is installed (the grabber of the capture)");
    let mut stdout = grab.stdout.take().expect("piped stdout");
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).expect("the grab is read");
        bytes
    });
    support::spin(Duration::from_millis(400));
    support::show_text(&hud, &text);
    support::spin(Duration::from_millis(1200));
    let grab_status = grab.wait();
    let bytes = reader.join().expect("the reader finishes");
    hud.destroy();

    let frame_len = (gw * gh * 3) as usize;
    let frames: Vec<&[u8]> = bytes.chunks_exact(frame_len).collect();
    assert!(
        frames.len() > FPS as usize,
        "{} frames grabbed ({} bytes, {gw}x{gh}, grabber {grab_status:?})",
        frames.len(),
        bytes.len()
    );
    let at = |frame: &[u8], px: u32, py: u32| {
        let i = (py * gw + px) as usize * 3;
        [frame[i], frame[i + 1], frame[i + 2]]
    };
    let window = pad..pad + width;
    let rows = pad..pad + height;
    let shows_hud = |frame: &[u8]| {
        rows.clone()
            .any(|py| window.clone().any(|px| !close(at(frame, px, py), DESKTOP)))
    };
    let has_black = |frame: &[u8]| {
        rows.clone().any(|py| {
            window
                .clone()
                .any(|px| at(frame, px, py).iter().all(|c| *c < 12))
        })
    };
    let last = frames.last().expect("frames");
    let first = frames.iter().position(|f| shows_hud(f));
    let first = first.expect("the HUD never showed in the grab");
    if !composited {
        let card = tessera_ui_tables::gtk::GnomeHig::resolve(HUD_CARD.background, true).opaque();
        assert!(
            close(
                at(frames[first], pad, pad),
                [card.red, card.green, card.blue]
            ),
            "the first captured HUD pixel at ({pad},{pad}) was {:?}; neutral opaque card {:?}; frame {first}, capture origin ({gx},{gy}), size {gw}x{gh}, HUD size {width}x{height}",
            at(frames[first], pad, pad),
            [card.red, card.green, card.blue]
        );
    }
    for (n, frame) in frames.iter().enumerate().skip(first) {
        assert!(
            !has_black(frame),
            "composited={composited}: frame {n} (HUD from {first}) has black pixel {:?}; neutral opaque card {:?}",
            rows.clone()
                .flat_map(|py| window.clone().map(move |px| (px, py)))
                .find_map(|(px, py)| {
                    let pixel = at(frame, px, py);
                    pixel.iter().all(|c| *c < 12).then_some(((px, py), pixel))
                }),
            {
                let card =
                    tessera_ui_tables::gtk::GnomeHig::resolve(HUD_CARD.background, true).opaque();
                [card.red, card.green, card.blue]
            }
        );
        let flat = |frame: &[u8]| {
            let card =
                tessera_ui_tables::gtk::GnomeHig::resolve(HUD_CARD.background, true).opaque();
            rows.clone().all(|py| {
                window
                    .clone()
                    .all(|px| close(at(frame, px, py), [card.red, card.green, card.blue]))
            })
        };
        if !composited {
            assert!(
                !flat(frame),
                "bare HUD at frame {n}, first {first}; pixel at ({pad},{pad}) {:?}, neutral opaque card {:?}",
                at(frame, pad, pad),
                {
                    let card = tessera_ui_tables::gtk::GnomeHig::resolve(HUD_CARD.background, true)
                        .opaque();
                    [card.red, card.green, card.blue]
                }
            );
            // No fade without a compositor: the first frame with the HUD is the card.
            let differing = |frame: &[u8]| {
                rows.clone()
                    .flat_map(|py| window.clone().map(move |px| (px, py)))
                    .filter(|&(px, py)| !close(at(frame, px, py), at(last, px, py)))
                    .count()
            };
            let timeline: Vec<String> = frames
                .iter()
                .enumerate()
                .skip(first)
                .take(24)
                .map(|(i, f)| {
                    let kind = if flat(f) { "bare" } else { "mixed" };
                    format!("{i}:{kind}:{}px", differing(f))
                })
                .collect();
            let same = differing(frame) == 0;
            assert!(
                same,
                "frame {n} (HUD from {first}) differs from finished card; frames from first {timeline:?}; first differing pixel {:?}",
                rows.clone()
                    .flat_map(|py| window.clone().map(move |px| (px, py)))
                    .find_map(|(px, py)| {
                        let (actual, finished) = (at(frame, px, py), at(last, px, py));
                        (!close(actual, finished)).then_some(((px, py), actual, finished))
                    })
            );
        }
    }
}
