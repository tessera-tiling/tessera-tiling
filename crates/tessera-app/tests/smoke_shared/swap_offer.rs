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

/// Scales the Tall-to-Wide fixture and proves it on the neutral solver before opening windows.
pub fn wide_offer_minima(work: Rect) -> [(u32, u32); 4] {
    use tessera_core::commands::{Command, apply_command};
    use tessera_core::layout::{
        LayoutId, WindowFrameMargins, WindowId, suggest_builtin_swap_layout,
    };
    use tessera_core::model::{OutputId, Session, WorkspaceId};
    use tessera_core::observed::Window;
    use tessera_core::overflow::LearnedMinimum;
    let width = (u64::from(work.width()) * 800 / 1800) as u32;
    let height = (u64::from(work.height()) * 600 / 1129) as u32;
    let minimum = LearnedMinimum { width, height };
    let output = OutputId::new(0);
    let mut session = Session::default();
    session.set_work_area(output, work);
    session.set_output_layout(output, LayoutId::Tall);
    session.update_policy(|policy| {
        policy.new_windows_to_main = false;
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 5,
        };
    });
    for id in 1..=4 {
        let mut window = Window::new(WindowId::new(id), output, WorkspaceId::new(0));
        window.observed.client = Rect::new(0, 0, 800, 600);
        apply_command(&mut session, Command::AddWindow(Box::new(window))).unwrap();
    }
    apply_command(&mut session, Command::SetMainPaneRatio(0.751)).unwrap();
    for id in [1, 3] {
        session.set_declared_minimum(WindowId::new(id), minimum);
    }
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
    [(width, height), (0, 0), (width, height), (0, 0)]
}

#[test]
fn scaled_xfce_fixture_is_proven_by_the_neutral_solver() {
    let work = Rect::new(0, 0, 2048, 1127).unwrap();
    assert_eq!(
        wide_offer_minima(work),
        [(910, 598), (0, 0), (910, 598), (0, 0)]
    );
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
