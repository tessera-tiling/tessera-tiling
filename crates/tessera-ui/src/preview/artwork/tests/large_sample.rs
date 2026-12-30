// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preferences::pages::previews::sample_preview;
use crate::toolkit::factory::{Position, ResolvedNode};
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::Rect;
use tessera_core::layout::LayoutId;

/// The sample picture of the Layouts page, `width` physical pixels wide.
fn sample(width: u32) -> PictureSpec {
    let height = (f64::from(width) * 0.625).round() as u32;
    let node = sample_preview(
        &NodeId::root(Surface::Preferences),
        "tall",
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
        None,
        4,
        Some(LayoutOptions::default()),
    );
    let node = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: width as i32,
            height: height as i32,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        std::rc::Rc::new(DrawnValues::DEFAULT),
    );
    PictureSpec {
        source: PictureSource::of(&node),
        context: PictureContext {
            dark: false,
            high_contrast: false,
            size: (f64::from(width), f64::from(height)),
            playback: Playback::Still,
        },
        pixels: (width, height),
        reduced_motion: false,
        still_bytes: picture_preparation_bytes(width, height, false),
        frame_bytes: picture_preparation_bytes(width, height, false),
    }
}

/// The big sample picture plays its loop at every size a window gives it, as long as one frame
/// fits the budget: a library holds the frame it shows and the next one, never the whole loop.
#[test]
fn the_sample_picture_plays_at_every_size_whose_frame_fits() {
    let still: Vec<String> = [320, 378, 380, 480, 640, 960]
        .into_iter()
        .filter_map(|width| {
            let spec = sample(width);
            let frame_bytes = spec.frame_bytes.expect("the size is valid");
            assert!(frame_bytes <= PREPARED_BYTES_LIMIT, "one frame fits");
            let first = spec
                .source
                .artwork(PictureContext {
                    playback: Playback::At(0),
                    ..spec.context
                })
                .expect("the sample has a first frame");
            let mut player = PicturePlayer::default();
            player.event(0, PictureEvent::Input(Box::new(spec)));
            let (ticket, playback) = player
                .event(
                    0,
                    PictureEvent::Visibility {
                        visible: true,
                        attached: true,
                    },
                )
                .prepare
                .expect("a visible picture is prepared");
            assert_eq!(playback, Playback::At(0), "{width} px starts its loop");
            let action = player.event(
                0,
                PictureEvent::Prepared {
                    ticket,
                    duration_ms: first.duration_ms,
                    loop_ms: first.loop_ms,
                    frame_ms: first.frame_ms,
                },
            );
            (action.show != Some(Playback::At(0))).then(|| {
                format!(
                    "{width} px: {frame_bytes} bytes a frame, duration {} ms, loop {} ms, \
                     a frame each {} ms, next {:?}",
                    first.duration_ms, first.loop_ms, first.frame_ms, action.prepare
                )
            })
        })
        .collect();
    assert!(still.is_empty(), "these sizes stand still: {still:#?}");
}
