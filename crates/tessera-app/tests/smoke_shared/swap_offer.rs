// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared assertions for a real swap offer; each desktop supplies only its notification controls.

use std::time::{Duration, Instant};
use tessera_core::geometry::Rect;

/// The notification controls of the desktop session under test.
pub trait Desktop {
    /// Presses the named button on the visible notification.
    fn press_button(&mut self, label: &str);
    /// Captures the visible session for the named case.
    fn capture(&mut self, case: &str);
}

/// The user's choice on an offered layout.
#[derive(Clone, Copy)]
pub enum Decision {
    Apply,
    Dismiss,
}

/// Starts the real application and reads the compositor until all fixture windows are on the output.
pub fn setup(
    start_application: impl FnOnce(),
    mut frames: impl FnMut() -> Option<Vec<Rect>>,
    count: usize,
    output_left: i32,
) -> Vec<Rect> {
    start_application();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let actual = frames();
        if let Some(current) = &actual {
            if current.len() == count && current.iter().all(|frame| frame.x() >= output_left) {
                return current.clone();
            }
        }
        assert!(
            Instant::now() < deadline,
            "fixture windows not ready on output: {actual:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Checks real window frames before the swap, before consent and after the named action.
/// `frames` must read the compositor, not a requested or cached layout.
pub fn exercise<D: Desktop>(
    desktop: &mut D,
    case: &str,
    decision: Decision,
    output_left: i32,
    mut frames: impl FnMut() -> Vec<Rect>,
    trigger_and_wait_for_offer: impl FnOnce(&mut D),
) {
    let before = frames();
    assert!(
        !before.is_empty(),
        "the compositor returned no test windows"
    );
    assert!(
        before.iter().all(|frame| frame.x() >= output_left),
        "test windows are on the wrong output: {before:?}"
    );
    trigger_and_wait_for_offer(desktop);
    let offered = frames();
    assert_eq!(offered, before, "the swap moved a window before consent");
    desktop.capture(case);
    desktop.press_button(match decision {
        Decision::Apply => "Use this layout and swap",
        Decision::Dismiss => "Dismiss",
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    match decision {
        Decision::Apply => loop {
            let after = frames();
            if after != before {
                assert!(
                    after.iter().all(|frame| frame.x() >= output_left),
                    "accepted offer moved a window off its output: {after:?}"
                );
                eprintln!("{case}: before {before:?}, after {after:?}");
                break;
            }
            assert!(
                Instant::now() < deadline,
                "accepted offer never changed the window frames: {after:?}"
            );
            std::thread::sleep(Duration::from_millis(100));
        },
        Decision::Dismiss => {
            std::thread::sleep(Duration::from_secs(1));
            let after = frames();
            assert_eq!(after, before, "dismissal moved a window");
            eprintln!("{case}: frames unchanged: {after:?}");
        }
    }
}

/// Presses Undo and waits for the compositor to show the original frames.
pub fn undo(desktop: &mut impl Desktop, mut frames: impl FnMut() -> Vec<Rect>, original: &[Rect]) {
    desktop.press_button("Undo");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let actual = frames();
        if actual == original {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "Undo did not restore the original frames: {actual:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Presses an old offer after its callback lifetime and verifies that no window moves.
pub fn expiry(
    desktop: &mut impl Desktop,
    mut frames: impl FnMut() -> Vec<Rect>,
    lifetime: Duration,
) {
    let before = frames();
    std::thread::sleep(lifetime);
    desktop.press_button("Use this layout and swap");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(frames(), before, "an expired offer moved a window");
}

/// Selects a test theme and captures the real session after the theme has been applied.
pub fn theme(desktop: &mut impl Desktop, case: &str, apply_theme: impl FnOnce()) {
    apply_theme();
    desktop.capture(case);
}
