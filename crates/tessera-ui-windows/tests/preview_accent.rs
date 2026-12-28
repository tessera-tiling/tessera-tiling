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

#[test]
fn miniature_image_retains_live_windows_and_theme() {
    use std::rc::Rc;
    use tessera_ui::preview::{
        PreviewRect,
        artwork::{PictureContext, Playback},
    };
    use tessera_ui::toolkit::component::{Miniature, MiniaturePiece};
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::layout::Rect;

    let node = layout_preview(
        &NodeId::root(Surface::Preferences),
        "area",
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
    )
    .with_miniature(Miniature {
        layout: LayoutId::Tall,
        tiled: vec![MiniaturePiece {
            window: None,
            rect: PreviewRect {
                x: 10.0,
                y: 10.0,
                width: 60.0,
                height: 80.0,
            },
            letter: "A".into(),
            main: true,
        }],
        floating: vec![],
        hidden: 0,
        picture_aspect: None,
    });
    let resolved = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 160,
            height: 100,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let render = |dark| {
        let frame = resolved
            .picture_artwork(PictureContext {
                dark,
                high_contrast: false,
                size: (160.0, 100.0),
                playback: Playback::Still,
            })
            .unwrap();
        pixels(artwork_png(&frame, 160.0, 100.0).unwrap())
    };
    let light = render(false);
    let dark = render(true);
    assert_ne!(light, dark, "miniature pixels must follow the theme");
    assert!(
        light.chunks_exact(4).any(|p| p[3] != 0),
        "the window must be visible"
    );
    let mut changed = node;
    changed.miniature.as_mut().unwrap().tiled[0].rect.x = 85.0;
    let changed = ResolvedNode::of(
        &changed,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 160,
            height: 100,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let changed = changed
        .picture_artwork(PictureContext {
            dark: false,
            high_contrast: false,
            size: (160.0, 100.0),
            playback: Playback::Still,
        })
        .unwrap();
    assert_ne!(
        light,
        pixels(artwork_png(&changed, 160.0, 100.0).unwrap()),
        "moving a live window changes the visible miniature"
    );
}

#[test]
fn animated_preview_changes_the_visible_frame_and_settles() {
    use tessera_core::layout::LayoutOptions;
    use tessera_ui::preferences::pages::previews::sample_preview;
    use tessera_ui::preview::artwork::Playback;
    let preview = sample_preview(
        &NodeId::root(Surface::Preferences),
        "animated",
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
        None,
        5,
        Some(LayoutOptions::default()),
    )
    .preview
    .unwrap();
    let sample = |playback| {
        let frame = preview
            .artwork(&DrawnValues::DEFAULT, false, false, 160.0, 100.0, playback)
            .unwrap();
        pixels(artwork_png(&frame, 160.0, 100.0).unwrap())
    };
    assert_ne!(sample(Playback::At(0)), sample(Playback::Still));
    assert_eq!(
        sample(Playback::at(0, true, false)),
        sample(Playback::Still)
    );
}
