// SPDX-License-Identifier: GPL-3.0-or-later
//! The contrast of a sidebar badge, read back from what the window paints.

use gtk4::prelude::*;

use super::behavior::painted_pixels;

/// The contrast the text of `badge`, a pill of the sidebar, holds on the fill painted behind it:
/// the pixel `window` paints most inside the pill.
pub fn painted_badge_contrast(window: &gtk4::Widget, badge: &gtk4::Label) -> f64 {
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
    tessera_ui::wcag::contrast_ratio(
        tessera_ui_gtk_toolkit::platform::rgba_bytes(&badge.color()).map(f64::from),
        [red, green, blue].map(f64::from),
    )
}
