// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout picture of the Layouts page is drawn with the accent every Windows paint path takes
//! (`tessera_ui_platform_windows::system_accent`): with an orange user accent in force its first
//! window is filled orange, not the unaccented blue of the drawn values.

use tessera_core::layout::LayoutId;
use tessera_ui::preferences::pages::previews::layout_preview;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui_windows::preferences::svg::preview_svg;

const ORANGE: [u8; 3] = [0xff, 0x80, 0x00];

fn fill(PreviewColor(r, g, b): PreviewColor) -> String {
    format!("fill=\"rgb({r},{g},{b})\"")
}

#[test]
fn the_layout_picture_fills_its_first_window_with_the_user_accent() {
    tessera_ui::plugin::notify_accent(Some(ORANGE));
    let accent = tessera_ui_platform_windows::system_accent();
    tessera_ui::plugin::notify_accent(None);
    let PreviewColor(r, g, b) = accent;
    let painted = |dark| tessera_ui::accent::painted_accent(ORANGE, dark);
    assert!(
        [painted(false), painted(true)].contains(&[r, g, b]),
        "{accent:?} is not the orange in force"
    );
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
        svg.contains(&fill(accent)),
        "no window is filled with {accent:?}"
    );
    assert!(
        !svg.contains(&fill(unaccented)),
        "the picture paints the unaccented fill {unaccented:?}"
    );
}
