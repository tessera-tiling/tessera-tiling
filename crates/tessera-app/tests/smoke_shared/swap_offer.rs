// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared real-application swap scenario; desktop implementations supply real input and readback.

use std::time::{Duration, Instant};
use tessera_core::geometry::Rect;

#[path = "notify_monitor.rs"]
pub mod notify_monitor;
use notify_monitor::{NotificationMonitor, NotifyEvidence, PictureEvidence, PictureShape};

/// The picture of a swap notice on a Linux service: one layout of 160 × 112 in RGBA.
const NOTICE_PICTURE: PictureShape = PictureShape {
    numbers: [160, 112, 640, 8, 4],
    alpha: true,
    bytes: 160 * 112 * 4,
};

/// Reads the notices the application posts from the moment it was made.
pub trait NoticeWatch {
    /// The first notice not yet read whose body contains `text`.
    fn wait_for(&self, text: &str) -> NotifyEvidence;
    /// How many notices not yet read have `text` in their body.
    fn count(&self, text: &str) -> usize;
}

impl NoticeWatch for NotificationMonitor {
    fn wait_for(&self, text: &str) -> NotifyEvidence {
        Self::wait_for(self, text)
    }

    fn count(&self, text: &str) -> usize {
        Self::count(self, text)
    }
}

/// The notice a picture belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PictureOf {
    Offer,
    Receipt,
}

/// A disposable live desktop. Implementations must stop only the processes they started.
pub trait Desktop {
    /// Starts the real Tessera application with the supplied private configuration.
    fn start(&mut self, config: &str);
    /// Opens the fixture windows and returns their compositor-reported frame extents in the same order.
    fn open_windows(&mut self, minimum_sizes: &[(u32, u32)]) -> Vec<tessera_backend::FrameExtents>;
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
    /// Presses the text of the visible notification, not one of its buttons.
    fn press_body(&mut self);
    /// Captures the visible session for the named case.
    fn capture(&mut self, case: &str);
    /// Reads the text of the visible offer from the desktop notification.
    fn notice_text(&mut self) -> String;
    /// Whether the named button is currently visible on the desktop.
    fn button_visible(&mut self, label: &str) -> bool;
    /// Stops the application and windows started by this fixture.
    fn stop(&mut self);
    /// Watches the notices posted from now on; the session bus of Linux unless the desktop has
    /// another service.
    fn watch_notices(&mut self, test: &str) -> Box<dyn NoticeWatch> {
        Box::new(start_monitor(test))
    }
    /// The shape of the picture this desktop's service is sent.
    fn picture_shape(&self, _of: PictureOf) -> PictureShape {
        NOTICE_PICTURE
    }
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
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 5,
        };
    });
    for id in 1..=minimum_sizes.len() as u64 {
        let mut window = Window::new(WindowId::new(id), output, WorkspaceId::new(0));
        window.observed.client = Rect::new(0, 0, 800, 600);
        apply_command(&mut session, Command::AddWindow(Box::new(window))).unwrap();
    }
    for (index, &(width, height)) in minimum_sizes.iter().enumerate() {
        if width != 0 || height != 0 {
            session.set_declared_minimum(
                WindowId::new(index as u64 + 1),
                LearnedMinimum { width, height },
            );
        }
    }
    session
}

fn ordered_frames(session: &tessera_core::model::Session) -> Vec<Rect> {
    let mut placements = session
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("the neutral layout fits");
    placements.sort_by_key(|placement| placement.window);
    placements
        .into_iter()
        .map(|placement| placement.frame)
        .collect()
}

/// The four Tall frames predicted by the neutral model, including the declared minima.
pub fn tall_plan(work: Rect, minimum_sizes: &[(u32, u32)]) -> Vec<Rect> {
    ordered_frames(&tall_session(work, minimum_sizes))
}

/// Converts client minimums to frame minimums using each window's observed decoration.
pub fn frame_minima(
    minimum_sizes: &[(u32, u32)],
    extents: &[tessera_backend::FrameExtents],
) -> Vec<(u32, u32)> {
    assert_eq!(
        minimum_sizes.len(),
        extents.len(),
        "every fixture window needs observed frame extents"
    );
    minimum_sizes
        .iter()
        .zip(extents)
        .map(|(&(width, height), extent)| {
            (
                if width == 0 {
                    0
                } else {
                    width
                        .checked_add(extent.horizontal())
                        .expect("frame minimum width")
                },
                if height == 0 {
                    0
                } else {
                    height
                        .checked_add(extent.vertical())
                        .expect("frame minimum height")
                },
            )
        })
        .collect()
}

#[test]
fn frame_minimum_includes_reported_decorations() {
    use tessera_backend::FrameExtents;
    let minima = [(910, 612), (0, 0), (910, 612), (0, 0)];
    let extents = [FrameExtents::new(1, 1, 24, 1); 4];
    assert_eq!(
        frame_minima(&minima, &extents),
        [(912, 637), (0, 0), (912, 637), (0, 0)]
    );
}

/// The suggested layout and its exact frames in original window order.
pub struct ExpectedOffer {
    pub layout: tessera_core::layout::LayoutId,
    pub frames: Vec<Rect>,
    /// The suggested layout is not in the configured cycle, so the offer says so.
    pub outside_cycle: bool,
}

/// Refuses swap 1↔4 using the configured cycle, then stages the suggested layout and frames.
pub fn prove_offer(
    work: Rect,
    minimum_sizes: &[(u32, u32)],
    cycle: &[tessera_core::layout::LayoutId],
) -> ExpectedOffer {
    use tessera_core::commands::{Command, apply_command, stage_swap};
    use tessera_core::layout::{WindowId, suggest_builtin_swap_layout};
    use tessera_core::model::OutputId;
    let output = OutputId::new(0);
    let mut session = tall_session(work, minimum_sizes);
    session
        .set_configured_layouts(cycle.to_vec())
        .expect("fixture layout cycle");
    let before = ordered_frames(&session);
    let left = WindowId::new(1);
    let right = WindowId::new(4);
    let tessera_core::CoreError::ExchangeRefused(facts) =
        apply_command(&mut session, Command::SwapWindows { left, right })
            .expect_err("fixture must refuse the original swap")
    else {
        panic!("fixture did not produce an exchange refusal")
    };
    let layout = suggest_builtin_swap_layout(&session, &facts)
        .map(|(layout, _)| layout)
        .expect("fixture must suggest a layout");
    assert_eq!(
        ordered_frames(&session),
        before,
        "refusal changed the fixture"
    );
    let mut staged = stage_swap(&session, left, right).expect("the exchange can be staged");
    staged.set_output_layout(output, layout);
    ExpectedOffer {
        layout,
        frames: ordered_frames(&staged),
        outside_cycle: !cycle.contains(&layout),
    }
}

/// Scales the fixture and checks the neutral solver before opening windows.
pub fn scaled_offer_minima(
    work: Rect,
    cycle: &[tessera_core::layout::LayoutId],
) -> [(u32, u32); 4] {
    let width = (u64::from(work.width()) * 800 / 1800) as u32;
    let height = (u64::from(work.height()) * 600 / 1129) as u32;
    let minimum_sizes = [(width, height), (0, 0), (width, height), (0, 0)];
    let _ = prove_offer(work, &minimum_sizes, cycle);
    minimum_sizes
}

/// Proves no built-in alternative for swapping the main window with the selected window.
pub fn prove_no_fit(
    work: Rect,
    minima: &[(u32, u32)],
    cycle: &[tessera_core::layout::LayoutId],
    focus_index: usize,
) {
    use tessera_core::commands::{Command, apply_command};
    use tessera_core::layout::{WindowId, suggest_builtin_swap_layout};
    assert!(focus_index > 0 && focus_index < minima.len());
    let mut session = tall_session(work, minima);
    session
        .set_configured_layouts(cycle.to_vec())
        .expect("fixture layout cycle");
    let before = ordered_frames(&session);
    let tessera_core::CoreError::ExchangeRefused(facts) = apply_command(
        &mut session,
        Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(focus_index as u64 + 1),
        },
    )
    .expect_err("no-fit fixture must refuse the original swap") else {
        panic!("no-fit fixture did not produce an exchange refusal")
    };
    assert!(
        suggest_builtin_swap_layout(&session, &facts).is_none(),
        "the fixture has a built-in alternative"
    );
    assert_eq!(
        ordered_frames(&session),
        before,
        "refusal changed the no-fit fixture"
    );
}

/// Finds four windows that fit Tall but have no built-in alternative after swapping windows 1 and 4.
pub fn scaled_no_fit_minima(
    work: Rect,
    cycle: &[tessera_core::layout::LayoutId],
) -> [(u32, u32); 4] {
    use tessera_core::commands::{Command, apply_command};
    use tessera_core::layout::{WindowId, suggest_builtin_swap_layout};
    let width = |percent: u64| (u64::from(work.width()) * percent / 100) as u32;
    let height = |percent: u64| (u64::from(work.height()) * percent / 100) as u32;
    let mut initial_rejected = 0;
    let mut swap_not_refused = 0;
    let mut alternative_found = 0;
    let mut alternatives = std::collections::BTreeMap::<&'static str, usize>::new();
    for first_width in [35, 42, 48] {
        for second_width in [25, 35, 45] {
            for third_width in [25, 35, 45] {
                for fourth_width in [25, 35, 45] {
                    for first_height in [80, 85, 90] {
                        for second_height in [20, 25, 30] {
                            for third_height in [20, 25, 30] {
                                'candidate: for fourth_height in [20, 25, 30] {
                                    let minima = [
                                        (width(first_width), height(first_height)),
                                        (width(second_width), height(second_height)),
                                        (width(third_width), height(third_height)),
                                        (width(fourth_width), height(fourth_height)),
                                    ];
                                    // Frame decorations measured on GNOME, KDE and Xfce respectively.
                                    for (horizontal, vertical) in [(0, 0), (0, 28), (2, 25)] {
                                        let frames =
                                            minima.map(|(w, h)| (w + horizontal, h + vertical));
                                        let mut session = tall_session(work, &frames);
                                        session
                                            .set_configured_layouts(cycle.to_vec())
                                            .expect("fixture layout cycle");
                                        if session
                                            .placements_for_output(
                                                tessera_core::model::OutputId::new(0),
                                            )
                                            .is_err()
                                        {
                                            initial_rejected += 1;
                                            continue 'candidate;
                                        }
                                        let Err(tessera_core::CoreError::ExchangeRefused(facts)) =
                                            apply_command(
                                                &mut session,
                                                Command::SwapWindows {
                                                    left: WindowId::new(1),
                                                    right: WindowId::new(4),
                                                },
                                            )
                                        else {
                                            swap_not_refused += 1;
                                            continue 'candidate;
                                        };
                                        if let Some((layout, _)) =
                                            suggest_builtin_swap_layout(&session, &facts)
                                        {
                                            alternative_found += 1;
                                            *alternatives.entry(layout.key()).or_default() += 1;
                                            continue 'candidate;
                                        }
                                    }
                                    return minima;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    panic!(
        "no no-fit fixture for {work:?}: {initial_rejected} initial layouts rejected, {swap_not_refused} swaps not refused, {alternative_found} alternatives found: {alternatives:?}"
    );
}

#[test]
fn no_fit_minima_are_proven_for_desktop_work_areas() {
    use tessera_core::layout::LayoutId;
    let cycle = [LayoutId::Tall, LayoutId::Wide];
    for (work, extents) in [
        (
            Rect::new(1920, 0, 1600, 900).unwrap(),
            tessera_backend::FrameExtents::new(0, 0, 28, 0),
        ),
        (
            Rect::new(1920, 0, 1920, 1080).unwrap(),
            tessera_backend::FrameExtents::new(0, 0, 0, 0),
        ),
        (
            Rect::new(2048, 0, 2048, 1152).unwrap(),
            tessera_backend::FrameExtents::new(1, 1, 24, 1),
        ),
    ] {
        let minima = scaled_no_fit_minima(work, &cycle);
        let frames = frame_minima(&minima, &[extents; 4]);
        prove_no_fit(work, &frames, &cycle, 3);
    }
}

#[test]
fn scaled_xfce_fixture_is_proven_by_the_neutral_solver() {
    let work = Rect::new(0, 0, 2048, 1152).unwrap();
    assert_eq!(
        scaled_offer_minima(
            work,
            &[
                tessera_core::layout::LayoutId::Tall,
                tessera_core::layout::LayoutId::Wide
            ]
        ),
        [(910, 612), (0, 0), (910, 612), (0, 0)]
    );
}

/// The user's response to the offer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    Apply,
    Dismiss,
}

/// Measured frame minima used by the neutral solver.
pub struct Setup {
    pub frame_minima: Vec<(u32, u32)>,
}

/// Starts the application and waits for three stable reads matching the neutral Tall plan.
pub fn setup(
    desktop: &mut impl Desktop,
    config: &str,
    minimum_sizes: &[(u32, u32)],
    work: Rect,
) -> Setup {
    desktop.start(config);
    let extents = desktop.open_windows(minimum_sizes);
    let minima = frame_minima(minimum_sizes, &extents);
    let expected = tall_plan(work, &minima);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let first = desktop.frames();
        if first == expected {
            std::thread::sleep(Duration::from_millis(200));
            let second = desktop.frames();
            if second == first {
                std::thread::sleep(Duration::from_millis(200));
                let third = desktop.frames();
                if third == second {
                    return Setup {
                        frame_minima: minima,
                    };
                }
            }
        }
        assert!(
            Instant::now() < deadline,
            "fixture windows not settled on neutral plan {expected:?}: {first:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn focus_fourth(desktop: &mut impl Desktop) {
    desktop.focus_window(3);
    let deadline = Instant::now() + Duration::from_secs(5);
    while desktop.focused_window() != Some(3) {
        assert!(
            Instant::now() < deadline,
            "compositor focus never reached window 4: {:?}",
            desktop.focused_window()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Without minimum-size conflicts, focusing window 4 and pressing `swap-main` must exchange windows 1 and 4.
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
    focus_fourth(desktop);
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

/// Finds the card of the real controller through AT-SPI and presses `label` when one is given.
pub fn hud_card(pid: u32, says: &str, label: Option<&str>) {
    let probe = r#"import gi, sys, time
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi
Atspi.init()
def walk(node):
    if not node: return
    yield node
    for i in range(node.get_child_count()):
        yield from walk(node.get_child_at_index(i))
deadline = time.monotonic() + 8
while time.monotonic() < deadline:
    root = Atspi.get_desktop(0)
    for i in range(root.get_child_count()):
        app = root.get_child_at_index(i)
        if not app or app.get_process_id() != int(sys.argv[1]): continue
        visible = [n for n in walk(app) if n.get_state_set().contains(Atspi.StateType.SHOWING)]
        if not any(sys.argv[2] in (n.get_name() or '') for n in visible): continue
        if len(sys.argv) == 3: sys.exit(0)
        for n in visible:
            if n.get_name() == sys.argv[3] and n.get_role_name() in ('button', 'push button'):
                if not n.do_action(0): raise SystemExit('the button refused the press')
                sys.exit(0)
    time.sleep(.1)
raise SystemExit('the controller did not show its accessible swap HUD: ' + ' / '.join(sys.argv[2:]))"#;
    let result = std::process::Command::new("/usr/bin/python3")
        .args(["-c", probe, &pid.to_string(), says])
        .args(label)
        .output()
        .expect("start the HUD accessibility probe");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

/// Waits until the compositor shows `expected`.
pub fn wait_for_frames(desktop: &mut impl Desktop, expected: &[Rect], what: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let actual = desktop.frames();
        if actual == expected {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{what} did not reach {expected:?}: {actual:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Shows the HUD of the real controller, captures it, accepts the offer and takes it back. The
/// card never takes the focus and nothing goes to the notification service.
pub fn hud_offer(
    desktop: &mut impl Desktop,
    pid: u32,
    expected: &ExpectedOffer,
    capture: impl FnOnce(),
) {
    let before = desktop.frames();
    focus_fourth(desktop);
    let monitor = desktop.watch_notices("swap_hud");
    desktop.press_shortcut("swap-main");
    hud_card(pid, "This swap does not fit here", None);
    capture();
    assert_eq!(
        desktop.frames(),
        before,
        "the offer moved a window without consent"
    );
    assert_eq!(desktop.focused_window(), Some(3), "the HUD took the focus");
    hud_card(
        pid,
        "This swap does not fit here",
        Some("Use this layout and swap"),
    );
    wait_for_frames(desktop, &expected.frames, "the accepted offer");
    assert_eq!(
        desktop.focused_window(),
        Some(3),
        "the press on the HUD moved the focus"
    );
    hud_card(pid, "swapped places", Some("Undo"));
    wait_for_frames(desktop, &before, "Undo");
    assert_eq!(
        monitor.count("swap"),
        0,
        "the HUD channel also posted a system notification"
    );
}

fn start_monitor(test: &str) -> NotificationMonitor {
    NotificationMonitor::start().unwrap_or_else(|| {
        tessera_backend_test_support::live_session::exit_unrun(
            test,
            "notification monitor",
            "the session bus did not allow monitoring",
        )
    })
}

/// A swap notice carries the picture of the core and only the buttons it names: no `default`
/// action, so a press on its text does nothing.
fn assert_sent(test: &str, sent: &NotifyEvidence, picture: PictureShape, labels: &[&str]) {
    match sent.picture {
        PictureEvidence::Data(shape) => {
            assert_eq!(shape, picture, "{test}: the picture has another shape")
        }
        PictureEvidence::Present | PictureEvidence::Absent => {
            panic!("{test}: the notice did not send its image data")
        }
        PictureEvidence::Unobservable => tessera_backend_test_support::live_session::exit_unrun(
            test,
            "notification call",
            "the image hint could not be observed",
        ),
    }
    let (keys, shown): (Vec<_>, Vec<_>) = sent
        .actions
        .chunks(2)
        .map(|pair| (pair[0].as_str(), pair.get(1).map_or("", String::as_str)))
        .unzip();
    assert_eq!(shown, labels, "{test}: the buttons of the notice");
    assert!(!keys.contains(&"default"), "{test}: {keys:?}");
}

/// Focuses window 4, presses `swap-main` and checks the compositor frames around the explicit action.
pub fn exercise(
    desktop: &mut impl Desktop,
    case: &str,
    decision: Decision,
    output_left: i32,
    expected: &ExpectedOffer,
    localizer: &tessera_i18n::Localizer,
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
    focus_fourth(desktop);
    let monitor = desktop.watch_notices("swap_offer");
    desktop.press_shortcut("swap-main");
    desktop.capture(case);
    let text = desktop.notice_text();
    let expected_name = tessera_ui::preferences::layout_label(expected.layout, localizer);
    assert!(
        text.contains(&expected_name),
        "notice did not name the suggested layout {expected_name:?}: {text:?}"
    );
    assert_eq!(
        text.contains(&localizer.text("ui-swap-offer-outside")),
        expected.outside_cycle,
        "the note about the cycle: {text:?}"
    );
    let sent = monitor.wait_for(&expected_name);
    let apply = localizer.text("ui-swap-offer-apply");
    let dismiss = localizer.text("ui-swap-offer-dismiss");
    assert_sent(
        "swap_offer",
        &sent,
        desktop.picture_shape(PictureOf::Offer),
        &[&apply, &dismiss],
    );
    assert_eq!(
        desktop.frames(),
        before,
        "the swap moved a window before consent"
    );
    assert_eq!(
        monitor.count(&expected_name),
        0,
        "the offer was posted more than once"
    );
    match decision {
        Decision::Apply => {
            desktop.press_button(&apply);
            wait_for_frames(desktop, &expected.frames, "the accepted offer");
            let undo = localizer.text("ui-swap-offer-undo");
            let receipt = monitor.wait_for("swapped places");
            assert_sent(
                "swap_receipt",
                &receipt,
                desktop.picture_shape(PictureOf::Receipt),
                &[&undo],
            );
        }
        Decision::Dismiss => {
            desktop.press_button(&dismiss);
            std::thread::sleep(Duration::from_secs(1));
            assert_eq!(desktop.frames(), before, "dismissal moved a window");
        }
    }
    eprintln!("{case}: before {before:?}, after {:?}", desktop.frames());
    before
}

/// Presses Undo and waits for the compositor to show the original frames.
pub fn undo(desktop: &mut impl Desktop, original: &[Rect]) {
    desktop.press_button("Undo");
    wait_for_frames(desktop, original, "Undo");
}

/// Presses the text of the visible offer: a swap is accepted by its button alone.
pub fn body_press(desktop: &mut impl Desktop) {
    let before = desktop.frames();
    desktop.press_body();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        assert_eq!(
            desktop.frames(),
            before,
            "a press on the text moved a window"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// What could be observed after the action lifetime.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExpiryObservation {
    NoVisibleButton,
    StaleButtonRejected,
}

/// A vanished button proves no movement, but only a visible stale button tests its callback.
pub fn expiry(desktop: &mut impl Desktop, lifetime: Duration) -> ExpiryObservation {
    let before = desktop.frames();
    assert!(
        desktop.button_visible("Use this layout and swap"),
        "expiry check requires an initially visible action"
    );
    std::thread::sleep(lifetime);
    let observation = if desktop.button_visible("Use this layout and swap") {
        desktop.press_button("Use this layout and swap");
        ExpiryObservation::StaleButtonRejected
    } else {
        ExpiryObservation::NoVisibleButton
    };
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(desktop.frames(), before, "an expired offer moved a window");
    observation
}

/// Checks a no-fit notice without accepting image or action as evidence of a suggestion.
pub fn no_fit(desktop: &mut impl Desktop, case: &str, focus_index: usize, expected_text: &str) {
    let before = desktop.frames();
    desktop.focus_window(focus_index);
    let deadline = Instant::now() + Duration::from_secs(5);
    while desktop.focused_window() != Some(focus_index) {
        assert!(
            Instant::now() < deadline,
            "no-fit window did not receive compositor focus"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let monitor = desktop.watch_notices("swap_no_fit");
    desktop.press_shortcut("swap-main");
    desktop.capture(case);
    let text = desktop.notice_text();
    assert!(
        text.contains(expected_text),
        "no-fit explanation missing {expected_text:?}: {text:?}"
    );
    let sent = monitor.wait_for(expected_text);
    match sent.picture {
        PictureEvidence::Absent => {}
        PictureEvidence::Present | PictureEvidence::Data(_) => {
            panic!("no-fit Notify call contains an image hint")
        }
        PictureEvidence::Unobservable => tessera_backend_test_support::live_session::exit_unrun(
            "swap_no_fit",
            "notification call",
            "the image hint could not be observed",
        ),
    }
    assert!(
        sent.actions.is_empty(),
        "no-fit Notify call contains actions: {:?}",
        sent.actions
    );
    assert!(
        !desktop.button_visible("Use this layout and swap"),
        "no-fit notice offers an action"
    );
    assert!(
        !desktop.button_visible("Dismiss"),
        "no-fit notice offers dismissal"
    );
    assert_eq!(desktop.frames(), before, "no-fit exchange moved a window");
}

/// Starts a fresh private application configuration, shows an offer and captures the selected theme.
pub fn theme(
    desktop: &mut impl Desktop,
    case: &str,
    config: &str,
    minimum_sizes: &[(u32, u32)],
    work: Rect,
    cycle: &[tessera_core::layout::LayoutId],
) {
    desktop.stop();
    // The suggestion depends on the frame minima, which include the decorations of this desktop.
    let setup = setup(desktop, config, minimum_sizes, work);
    let expected_name = tessera_ui::preferences::layout_label(
        prove_offer(work, &setup.frame_minima, cycle).layout,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    focus_fourth(desktop);
    let monitor = desktop.watch_notices("swap_theme");
    desktop.press_shortcut("swap-main");
    desktop.capture(case);
    let sent = monitor.wait_for(&expected_name);
    assert_sent(
        "swap_theme",
        &sent,
        desktop.picture_shape(PictureOf::Offer),
        &["Use this layout and swap", "Dismiss"],
    );
}
