// SPDX-License-Identifier: GPL-3.0-or-later
//! The next frame of a picture waits until the window has drawn the last one.

use std::rc::Rc;

use tessera_ui::preferences::pages::previews::sample_preview;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;

use super::*;

impl Picture {
    /// A picture of a layout, 160 by 100, which plays or stands still.
    pub(crate) fn sample(plays: bool) -> Self {
        let node = sample_preview(
            &NodeId::root(Surface::Preferences),
            "picture",
            tessera_core::layout::LayoutId::Tall,
            &DrawnValues::DEFAULT,
            None,
            5,
            Some(tessera_core::layout::LayoutOptions::default()),
        );
        let node = ResolvedNode::of(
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
        let mut picture = Self::new(&node);
        picture.set_reduced_motion(!plays);
        picture
    }
}

/// Runs a turn at `elapsed` and waits for what it asked of the workers.
fn turn_at(picture: &Picture, elapsed: Duration) {
    picture.prepare_at(false, 160, 100, 1.0, elapsed);
    let mut state = picture.state.lock().unwrap();
    while state.pending.is_some() {
        let delivery = state
            .receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("the worker delivers");
        state.deliver(elapsed.as_millis(), delivery);
    }
}

fn pixels(picture: &Picture) -> Vec<u8> {
    let Some(Image::Rgba { pixels, .. }) = picture.image(false, 160, 100) else {
        panic!("the picture shows RGBA pixels");
    };
    pixels.to_vec()
}

#[test]
fn the_first_redraw_goes_on_with_the_frame_that_is_due() {
    let shown_at = |elapsed| {
        let picture = Picture::sample(true);
        picture.prepare_for_snapshot(false, 160, 100, 1.0, Duration::ZERO);
        picture.prepare_for_snapshot(false, 160, 100, 1.0, elapsed);
        pixels(&picture)
    };
    let picture = Picture::sample(true);
    turn_at(&picture, Duration::ZERO);
    let still = pixels(&picture);
    let (wake, spec) = {
        let state = picture.state.lock().unwrap();
        (state.wake.unwrap(), state.player.spec().cloned().unwrap())
    };
    let next = Duration::from_millis(u64::try_from(wake).unwrap());
    // 1.5 s into the next loop two windows have arrived.
    let frame = spec.source.artwork(spec.context).unwrap();
    let late = 2 * frame.loop_ms - frame.duration_ms + 1_500;
    let late = Duration::from_millis(u64::from(late));

    for turn in 1..=20 {
        turn_at(&picture, late * turn / 20);
        assert_eq!(pixels(&picture), still, "turn {turn} without a redraw");
    }
    assert!(picture.waits_for_redraw());
    assert_eq!(picture.due(), None);

    picture.drawn();
    turn_at(&picture, late);
    assert_eq!(pixels(&picture), shown_at(late));
    assert_ne!(pixels(&picture), shown_at(next), "not the frame it missed");
}
