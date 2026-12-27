// SPDX-License-Identifier: GPL-3.0-or-later
//! A swap that cannot fit the configured Tall layout uses the derived three-column arrangement
//! when that keeps every minimum, order and window in bounds. BSP still refuses an impossible flip.

use rstest::rstest;
use tessera_backend::{BackendEvent, DropTarget};
use tessera_core::commands::Direction;
use tessera_core::geometry::CardinalDirection;

use super::readmission::{desk, edit};
use super::*;

const REFUSED: &str = "The windows of monitor A do not fit";
/// Window 1 needs a column of its own on a monitor 800 pixels high.
const TALL: [(u64, u32); 3] = [(1, 700), (2, 300), (3, 300)];

/// The windows of `heights`, with these minimum heights, on A in `layout`; window 4 on B; the
/// focus on window 2.
fn start(layout: &str, heights: &[(u64, u32)]) -> Fixture {
    let mut inventory = desk();
    let on_a: Vec<u64> = heights.iter().map(|(id, _)| *id).collect();
    inventory
        .windows
        .retain(|w| on_a.contains(&w.window.raw()) || w.window.raw() == 4);
    let config = format!(
        "per-workspace-layouts: false\nlayouts: [tall, bsp, row]\nindependent-layouts-per-output: true\ntessera-output-layouts: {{ A: {layout}, B: row }}\n"
    );
    let mut fx = fixture_with(&config, Some(inventory));
    for (id, height) in heights {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(*id),
            WindowMetadata {
                minimum_size: Some(MinimumClientSize {
                    width: 100,
                    height: *height,
                }),
                ..WindowMetadata::default()
            },
        );
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    let focused = Some(WindowId::new(2));
    edit(&fx, |inventory| inventory.active_window = focused);
    fx.push_event(BackendEvent::ActiveWindowChanged(focused));
    settle(&mut fx);
    assert_eq!(fx.session.state().active_window(), focused, "the setup");
    fx.take_feedback();
    fx
}

fn tiled(fx: &Fixture) -> Vec<u64> {
    let a = output_id(&fx.session, "A");
    let ids = fx.session.state().tiled_window_ids(a);
    ids.into_iter().map(WindowId::raw).collect()
}

fn assert_derived_swap(fx: &mut Fixture) {
    assert_eq!(tiled(fx), [2, 1, 3]);
    assert_eq!(
        frames(fx),
        [
            rect(640, 0, 320, 800),
            rect(0, 0, 640, 800),
            rect(960, 0, 320, 800),
            rect(1280, 0, 1280, 800),
        ]
    );
    assert!(fx.take_feedback().is_empty());
}

#[rstest]
#[case::with_the_main_window(Command::SwapMain)]
#[case::circular(Command::Swap(Direction::Left))]
#[case::by_direction(Command::SwapFocused { direction: Direction::Left })]
#[case::by_cardinal_direction(Command::SwapCardinal(CardinalDirection::Left))]
#[case::named(Command::SwapWindows { left: WindowId::new(1), right: WindowId::new(2) })]
fn a_swap_uses_derived_columns_when_configured_tall_cannot_fit(#[case] command: Command) {
    let mut fx = start("tall", &TALL);
    assert_eq!(tiled(&fx), [1, 2, 3], "the setup");

    fx.handle(Input::Command(command))
        .expect("the derived column arrangement has room after the requested swap");
    settle(&mut fx);

    assert_derived_swap(&mut fx);
}

#[test]
fn a_flip_that_does_not_fit_is_refused() {
    let mut fx = start("bsp", &[(1, 500), (2, 500)]);
    let before = (tiled(&fx), frames(&fx));
    assert_eq!(before.0, [1, 2], "the setup");

    assert!(fx.handle(Input::Command(Command::FlipBspSplit)).is_err());
    settle(&mut fx);

    assert_eq!((tiled(&fx), frames(&fx)), before);
    assert_eq!(fx.take_feedback(), [REFUSED]);
}

/// A named swap uses the windows' output, even when focus is on another output.
#[test]
fn a_named_swap_uses_derived_columns_when_focus_is_elsewhere() {
    let mut fx = start("tall", &TALL);
    let on_b = Some(WindowId::new(4));
    edit(&fx, |inventory| inventory.active_window = on_b);
    fx.push_event(BackendEvent::ActiveWindowChanged(on_b));
    settle(&mut fx);
    fx.take_feedback();

    let swap = Command::SwapWindows {
        left: WindowId::new(1),
        right: WindowId::new(2),
    };
    fx.handle(Input::Command(swap))
        .expect("the named pair fits in the derived three-column arrangement");
    settle(&mut fx);

    assert_derived_swap(&mut fx);
}

/// A drop on another window swaps into the derived arrangement when it fits.
#[test]
fn a_drop_uses_derived_columns_when_configured_tall_cannot_fit() {
    let mut fx = start("tall", &TALL);
    edit(&fx, |inventory| {
        let dragged = &mut inventory.windows[1];
        dragged.frame = rect(40, 40, 640, 400);
        dragged.client = dragged.frame;
    });
    fx.push_event(BackendEvent::WindowDropped {
        window: WindowId::new(2),
        target: DropTarget::OverWindow(WindowId::new(1)),
    });
    settle(&mut fx);

    assert_derived_swap(&mut fx);
}
