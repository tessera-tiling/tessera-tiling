// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout picture of the Layouts page is drawn with the accent every Windows paint path takes
//! (`tessera_ui_platform_windows::system_accent`): with an orange user accent in force its first
//! window is filled orange, not the unaccented blue of the drawn values.

use tessera_core::layout::LayoutId;
use tessera_ui::preferences::pages::previews::layout_preview;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_windows::preferences::svg::artwork_png;

const ORANGE: [u8; 3] = [0xff, 0x80, 0x00];

fn pixels(bytes: Vec<u8>) -> Vec<u8> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; decoder.output_buffer_size().unwrap()];
    decoder.next_frame(&mut pixels).unwrap();
    pixels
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
    let render = |drawn: &DrawnValues| {
        let frame = frame
            .artwork(
                drawn,
                false,
                false,
                160.0,
                100.0,
                tessera_ui::preview::artwork::Playback::Still,
            )
            .unwrap();
        pixels(artwork_png(&frame, 160.0, 100.0).unwrap())
    };
    let orange = render(&drawn);
    let default = render(&DrawnValues::DEFAULT);
    assert_ne!(
        orange, default,
        "the displayed image must follow the user accent"
    );
    assert!(
        orange
            .chunks_exact(4)
            .any(|p| p[3] > 200 && p[0] > p[2].saturating_mul(2) && p[0] > 100),
        "the displayed image must contain orange"
    );
}
