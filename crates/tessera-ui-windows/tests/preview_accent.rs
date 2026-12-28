// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout picture fills its selected window using the raw user accent, independently of the outline.

use tessera_core::layout::LayoutId;
use tessera_ui::preferences::pages::previews::layout_preview;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui_windows::preferences::svg::preview_svg;

const PICK: [u8; 3] = [0x00, 0x00, 0xff];

fn fill(PreviewColor(r, g, b): PreviewColor) -> String {
    format!("fill=\"rgb({r},{g},{b})\"")
}

#[test]
fn the_layout_picture_fills_its_first_window_with_the_user_accent() {
    tessera_ui::plugin::notify_accent(Some(PICK));
    let accent = tessera_ui_platform_windows::preview_accent();
    tessera_ui::plugin::notify_accent(None);
    let [r, g, b] = tessera_ui::accent::accent_fill(PICK).0;
    let expected = PreviewColor(r, g, b);
    let frame = layout_preview(
        &NodeId::root(Surface::Preferences),
        "tall",
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
    )
    .preview
    .expect("the picture declares a frame");
    let drawn = DrawnValues::DEFAULT.with_accent(accent);
    let svg = preview_svg(&frame, &drawn, ColorScheme::Light, 160.0, 100.0).expect("a plan");
    let unaccented = DrawnValues::DEFAULT.light.preview.accent.fill;
    assert!(
        svg.contains(&fill(expected)),
        "expected {expected:?}, got a picture from {accent:?}"
    );
    assert!(
        !svg.contains(&fill(unaccented)),
        "the picture paints the unaccented fill {unaccented:?}"
    );
}
