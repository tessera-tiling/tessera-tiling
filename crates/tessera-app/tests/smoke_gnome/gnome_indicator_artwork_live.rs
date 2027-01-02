// SPDX-License-Identifier: GPL-3.0-or-later
//! The compositor paints the same 30 × 19 layout on, dimmed off, and restored on.

use std::sync::{Arc, Mutex};

use tessera_app::platform::gnome::GnomeShellIndicator;
use tessera_backend_test_support::live_session::needs_disposable_desktop;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::thumbnail::{Thumbnail, layout_thumbnail};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::TrayMenuModel;
use tessera_ui_test_support::assert_eq;

use crate::common::test_env;
use crate::gnome_live::{connect, socket};
use crate::gnome_surfaces_live::{Frame, finish_capture, leave_overview, start_capture};
use crate::gnome_swap_offer_live::ensure_clean_shell;

// shortcut: a flat, 1x GNOME panel; extend this matcher when the fixture gains scaled or textured panels.
fn distance(frame: &Frame, thumbnail: &Thumbnail, left: usize, top: usize, opacity: u32) -> u32 {
    let [b, g, r, _] = frame.pixel(left + thumbnail.width / 2, top - 2);
    let background = [r, g, b];
    let (mut sum, mut count) = (0, 0);
    for (index, pixel) in thumbnail.rgba.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] != 255 {
            continue;
        }
        let [b, g, r, _] = frame.pixel(
            left + index % thumbnail.width,
            top + index / thumbnail.width,
        );
        for (channel, actual) in [r, g, b].into_iter().enumerate() {
            let expected = ((u32::from(pixel[channel]) * opacity
                + u32::from(background[channel]) * (255 - opacity)
                + 127)
                / 255) as u8;
            sum += u32::from(actual.abs_diff(expected));
            count += 1;
        }
    }
    assert!(count > 0, "the thumbnail must have opaque pixels");
    sum / count
}

fn locate(frame: &Frame, thumbnail: &Thumbnail) -> Option<(usize, usize)> {
    let height = frame.height.min(64);
    assert!(frame.width >= thumbnail.width && height >= thumbnail.height + 2);
    (2..=height - thumbnail.height)
        .flat_map(|top| (0..=frame.width - thumbnail.width).map(move |left| (left, top)))
        .find(|&(left, top)| distance(frame, thumbnail, left, top, 255) <= 4)
}

#[test]
#[ignore = "requires the disposable 1x GNOME session and compositor capture"]
fn the_panel_thumbnail_is_painted_dimmed_and_restored() {
    const TEST: &str = "the_panel_thumbnail_is_painted_dimmed_and_restored";
    if !test_env::require_profile(TEST, &["gnome-wayland"]) {
        return;
    }
    needs_disposable_desktop(TEST);
    ensure_clean_shell();
    leave_overview();
    let dir = tempfile::tempdir().expect("compositor capture directory");
    let capture = |name: &str| {
        let path = dir.path().join(format!("{name}.png"));
        finish_capture(start_capture(&path), &path, || {});
        Frame::load(&path)
    };
    let drawn = DrawnValues::DEFAULT;
    let thumbnail = layout_thumbnail(LayoutId::Tall, &drawn).expect("the neutral thumbnail");
    assert_eq!((thumbnail.width, thumbnail.height), (30, 19));
    let absent = capture("absent");
    assert!(
        locate(&absent, &thumbnail).is_none(),
        "no thumbnail before publication"
    );
    test_env::admit_live_peer();
    let (client, _) = connect(&socket());
    let indicator = GnomeShellIndicator::new(Arc::new(Mutex::new(client)));
    let provider = tessera_ui_platform_freedesktop::gnome_indicator_tray(Arc::new(indicator));
    let model = |on| TrayMenuModel::new(on, LayoutId::Tall, vec![LayoutId::Tall]);
    let first = model(true);
    let handle = provider
        .spawn(
            first.icon(),
            &tray_menu(&first),
            &drawn,
            Arc::new(Localizer::with_locale("en")),
            Arc::new(|_| {}),
        )
        .expect("the real extension publishes the indicator");
    let enabled = capture("enabled");
    let position = locate(&enabled, &thumbnail);
    let off = model(false);
    handle
        .update(off.icon(), &tray_menu(&off), &drawn)
        .expect("pause publication");
    let disabled = capture("disabled");
    handle
        .update(first.icon(), &tray_menu(&first), &drawn)
        .expect("resume publication");
    let restored = capture("restored");
    handle.shutdown().expect("remove the indicator");
    let (left, top) = position.expect("the panel paints the neutral thumbnail at 1x");
    for (name, frame, opacity, other) in [
        ("enabled", &enabled, 255, 110),
        ("disabled", &disabled, 110, 255),
        ("restored", &restored, 255, 110),
    ] {
        let expected = distance(frame, &thumbnail, left, top, opacity);
        let wrong = distance(frame, &thumbnail, left, top, other);
        assert!(
            expected <= 4 && wrong >= 2 * expected.max(8),
            "{name}: expected opacity {opacity}, distance {expected}; opposite {wrong}"
        );
        println!(
            "GNOME panel {name}: compositor pixels match opacity {opacity} at ({left}, {top})"
        );
    }
}
