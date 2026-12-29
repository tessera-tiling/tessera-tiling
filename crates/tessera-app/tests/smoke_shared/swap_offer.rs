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
    /// Focuses fixture window `index` through the desktop's real input mechanism.
    fn focus_window(&mut self, index: usize);
    /// Reads which fixture window is focused from the compositor.
    fn focused_window(&mut self) -> Option<usize>;
    /// Sends the named configured shortcut through the desktop's real input mechanism.
    fn press_shortcut(&mut self, name: &str);
    /// Presses the named button on the visible notification.
    fn press_button(&mut self, label: &str);
    /// Captures the visible session for the named case.
    fn capture(&mut self, case: &str);
    /// Stops the application and windows started by this fixture.
    fn stop(&mut self);
}

fn tall_session(work: Rect, minimum_sizes: &[(u32, u32)]) -> tessera_core::model::Session {
    use tessera_core::commands::{Command, apply_command};
    use tessera_core::layout::{LayoutId, WindowFrameMargins, WindowId};
    use tessera_core::model::{OutputId, Session, WorkspaceId};
    use tessera_core::observed::Window;
    use tessera_core::overflow::LearnedMinimum;
    let output = OutputId::new(0);
    let mut session = Session::default();
    session.set_work_area(output, work);
    session.set_output_layout(output, LayoutId::Tall);
    session.update_policy(|policy| {
        policy.new_windows_to_main = false;
        policy.window_frame_margins = WindowFrameMargins { enabled: true, smart: false, size: 5 };
    });
    for id in 1..=4 {
        let mut window = Window::new(WindowId::new(id), output, WorkspaceId::new(0));
        window.observed.client = Rect::new(0, 0, 800, 600);
        apply_command(&mut session, Command::AddWindow(Box::new(window))).unwrap();
    }
    assert_eq!(minimum_sizes.len(), 4, "the fixture requires four windows");
    for (index, &(width, height)) in minimum_sizes.iter().enumerate() {
        if width != 0 || height != 0 {
            session.set_declared_minimum(WindowId::new(index as u64 + 1), LearnedMinimum { width, height });
        }
    }
    session
}

/// The four Tall frames predicted by the neutral model, including the declared minima.
pub fn tall_plan(work: Rect, minimum_sizes: &[(u32, u32)]) -> Vec<Rect> {
    use tessera_core::model::OutputId;
    tall_session(work, minimum_sizes).placements_for_output(OutputId::new(0)).unwrap().into_iter().map(|placement| placement.frame).collect()
}

fn same_frames(actual: &[Rect], expected: &[Rect]) -> bool {
    actual.len() == expected.len() && actual.iter().zip(expected).all(|(a, b)| {
        a.x().abs_diff(b.x()) <= 2 && a.y().abs_diff(b.y()) <= 2 && a.width().abs_diff(b.width()) <= 2 && a.height().abs_diff(b.height()) <= 2
    })
}

/// Scales the Tall-to-Wide fixture and proves it on the neutral solver before opening windows.
pub fn wide_offer_minima(work: Rect) -> [(u32, u32); 4] {
    use tessera_core::commands::{Command, apply_command};
    use tessera_core::layout::{LayoutId, WindowId, suggest_builtin_swap_layout};
    use tessera_core::model::OutputId;
    let width = (u64::from(work.width()) * 800 / 1800) as u32;
    let height = (u64::from(work.height()) * 600 / 1129) as u32;
    let minimum_sizes = [(width, height), (0, 0), (width, height), (0, 0)];
    let output = OutputId::new(0);
    let mut session = tall_session(work, &minimum_sizes);
    let before = session.placements_for_output(output).unwrap();
    let tessera_core::CoreError::ExchangeRefused(facts) = apply_command(
        &mut session,
        Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(4),
        },
    )
    .expect_err("scaled fixture must refuse the original swap") else {
        panic!("scaled fixture did not produce an exchange refusal")
    };
    assert_eq!(
        suggest_builtin_swap_layout(&session, &facts).map(|(layout, _)| layout),
        Some(LayoutId::Wide),
        "scaled fixture must suggest Wide"
    );
    assert_eq!(
        session.placements_for_output(output).unwrap(),
        before,
        "refusal changed the fixture"
    );
    minimum_sizes
}

#[test]
fn scaled_xfce_fixture_is_proven_by_the_neutral_solver() {
    let work = Rect::new(0, 0, 2048, 1152).unwrap();
    assert_eq!(
        wide_offer_minima(work),
        [(910, 612), (0, 0), (910, 612), (0, 0)]
    );
}

/// The user's response to the offer.
#[derive(Clone, Copy)]
pub enum Decision {
    Apply,
    Dismiss,
}

/// Starts the application and opens the windows, then waits for three stable reads 200 ms apart matching the neutral Tall plan.
pub fn setup(
    desktop: &mut impl Desktop,
    config: &str,
    minimum_sizes: &[(u32, u32)],
    work: Rect,
) -> Vec<Rect> {
    desktop.start(config);
    desktop.open_windows(minimum_sizes);
    let expected = tall_plan(work, minimum_sizes);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let first = desktop.frames();
        if same_frames(&first, &expected) {
            std::thread::sleep(Duration::from_millis(200));
            let second = desktop.frames();
            if second == first {
                std::thread::sleep(Duration::from_millis(200));
                let third = desktop.frames();
                if third == second {
                    return third;
                }
            }
        }
        assert!(Instant::now() < deadline, "fixture windows not settled on neutral plan {expected:?}: {first:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn focus_fourth(desktop: &mut impl Desktop) {
    desktop.focus_window(3);
    let deadline = Instant::now() + Duration::from_secs(5);
    while desktop.focused_window() != Some(3) {
        assert!(Instant::now() < deadline, "compositor focus never reached window 4: {:?}", desktop.focused_window());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Without minimum-size conflicts, focusing window 4 and pressing `swap-main` must exchange windows 1 and 4.
pub fn shortcut_control(desktop: &mut impl Desktop, output_left: i32) {
    let before = desktop.frames();
    assert_eq!(before.len(), 4, "the control requires four compositor windows");
    assert!(before.iter().all(|frame| frame.x() >= output_left), "control windows are on the wrong output: {before:?}");
    focus_fourth(desktop);
    desktop.press_shortcut("swap-main");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let after = desktop.frames();
        if after.len() == 4 && after[0] == before[3] && after[3] == before[0] && after[1] == before[1] && after[2] == before[2] {
            eprintln!("shortcut control: before {before:?}, after {after:?}");
            return;
        }
        assert!(Instant::now() < deadline, "shortcut did not exchange windows one and four: before {before:?}, after {after:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Focuses window 4, presses `swap-main` and checks the compositor frames around the explicit action.
pub fn exercise(
    desktop: &mut impl Desktop,
    case: &str,
    decision: Decision,
    output_left: i32,
) -> Vec<Rect> {
    let before = desktop.frames();
    assert!(!before.is_empty(), "the compositor returned no fixture windows");
    assert!(before.iter().all(|frame| frame.x() >= output_left), "windows are on the wrong output: {before:?}");
    focus_fourth(desktop);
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
pub fn theme(desktop: &mut impl Desktop, case: &str, config: &str, minimum_sizes: &[(u32, u32)], work: Rect) {
    desktop.stop();
    setup(desktop, config, minimum_sizes, work);
    focus_fourth(desktop);
    desktop.press_shortcut("swap-main");
    desktop.capture(case);
}
