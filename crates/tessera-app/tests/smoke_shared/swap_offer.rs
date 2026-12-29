// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared real-application swap scenario; desktop implementations supply real input and readback.

use std::time::{Duration, Instant};
use tessera_core::geometry::Rect;

/// A disposable live desktop. Implementations must stop only the processes they started.
pub trait Desktop {
    /// Starts the real Tessera application with the supplied private configuration.
    fn start(&mut self, config: &str);
    /// Opens one fixture window per minimum size, in order, on the test output.
    fn open_windows(&mut self, minimum_sizes: &[(u32, u32)]);
    /// Reads the fixture window frames from the compositor, not from Tessera.
    fn frames(&mut self) -> Vec<Rect>;
    /// Sends the named configured shortcut through the desktop's real input mechanism.
    fn press_shortcut(&mut self, name: &str);
    /// Presses the named button on the visible notification.
    fn press_button(&mut self, label: &str);
    /// Captures the visible session for the named case.
    fn capture(&mut self, case: &str);
    /// Stops the application and windows started by this fixture.
    fn stop(&mut self);
}

/// Scales the proven 1800×1129 Tall-to-Wide fixture to the real work area.
pub fn wide_offer_minima(work: Rect) -> [(u32, u32); 4] {
    let width = (u64::from(work.width()) * 800 / 1800) as u32;
    let height = (u64::from(work.height()) * 600 / 1129) as u32;
    [(width, height), (0, 0), (width, height), (0, 0)]
}

/// The user's response to the offer.
#[derive(Clone, Copy)]
pub enum Decision {
    Apply,
    Dismiss,
}

/// Starts the application and opens the windows, then waits for their frames on the test output.
pub fn setup(
    desktop: &mut impl Desktop,
    config: &str,
    minimum_sizes: &[(u32, u32)],
    output_left: i32,
) -> Vec<Rect> {
    desktop.start(config);
    desktop.open_windows(minimum_sizes);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let actual = desktop.frames();
        if actual.len() == minimum_sizes.len()
            && actual.iter().all(|frame| frame.x() >= output_left)
        {
            return actual;
        }
        assert!(
            Instant::now() < deadline,
            "fixture windows not ready on output: {actual:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Without minimum-size conflicts, the same shortcut must exchange windows one and four.
pub fn shortcut_control(desktop: &mut impl Desktop, output_left: i32) {
    let before = desktop.frames();
    assert_eq!(
        before.len(),
        4,
        "the control requires four compositor windows"
    );
    assert!(
        before.iter().all(|frame| frame.x() >= output_left),
        "control windows are on the wrong output: {before:?}"
    );
    desktop.press_shortcut("swap-main");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let after = desktop.frames();
        if after.len() == 4
            && after[0] == before[3]
            && after[3] == before[0]
            && after[1] == before[1]
            && after[2] == before[2]
        {
            eprintln!("shortcut control: before {before:?}, after {after:?}");
            return;
        }
        assert!(
            Instant::now() < deadline,
            "shortcut did not exchange windows one and four: before {before:?}, after {after:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Uses the interactive swap shortcut and checks the compositor frames around the explicit action.
pub fn exercise(
    desktop: &mut impl Desktop,
    case: &str,
    decision: Decision,
    output_left: i32,
) -> Vec<Rect> {
    let before = desktop.frames();
    assert!(
        !before.is_empty(),
        "the compositor returned no fixture windows"
    );
    assert!(
        before.iter().all(|frame| frame.x() >= output_left),
        "windows are on the wrong output: {before:?}"
    );
    desktop.press_shortcut("swap-main");
    desktop.capture(case);
    assert_eq!(
        desktop.frames(),
        before,
        "the swap moved a window before consent"
    );
    desktop.press_button(match decision {
        Decision::Apply => "Use this layout and swap",
        Decision::Dismiss => "Dismiss",
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    match decision {
        Decision::Apply => loop {
            let after = desktop.frames();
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
                "accepted offer never changed window frames: {after:?}"
            );
            std::thread::sleep(Duration::from_millis(100));
        },
        Decision::Dismiss => {
            std::thread::sleep(Duration::from_secs(1));
            let after = desktop.frames();
            assert_eq!(after, before, "dismissal moved a window");
            eprintln!("{case}: frames unchanged: {after:?}");
        }
    }
    before
}

/// Presses Undo and waits for the compositor to show the original frames.
pub fn undo(desktop: &mut impl Desktop, original: &[Rect]) {
    desktop.press_button("Undo");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let actual = desktop.frames();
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

/// Presses an old visible offer after its callback lifetime and checks that no window moves.
pub fn expiry(desktop: &mut impl Desktop, lifetime: Duration) {
    let before = desktop.frames();
    std::thread::sleep(lifetime);
    desktop.press_button("Use this layout and swap");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(desktop.frames(), before, "an expired offer moved a window");
}

/// Starts a fresh private application configuration, shows an offer and captures the selected theme.
pub fn theme(
    desktop: &mut impl Desktop,
    case: &str,
    config: &str,
    minimum_sizes: &[(u32, u32)],
    output_left: i32,
) {
    desktop.stop();
    setup(desktop, config, minimum_sizes, output_left);
    desktop.press_shortcut("swap-main");
    desktop.capture(case);
}
