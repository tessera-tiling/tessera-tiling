// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preferences::pages::previews::sample_preview;
use crate::toolkit::factory::{Position, ResolvedNode};
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::Rect;
use tessera_core::layout::LayoutId;
use tessera_ui_test_support::assert_eq;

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
            width,
            height,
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
            let still = player.event(
                0,
                PictureEvent::Visibility {
                    visible: true,
                    attached: true,
                },
            );
            let (ticket, playback) = past_the_still(&mut player, 0, still)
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

/// The player asks for one frame at a time, so a whole loop never needs more than the frame on
/// screen and the one that replaces it.
#[test]
fn a_whole_loop_keeps_the_shown_frame_and_one_more_alive() {
    let spec = sample(320);
    let frame_bytes = spec.frame_bytes.expect("the size is valid");
    let first = spec
        .source
        .artwork(PictureContext {
            playback: Playback::At(0),
            ..spec.context
        })
        .expect("the sample has a first frame");
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(spec)));
    let mut action = player.event(
        0,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    let (mut now, mut waiting) = (0u128, Vec::new());
    let (mut shown, mut most) = (0usize, 0usize);
    while now <= u128::from(first.loop_ms) {
        if let Some((ticket, _)) = action.prepare {
            waiting.push(ticket);
        }
        most = most.max(waiting.len() + usize::from(shown > 0));
        action = if let Some(ticket) = waiting.pop() {
            let next = player.event(
                now,
                PictureEvent::Prepared {
                    ticket,
                    duration_ms: first.duration_ms,
                    loop_ms: first.loop_ms,
                    frame_ms: first.frame_ms,
                },
            );
            shown += usize::from(next.show.is_some());
            next
        } else {
            now += u128::from(action.wake_ms.expect("a playing picture asks to be woken"));
            player.event(now, PictureEvent::Wake)
        };
    }
    let loop_frames = (first.loop_ms.saturating_sub(1) / first.frame_ms + 1) as usize;
    println!(
        "loop {} ms, {loop_frames} frames, {shown} shown, at most {most} alive, {} bytes at 320 px",
        first.loop_ms,
        most * frame_bytes
    );
    assert!(
        shown >= loop_frames,
        "{shown} of {loop_frames} frames were shown"
    );
    assert_eq!(most, 2, "the frame on screen and its replacement");
}

#[test]
#[ignore = "prints timings; run it alone in the release profile"]
fn raster_timing() {
    use std::{hint::black_box, time::Instant};
    for width in [634, 951] {
        let spec = sample(width);
        let frame = |at| {
            spec.source
                .artwork(PictureContext {
                    playback: Playback::At(at),
                    ..spec.context
                })
                .expect("the sample has this frame")
        };
        let first = frame(0);
        let mut micros: Vec<u128> = (0..first.loop_ms)
            .step_by(first.frame_ms as usize)
            .map(|at| {
                let start = Instant::now();
                black_box(frame(at).raster(spec.pixels.0, spec.pixels.1)).expect("a picture");
                start.elapsed().as_micros()
            })
            .collect();
        micros.sort_unstable();
        println!(
            "{width} px: {} frames, median {} us, p95 {} us, max {} us, a frame each {} ms",
            micros.len(),
            micros[micros.len() / 2],
            micros[micros.len() * 95 / 100],
            micros[micros.len() - 1],
            first.frame_ms
        );
    }
}

/// Drawing over the kept canvas gives the pixels of one pass over the whole frame.
#[test]
fn the_kept_canvas_changes_no_pixel() {
    let spec = sample(320);
    for at in [0, 495, 3003] {
        let frame = spec
            .source
            .artwork(PictureContext {
                playback: Playback::At(at),
                ..spec.context
            })
            .expect("the sample has this frame");
        assert!(
            split_canvas(frame.svg()).is_some(),
            "the frame has a canvas"
        );
        let mut whole = resvg::tiny_skia::Pixmap::new(320, 200).expect("a size");
        draw(frame.svg(), &mut whole).expect("a picture");
        let (canvas, rest) = split_canvas(frame.svg()).expect("a canvas");
        for _ in 0..2 {
            let mut split = canvas_pixels(canvas.clone(), 320, 200).expect("a canvas picture");
            draw(&rest, &mut split).expect("a picture");
            assert!(split.data() == whole.data(), "pixels differ at {at} ms");
        }
    }
}

/// Only the last canvases are held, and one that was dropped is drawn again with the same pixels.
#[test]
fn a_dropped_canvas_comes_back_with_the_same_pixels() {
    let draw_at = |width: u32| {
        let spec = sample(width);
        let frame = spec
            .source
            .artwork(PictureContext {
                playback: Playback::At(0),
                ..spec.context
            })
            .expect("the sample has this frame");
        frame.raster(width, spec.pixels.1).expect("a picture").rgba
    };
    let first = draw_at(200);
    for width in 201..=200 + KEPT_CANVASES as u32 {
        draw_at(width);
    }
    assert!(CANVASES.lock().expect("the canvases").len() <= KEPT_CANVASES);
    assert!(
        draw_at(200) == first,
        "pixels differ after the canvas was dropped"
    );
}
