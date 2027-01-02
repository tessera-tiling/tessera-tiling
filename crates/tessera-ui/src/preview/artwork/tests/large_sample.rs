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
                    letters_pending: first.letters_pending,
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

/// One picture place with the real frames of the sample, each prepared `cost` ms after it is asked.
struct Place {
    player: PicturePlayer,
    now: u128,
    cost: u128,
    action: PictureAction,
}

impl Place {
    fn send(&mut self, event: PictureEvent) {
        self.action = self.player.event(self.now, event);
    }

    /// What the place shows next, and the pixels of it.
    fn next(&mut self) -> (Playback, Vec<u8>) {
        for _ in 0..8 {
            if let Some((ticket, playback)) = self.action.prepare {
                let spec = self.player.spec().expect("a picture").clone();
                let frame = spec
                    .source
                    .artwork(PictureContext {
                        playback,
                        ..spec.context
                    })
                    .expect("the frame is drawn");
                self.now += self.cost;
                self.send(PictureEvent::Prepared {
                    ticket,
                    duration_ms: frame.duration_ms,
                    loop_ms: frame.loop_ms,
                    frame_ms: frame.frame_ms,
                    letters_pending: frame.letters_pending,
                });
                if let Some(shown) = self.action.show {
                    let pixels = frame.raster(spec.pixels.0, spec.pixels.1).expect("pixels");
                    return (shown, pixels.rgba);
                }
            } else {
                self.now += u128::from(self.action.wake_ms.expect("the picture goes on"));
                self.send(PictureEvent::Wake);
            }
        }
        panic!("nothing is shown");
    }
}

fn open_place(cost: u128) -> Place {
    let mut place = Place {
        player: PicturePlayer::default(),
        // A toolkit's clock starts with the place: far less than the arrival of the windows.
        now: 3,
        cost,
        action: PictureAction::default(),
    };
    place.send(PictureEvent::Input(Box::new(sample(160))));
    place.send(PictureEvent::Visibility {
        visible: true,
        attached: true,
    });
    place
}

/// The still of a place is the arrangement with every window. The animation takes over from it:
/// nothing on the screen goes away until the loop fades out, and then the loop runs as always.
#[test]
fn the_animation_goes_on_from_its_still_and_then_runs_its_whole_loop() {
    for cost in [1, 14, 90] {
        let mut place = open_place(cost);
        let (first, still) = place.next();
        assert_eq!(first, Playback::Still, "{cost} ms a frame");
        let scene = crate::preview::build_scene(LayoutId::Tall, &LayoutOptions::default()).unwrap();
        let (mut last, mut held) = (0, 0);
        let restart = loop {
            let (shown, pixels) = place.next();
            let Playback::At(ms) = shown else {
                panic!("{cost} ms a frame: the picture stopped at {shown:?}");
            };
            if ms < last {
                break ms;
            }
            if ms <= scene.exit_start_ms() {
                assert!(
                    pixels == still,
                    "{cost} ms a frame: the still changed at {ms} ms"
                );
                held += 1;
            }
            last = ms;
        };
        assert!(held > 5, "{cost} ms a frame: the arrangement is held");
        assert!(
            last > scene.exit_start_ms(),
            "{cost} ms a frame: it fades out"
        );
        assert!(
            restart < 200,
            "{cost} ms a frame: the loop starts over at {restart} ms"
        );
        let arrivals: Vec<_> = (0..4).map(|_| place.next().0).collect();
        assert!(
            arrivals
                .iter()
                .all(|shown| matches!(shown, Playback::At(ms) if *ms < last)),
            "{cost} ms a frame: the windows arrive again: {arrivals:?}"
        );
    }
}

/// AppKit attaches its views while the window is still covered: they get a still, and then the
/// window shows. A change of size right after the still is the same case.
#[test]
fn a_place_at_rest_that_starts_to_move_never_shows_an_empty_screen() {
    let changes = [
        (
            "uncovered",
            PictureEvent::Occlusion { visible: false },
            PictureEvent::Occlusion { visible: true },
        ),
        (
            "resized",
            PictureEvent::ScaleChanged,
            PictureEvent::Input(Box::new(sample(200))),
        ),
        (
            "motion on",
            PictureEvent::MotionChanged(true),
            PictureEvent::MotionChanged(false),
        ),
    ];
    for (name, before, change) in changes {
        let mut place = open_place(14);
        place.send(before);
        assert_eq!(place.next().0, Playback::Still, "{name}");
        place.send(change);
        let size = place.player.spec().expect("a picture").clone();
        let settled = size
            .source
            .artwork(PictureContext {
                playback: Playback::Still,
                ..size.context
            })
            .and_then(|frame| frame.raster(size.pixels.0, size.pixels.1))
            .expect("the settled picture");
        for step in 0..4 {
            let (shown, pixels) = place.next();
            assert!(
                pixels == settled.rgba,
                "{name}: picture {step} after the still, {shown:?}, is another one"
            );
        }
    }
}

/// With reduced motion the still stays, and nothing is asked for again.
#[test]
fn with_reduced_motion_the_sample_stays_on_its_still() {
    let mut place = open_place(14);
    place.send(PictureEvent::MotionChanged(true));
    assert_eq!(place.next().0, Playback::Still);
    assert_eq!((place.action.wake_ms, place.action.prepare), (None, None));
}

/// A diagram plays once: its first frame must not be an empty place either, since it follows the
/// still.
#[test]
fn a_picture_without_a_loop_starts_with_something_to_see() {
    use Diagram as D;
    let ink = |diagram, playback| {
        let frame = Artwork::Diagram(diagram).frame(false, None, None, playback)?;
        let pixels = frame.raster(160, 100)?;
        Some(
            pixels
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 32)
                .count(),
        )
    };
    let mut bare = Vec::new();
    for diagram in [
        D::Focus,
        D::Warp,
        D::Swap,
        D::Resize,
        D::Pro,
        D::ProApp,
        D::Welcome,
        D::Spacing,
        D::SpacingSmall,
        D::SpacingPanel,
        D::SpacingPanelSmall,
        D::Monitors,
    ] {
        let still = ink(diagram, Playback::Still).expect("a still");
        let start = ink(diagram, Playback::At(0)).expect("a first frame");
        if start * 2 < still {
            bare.push(format!("{diagram:?}: {start} of {still} pixels"));
        }
    }
    assert!(bare.is_empty(), "these start almost empty: {bare:#?}");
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
                    letters_pending: first.letters_pending,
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
