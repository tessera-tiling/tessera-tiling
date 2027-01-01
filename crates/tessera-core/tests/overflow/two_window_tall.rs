// SPDX-License-Identifier: GPL-3.0-or-later
//! Two windows with size limits in Tall: the session keeps Tall and places both inside their limits
//! without an overlap, or refuses with a typed error. A swap keeps the same promise.
use tessera_core::CoreError;
use tessera_core::commands::{Command, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowFrameMargins, WindowId};
use tessera_core::model::{OutputId, Session};
use tessera_core::overflow::{LearnedMaximum, LearnedMinimum};

use super::rects::{RectEdges as _, rect};
use super::windows::window;

const OUTPUT: OutputId = OutputId::new(0);

/// The outer minimum and maximum (width, height) of a window; zero is no limit.
type Limits = ((u32, u32), (u32, u32));

const FREE: Limits = ((0, 0), (0, 0));

fn tall(area: Rect, ratio: f64, limits: [Limits; 2]) -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, area);
    state.set_output_layout(OUTPUT, LayoutId::Tall);
    state.update_policy(|policy| {
        policy.new_windows_to_main = false;
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 5,
        };
    });
    for (id, (minimum, maximum)) in (1..).zip(limits) {
        apply_command(&mut state, Command::AddWindow(Box::new(window(id)))).unwrap();
        let id = WindowId::new(id);
        let (width, height) = minimum;
        state.set_declared_minimum(id, LearnedMinimum { width, height });
        let (width, height) = maximum;
        state.set_declared_maximum(id, LearnedMaximum { width, height });
    }
    apply_command(&mut state, Command::SetMainPaneRatio(ratio)).unwrap();
    state
}

/// Whether Tall places both windows. A refusal is typed; a placement keeps every limit.
fn placed(state: &Session, area: Rect, limits: [Limits; 2]) -> bool {
    assert_eq!(state.effective(Some(OUTPUT)).layout(), LayoutId::Tall);
    let frames = match state.placements_for_output(OUTPUT) {
        Ok(placements) => placements,
        Err(CoreError::Layout(error)) if error.is_refusal() => return false,
        Err(error) => panic!("no typed refusal: {error:?}"),
    };
    assert_eq!(frames.len(), 2);
    for placement in &frames {
        let frame = placement.frame;
        let (minimum, maximum) = limits[usize::try_from(placement.window.raw() - 1).unwrap()];
        assert!(
            frame.width() >= minimum.0 && frame.height() >= minimum.1,
            "{frames:?}"
        );
        assert!(maximum.0 == 0 || frame.width() <= maximum.0, "{frames:?}");
        assert!(maximum.1 == 0 || frame.height() <= maximum.1, "{frames:?}");
        assert!(frame.x() >= area.x() && frame.y() >= area.y(), "{frames:?}");
        assert!(
            frame.right() <= area.right() && frame.bottom() <= area.bottom(),
            "{frames:?}"
        );
    }
    assert_eq!(frames[0].frame.intersection(frames[1].frame), None);
    true
}

/// The window on the left side.
fn left(state: &Session) -> Option<WindowId> {
    let frames = state.placements_for_output(OUTPUT).ok()?;
    let first = frames.iter().min_by_key(|placement| placement.frame.x())?;
    Some(first.window)
}

#[test]
fn two_limited_windows_stay_in_tall_or_are_refused_also_after_a_swap() {
    let (laptop, small) = (rect(0, 38, 1728, 1079), rect(0, 25, 1280, 775));
    let wide: Limits = ((800, 600), (0, 0));
    let narrow: Limits = ((360, 400), (700, 0));
    let tall_one: Limits = ((400, 900), (0, 0));
    for (name, area, ratio, limits, fits, swap_fits) in [
        ("both minimums fit", laptop, 0.5, [wide, wide], true, true),
        (
            "the ratio gives way",
            laptop,
            0.75,
            [wide, wide],
            true,
            true,
        ),
        (
            "a maximum beside a minimum",
            laptop,
            0.5,
            [narrow, wide],
            true,
            true,
        ),
        (
            "a maximum beside a free window",
            small,
            0.7,
            [narrow, FREE],
            true,
            true,
        ),
        (
            "the widths do not fit",
            small,
            0.5,
            [wide, wide],
            false,
            false,
        ),
        (
            "the height does not fit",
            small,
            0.5,
            [tall_one, FREE],
            false,
            false,
        ),
    ] {
        let mut state = tall(area, ratio, limits);
        assert_eq!(placed(&state, area, limits), fits, "{name}");
        let before = state.clone();
        let swap = Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2),
        };
        match apply_command(&mut state, swap) {
            Ok(_) => {
                assert_eq!(placed(&state, area, limits), swap_fits, "{name}: swapped");
                if fits && swap_fits {
                    assert_ne!(left(&state), left(&before), "{name}: the sides changed");
                }
            }
            Err(CoreError::ExchangeRefused(_)) => {
                assert!(!swap_fits, "{name}: the swap was refused");
                assert_eq!(state, before, "{name}: a refused swap changes nothing");
            }
            Err(error) => panic!("{name}: no typed refusal: {error:?}"),
        }
    }
}
