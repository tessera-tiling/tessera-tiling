// SPDX-License-Identifier: GPL-3.0-or-later
//! The contrast of a sidebar badge, read back from what the window paints.

use gtk4::prelude::*;

use super::behavior::painted_pixels;

/// The contrast the text of `badge`, a pill of the sidebar or another text, holds on the fill painted behind it:
/// the pixel `window` paints most inside the pill.
pub fn painted_badge_contrast(window: &gtk4::Widget, badge: &impl IsA<gtk4::Widget>) -> f64 {
    painted_pill_colors(window, badge).ratio()
}

/// The computed label ink and the most frequent pixel behind it, in sRGB.
#[derive(Debug)]
pub struct PillColors {
    ink: [u8; 3],
    pub(super) fill: [u8; 3],
}

impl PillColors {
    pub fn ratio(&self) -> f64 {
        tessera_ui::wcag::contrast_ratio(self.ink.map(f64::from), self.fill.map(f64::from))
    }
}

/// Keep the measured pair for diagnostics without sampling a second frame.
pub fn painted_pill_colors(window: &gtk4::Widget, badge: &impl IsA<gtk4::Widget>) -> PillColors {
    let bounds = badge
        .compute_bounds(window)
        .expect("the badge is inside the window");
    let bytes = painted_pixels(window);
    let stride = usize::try_from(window.width()).expect("positive width");
    let mut counts = std::collections::HashMap::new();
    for y in bounds.y() as usize..(bounds.y() + bounds.height()) as usize {
        for x in bounds.x() as usize..(bounds.x() + bounds.width()) as usize {
            *counts
                .entry(bytes.as_chunks::<4>().0[y * stride + x])
                .or_insert(0_usize) += 1;
        }
    }
    let ([blue, green, red, _], _) = counts
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .expect("the badge has pixels");
    PillColors {
        ink: tessera_ui_gtk_toolkit::platform::rgba_bytes(&badge.color()),
        fill: [red, green, blue],
    }
}

/// The pixel `window` paints `inset` pixels inside the left edge of `widget`, halfway down; a
/// negative `inset` reads the ground beside the widget.
pub(super) fn painted_at_left(window: &gtk4::Widget, widget: &gtk4::Widget, inset: f32) -> [u8; 3] {
    let bounds = widget
        .compute_bounds(window)
        .expect("the widget is inside the window");
    let stride = usize::try_from(window.width()).expect("positive width");
    let (x, y) = (
        (bounds.x() + inset).ceil(),
        bounds.y() + bounds.height() / 2.0,
    );
    let [blue, green, red, _] =
        painted_pixels(window).as_chunks::<4>().0[y as usize * stride + x as usize];
    [red, green, blue]
}

/// The contrast of the outline just outside the painted left edge of `badge`, against the row
/// two pixels further out. GTK's label allocation includes a transparent leading sliver.
pub fn painted_outline_contrast(window: &gtk4::Widget, badge: &impl IsA<gtk4::Widget>) -> f64 {
    let bounds = badge
        .compute_bounds(window)
        .expect("the badge is inside the window");
    let colors = painted_pill_colors(window, badge);
    let bytes = painted_pixels(window);
    let stride = usize::try_from(window.width()).expect("positive width");
    let y = (bounds.y() + bounds.height() / 2.0) as usize;
    let at = |x: usize| {
        let [blue, green, red, _] = bytes.as_chunks::<4>().0[y * stride + x];
        [red, green, blue]
    };
    let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
    let start = bounds.x() as usize;
    let end = (bounds.x() + bounds.width()) as usize;
    let fill_edge = (start..end)
        .find(|&x| near(at(x), colors.fill))
        .expect("the pill has an opaque fill pixel");
    tessera_ui::wcag::contrast_ratio(
        at(fill_edge - 2).map(f64::from),
        at(fill_edge - 4).map(f64::from),
    )
}

/// What the sidebar draws for the badge of `row`, which must be selected, for the shared check.
pub fn drawn_badge(
    window: &gtk4::Widget,
    row: &gtk4::ListBoxRow,
    badge: &gtk4::Label,
    values: &tessera_ui::toolkit::drawn::DrawnValues,
) -> tessera_ui_test_support::conformance::BadgeDrawn {
    let colors = painted_pill_colors(window, badge);
    let bounds = badge
        .compute_bounds(window)
        .expect("the badge is inside the window");
    let bytes = painted_pixels(window);
    let stride = usize::try_from(window.width()).expect("positive width");
    let y = (bounds.y() + bounds.height() / 2.0) as usize;
    let at = |x: usize| {
        let [blue, green, red, _] = bytes.as_chunks::<4>().0[y * stride + x];
        [red, green, blue]
    };
    let text = tessera_ui_gtk_toolkit::platform::rgba_bytes(&row.color());
    let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
    let x = bounds.x() as usize;
    let end = (bounds.x() + bounds.width()) as usize;
    let fill_edge = (x..end)
        .find(|&pixel_x| near(at(pixel_x), colors.fill))
        .expect("the pill has an opaque fill pixel");
    let outline_pixel = at(fill_edge - 2);
    let row_pixel = at(fill_edge - 4);
    let outline = (!near(outline_pixel, row_pixel)).then(|| {
        // The theme may give the text an alpha, so the pixel is a blend: nearer the text than the row.
        let apart = |a: [u8; 3], b: [u8; 3]| -> u32 {
            a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(b))).sum()
        };
        let role = if apart(outline_pixel, text) < apart(outline_pixel, row_pixel) {
            values.badge_outline_ink(false)
        } else {
            tessera_ui::toolkit::names::Color::Danger
        };
        (1, role)
    });
    tessera_ui_test_support::conformance::BadgeDrawn {
        fill: colors.fill,
        ink: colors.ink,
        outline,
        spoken: super::accessible::accessible_property_text(
            row,
            gtk4::AccessibleProperty::Description,
        )
        .unwrap_or_default(),
        emphasized: false,
    }
}

/// Checks the badge of the selected `row` as `window` paints it behind another window: the values
/// of the core for the scheme `dark`, and the contrast of its text and of its outline.
pub fn assert_unfocused_badge(
    window: &gtk4::Window,
    row: &gtk4::ListBoxRow,
    badge: &gtk4::Label,
    values: &tessera_ui::toolkit::drawn::DrawnValues,
    spoken: &str,
    dark: bool,
) {
    super::settle_layout();
    assert!(!window.is_active(), "the window has the focus");
    assert!(row.is_selected(), "the row of the badge is not selected");
    assert_eq!(
        window.has_css_class(tessera_ui_tables::gtk::DARK_CLASS),
        dark,
        "the scheme of the window"
    );
    let window = window.upcast_ref::<gtk4::Widget>();
    tessera_ui_test_support::conformance::assert_badge_is_core(
        values,
        dark,
        spoken,
        &drawn_badge(window, row, badge, values),
    );
    let text = painted_badge_contrast(window, badge);
    assert!(
        text >= tessera_ui::wcag::AA_NORMAL_TEXT_RATIO,
        "dark={dark}, the count: {text:.2}:1"
    );
    let outline = painted_outline_contrast(window, badge);
    assert!(outline >= 3.0, "dark={dark}, the outline: {outline:.2}:1");
}
