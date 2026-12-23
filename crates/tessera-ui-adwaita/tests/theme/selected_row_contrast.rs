// SPDX-License-Identifier: GPL-3.0-or-later
//! The selected sidebar row of the libadwaita look keeps a >= 4.5:1 contrast
//! (WCAG AA) in the light and the dark scheme, measured on painted pixels.
//!
//! The window is rendered through `WidgetPaintable` on its renderer and the row's
//! rectangle cut out of it, so libadwaita's translucent selection is measured over the
//! sidebar it is composited on. The background is the row's dominant pixel (not an edge
//! pixel: the focus ring is drawn inside the focused row) and the text color the pixel
//! farthest from it, so antialiasing can only make the measured ratio lower than the real one.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio, relative_luminance};
use tessera_ui_adwaita::platform::color_scheme::ColorScheme;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

use crate::support::session::{apply_and_check, style_session};
use crate::support::{settle_for, wait_until};

fn open_sized(app: &gtk4::Application, look: Rc<dyn GtkLook>) -> gtk4::ApplicationWindow {
    let window = support::open_preferences(app, look).open();
    window.set_default_size(1000, 600);
    assert!(wait_until(|| window.is_mapped() && window.width() > 0));
    window
}

/// Straight-alpha sRGB of the painted pixel, from a premultiplied BGRA download.
fn rgb(px: &[u8]) -> [f64; 3] {
    let a = f64::from(px[3]).max(1.0);
    let un = |c: u8| (f64::from(c) * 255.0 / a).min(255.0);
    [un(px[2]), un(px[1]), un(px[0])]
}

/// Contrast measured on the painted selected row: (background, text, ratio).
fn painted_ratio(window: &gtk4::ApplicationWindow) -> ([f64; 3], [f64; 3], f64) {
    let list = support::sections_list(window.upcast_ref()).expect("the sidebar list exists");
    let row = list
        .selected_row()
        .or_else(|| {
            let first = list.row_at_index(0)?;
            list.select_row(Some(&first));
            Some(first)
        })
        .expect("the sidebar has a row");
    settle_for(10, std::time::Duration::from_millis(10));

    assert!(
        row.width() > 0 && row.height() > 0,
        "the selected row is allocated"
    );
    let bytes = support::painted_pixels(window.upcast_ref());
    let frame = support::window_frame(window).bounds;
    let stride = frame.width() as usize * 4;
    assert_eq!(
        bytes.len(),
        stride * frame.height() as usize,
        "the painted window is the window's size with its frame"
    );
    let origin = row
        .compute_point(window, &gtk4::graphene::Point::zero())
        .expect("the row is inside the window");
    let (x, y) = (
        (origin.x() - frame.x()) as usize,
        (origin.y() - frame.y()) as usize,
    );
    let (w, h) = (
        usize::try_from(row.width()).unwrap(),
        usize::try_from(row.height()).unwrap(),
    );
    let pixels: Vec<[u8; 4]> = (y..y + h)
        .flat_map(|line| {
            bytes[line * stride + x * 4..][..w * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
        })
        .collect();

    let mut counts = std::collections::HashMap::new();
    for px in &pixels {
        *counts.entry(*px).or_insert(0_usize) += 1;
    }
    let (dominant, _) = counts
        .into_iter()
        .max_by_key(|&(_, n)| n)
        .expect("the row has pixels");
    let bg = rgb(&dominant);
    let (fg, _) = pixels
        .iter()
        .map(|px| {
            let c = rgb(px);
            (c, (relative_luminance(c) - relative_luminance(bg)).abs())
        })
        .fold(
            ([0.0; 3], -1.0),
            |best, cur| if cur.1 > best.1 { cur } else { best },
        );
    (bg, fg, contrast_ratio(bg, fg))
}

#[test]
#[ignore = "needs x11-bare: the selected row is painted on a GTK display"]
fn the_selected_sidebar_row_meets_aa_contrast_in_light_and_dark() {
    // Greybird is the Xfce theme: the X11 sessions carry it, a GNOME session does not.
    const TEST: &str = "the_selected_sidebar_row_meets_aa_contrast_in_light_and_dark";
    if !support::test_env::require_profile(TEST, &["x11-bare", "x11", "all"])
        || !support::libadwaita_or_unrun(TEST)
    {
        return;
    }

    crate::support::synced(|| {
        let (adw, look, app) = style_session("AdwContrast", "Selected");
        apply_and_check(&adw, "Greybird", ColorScheme::Light);
        let window = open_sized(&app, look);
        for (theme, scheme) in [
            ("Greybird", ColorScheme::Light),
            ("Greybird-dark", ColorScheme::Dark),
            ("Greybird", ColorScheme::Light),
        ] {
            apply_and_check(&adw, theme, scheme);
            settle_for(20, std::time::Duration::from_millis(10));
            let (bg, fg, ratio) = painted_ratio(&window);
            eprintln!("{theme}: selected row text {fg:?} on {bg:?} = {ratio:.2}:1");
            assert!(
                ratio >= AA_NORMAL_TEXT_RATIO,
                "{theme}: selected row {bg:?} on {fg:?} is {ratio:.2}:1, below {AA_NORMAL_TEXT_RATIO}:1"
            );
        }
        window.close();
    });
}
