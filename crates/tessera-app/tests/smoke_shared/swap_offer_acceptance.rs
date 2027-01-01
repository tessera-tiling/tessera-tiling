// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks of the shared swap scenario on the real application: the card and the notice each alone,
//! refusal, motion and the answer from Layouts. The including module names the scenario
//! `swap_offer`. The checks read and press the windows through the accessibility bus of Linux, or
//! through the methods that a desktop of another system implements.

use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;
use tessera_ui::preview::artwork::PASS_MS;

use super::swap_offer::{
    Desktop, ExpectedOffer, body_press, focus_fourth, hud_card, wait_for_frames,
};

const TITLE: &str = "This swap does not fit here";
const APPLY: &str = "Use this layout and swap";
const OUTSIDE: &str = "This layout is not in your cycle.";
/// How long nothing may move after a press that must change nothing.
const WATCHED: Duration = Duration::from_secs(3);

/// A visible accessible node of an application.
#[derive(Clone, Debug)]
pub struct Said {
    /// A button is `button`, whatever the desktop calls it.
    pub role: String,
    pub name: String,
}

/// What these checks need of the real application besides the shared scenario.
pub trait Application: Desktop {
    /// The process that shows the card.
    fn pid(&self) -> u32;
    /// Whether that process has a window on the screen, as the window system tells it.
    fn has_window(&mut self) -> bool;
    /// Opens Preferences at Layouts in the application.
    fn open_layouts(&mut self) {
        open_layouts();
    }
    /// What a reader finds in the windows of `pid`.
    fn said(&mut self, pid: u32) -> Vec<Said> {
        said(pid)
    }
    /// Presses the button `label` of the window of `pid` that shows `says`.
    fn press(&mut self, pid: u32, says: &str, label: &str) {
        hud_card(pid, says, Some(label));
    }
}

/// Asks the running application for its Layouts page over the session bus. A second process
/// would only hand the request over: the window belongs to the first one.
pub fn open_layouts() {
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    let asked = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            tessera_ui::APPLICATION_ID,
            "--object-path",
            "/app/tesseratiling/Tessera",
            "--method",
            "org.freedesktop.Application.ActivateAction",
            &preferences_page_action(SectionId::Layouts),
            "@av []",
            "@a{sv} {}",
        ])
        .output()
        .expect("gdbus is installed");
    assert!(
        asked.status.success(),
        "the application did not take the request for Layouts: {}",
        String::from_utf8_lossy(&asked.stderr)
    );
}

/// The visible accessible nodes of `pid` now; empty while it shows none.
fn said(pid: u32) -> Vec<Said> {
    let probe = r#"import gi, json, sys
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi, GLib
Atspi.init()
def walk(node):
    if not node: return
    yield node
    for i in range(node.get_child_count()):
        yield from walk(node.get_child_at_index(i))
found = []
root = Atspi.get_desktop(0)
for i in range(root.get_child_count()):
    try:
        app = root.get_child_at_index(i)
        if app and app.get_process_id() == int(sys.argv[1]):
            found += [[n.get_role_name(), n.get_name() or ''] for n in walk(app) if n.get_state_set().contains(Atspi.StateType.SHOWING)]
    except GLib.Error:
        pass  # A node that left during the walk: the caller reads again.
print(json.dumps(found))"#;
    let result = std::process::Command::new("/usr/bin/python3")
        .args(["-c", probe, &pid.to_string()])
        .output()
        .expect("start the accessibility probe");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice::<Vec<(String, String)>>(&result.stdout)
        .expect("the nodes as JSON")
        .into_iter()
        .map(|(role, name)| Said { role, name })
        .collect()
}

fn says(said: &[Said], text: &str) -> bool {
    said.iter().any(|node| node.name.contains(text))
}

fn buttons(said: &[Said]) -> Vec<&str> {
    said.iter()
        .filter(|node| matches!(node.role.as_str(), "button" | "push button"))
        .map(|node| node.name.as_str())
        .collect()
}

/// Reads the windows of `pid` until one says `text`.
fn wait_said<D: Application>(desktop: &mut D, pid: u32, text: &str) -> Vec<Said> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let said = desktop.said(pid);
        if says(&said, text) {
            return said;
        }
        assert!(
            Instant::now() < deadline,
            "{pid} never said {text:?}: {said:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn undisturbed(desktop: &mut impl Desktop, frames: &[Rect], what: &str) {
    let until = Instant::now() + WATCHED;
    while Instant::now() < until {
        assert_eq!(desktop.frames(), frames, "{what} moved a window");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The frames once one of `windows` fixture windows is gone and the others stand still.
fn without_one(desktop: &mut impl Desktop, windows: usize) -> Vec<Rect> {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut after = desktop.frames();
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let next = desktop.frames();
        if next.len() + 1 == windows && next == after {
            return after;
        }
        assert!(
            Instant::now() < deadline,
            "the frames never settled: {next:?}"
        );
        after = next;
    }
}

/// An offer whose windows changed while its button still stood is refused: the press moves
/// nothing. `disturb` takes one fixture window away; the press comes within the action
/// lifetime, so this is not the expiry refusal.
pub fn stale<D: Desktop>(desktop: &mut D, lifetime: Duration, disturb: impl FnOnce(&mut D)) {
    focus_fourth(desktop);
    desktop.press_shortcut("swap-main");
    let shown = Instant::now();
    // GNOME shows the buttons of a notice in its opened tray, which the capture opens.
    desktop.capture("stale");
    assert!(desktop.button_visible(APPLY), "no offer to go stale");
    let windows = desktop.frames().len();
    disturb(desktop);
    let after = without_one(desktop, windows);
    assert!(
        desktop.button_visible(APPLY),
        "the button left before it could be pressed"
    );
    desktop.press_button(APPLY);
    assert!(
        shown.elapsed() < lifetime,
        "the press came after the offer expired"
    );
    undisturbed(desktop, &after, "a stale offer");
}

/// The card of a refused swap, and what stood before it.
struct Card {
    asked: Instant,
    before: Vec<Rect>,
    watch: Box<dyn super::swap_offer::NoticeWatch>,
    said: Vec<Said>,
}

/// Asks for the swap that does not fit and reads the card once it says `text`.
fn card<D: Application>(desktop: &mut D, text: &str) -> Card {
    let before = desktop.frames();
    focus_fourth(desktop);
    let watch = desktop.watch_notices("swap_hud");
    desktop.press_shortcut("swap-main");
    let asked = Instant::now();
    let pid = desktop.pid();
    let said = wait_said(desktop, pid, text);
    assert!(says(&said, TITLE), "the card has no title: {said:?}");
    // Accessibility can expose the words before the entrance fade makes the window visible.
    let deadline = Instant::now() + Duration::from_secs(3);
    while !desktop.has_window() {
        assert!(Instant::now() < deadline, "the card is no window of {pid}");
        std::thread::sleep(Duration::from_millis(50));
    }
    Card {
        asked,
        before,
        watch,
        said,
    }
}

impl Card {
    /// The card kept the focus and the notification service out of it.
    fn alone(&self, desktop: &mut impl Desktop) {
        assert_eq!(desktop.focused_window(), Some(3), "the card took the focus");
        assert_eq!(
            self.watch.count("swap"),
            0,
            "the card channel also posted a system notification"
        );
    }
}

/// Dismiss on the card takes it away before its time and moves nothing.
pub fn hud_dismiss<D: Application>(desktop: &mut D, lifetime: Duration, expected: &ExpectedOffer) {
    let card = card(desktop, TITLE);
    assert_eq!(
        says(&card.said, OUTSIDE),
        expected.outside_cycle,
        "the note about the cycle: {:?}",
        card.said
    );
    let pid = desktop.pid();
    desktop.press(pid, TITLE, "Dismiss");
    while desktop.has_window() {
        assert!(
            card.asked.elapsed() < lifetime,
            "the card stayed after Dismiss"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    undisturbed(desktop, &card.before, "Dismiss");
    card.alone(desktop);
}

/// Without a layout that fits the card explains and offers nothing.
pub fn hud_no_fit<D: Application>(desktop: &mut D) {
    let card = card(desktop, "No other layout has room");
    assert_eq!(
        buttons(&card.said),
        [""; 0],
        "a card without a suggestion has a button"
    );
    undisturbed(desktop, &card.before, "the explanation");
    card.alone(desktop);
}

/// The card asks first, its button exchanges the windows and the button of its receipt takes the
/// exchange back. It says when the layout is outside the cycle.
pub fn hud_accept<D: Application>(desktop: &mut D, expected: &ExpectedOffer) {
    let card = card(desktop, TITLE);
    assert_eq!(
        says(&card.said, OUTSIDE),
        expected.outside_cycle,
        "the note about the cycle: {:?}",
        card.said
    );
    assert_eq!(
        desktop.frames(),
        card.before,
        "the offer moved a window without consent"
    );
    card.alone(desktop);
    let pid = desktop.pid();
    desktop.press(pid, TITLE, APPLY);
    wait_for_frames(desktop, &expected.frames, "the accepted offer");
    desktop.press(pid, "swapped places", "Undo");
    wait_for_frames(desktop, &card.before, "Undo on the card");
    card.alone(desktop);
}

/// The card of an offer outside the cycle says so, applies and undoes.
pub fn hud_outside<D: Application>(desktop: &mut D, expected: &ExpectedOffer) {
    assert!(expected.outside_cycle, "the fixture stays in the cycle");
    hud_accept(desktop, expected);
}

/// The card refuses an offer whose windows changed, before the offer expires.
pub fn hud_stale<D: Application>(
    desktop: &mut D,
    lifetime: Duration,
    disturb: impl FnOnce(&mut D),
) {
    let card = card(desktop, TITLE);
    disturb(desktop);
    let after = without_one(desktop, card.before.len());
    let pid = desktop.pid();
    desktop.press(pid, TITLE, APPLY);
    assert!(
        card.asked.elapsed() < lifetime,
        "the press came after the offer expired"
    );
    undisturbed(desktop, &after, "a stale offer");
}

/// With the system channel chosen the notice comes and no card does. `hud_dismiss` shows that
/// `has_window` finds a card.
pub fn system_channel_alone<D: Application>(desktop: &mut D) {
    let before = desktop.frames();
    focus_fourth(desktop);
    assert!(
        !desktop.has_window(),
        "a window of the application stood before the offer"
    );
    let watch = desktop.watch_notices("swap_channel");
    assert_eq!(
        watch.count(TITLE),
        0,
        "the notice of an earlier request still stands"
    );
    desktop.press_shortcut("swap-main");
    watch.wait_for(TITLE);
    let until = Instant::now() + WATCHED;
    while Instant::now() < until {
        assert!(
            !desktop.has_window(),
            "the system channel also showed a card"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(desktop.frames(), before, "the offer moved a window");
}

/// Shows an offer and presses its text, which answers nothing.
pub fn press_the_text(desktop: &mut impl Desktop) {
    focus_fourth(desktop);
    desktop.press_shortcut("swap-main");
    desktop.capture("layouts");
    body_press(desktop);
}

/// The current offer waits on Layouts: its button there applies it, the open page follows the
/// session from the offer to its Undo, and that button takes the exchange back.
pub fn accept_from_layouts<D: Application>(desktop: &mut D, expected: &ExpectedOffer) {
    let before = desktop.frames();
    desktop.open_layouts();
    let pid = desktop.pid();
    let offered = wait_said(desktop, pid, TITLE);
    for label in [APPLY, "Dismiss"] {
        assert!(
            buttons(&offered).contains(&label),
            "Layouts offers no {label:?}: {offered:?}"
        );
    }
    assert_eq!(desktop.frames(), before, "opening Layouts moved a window");
    desktop.press(pid, TITLE, APPLY);
    wait_for_frames(desktop, &expected.frames, "the offer accepted on Layouts");
    let accepted = wait_said(desktop, pid, "swapped places");
    assert!(
        buttons(&accepted).contains(&"Undo") && !buttons(&accepted).contains(&APPLY),
        "Layouts did not follow the accepted offer: {accepted:?}"
    );
    desktop.press(pid, "swapped places", "Undo");
    wait_for_frames(desktop, &before, "Undo on Layouts");
}

/// Readings further apart than this can miss the motion of a pass.
const LONGEST_STEP: Duration = Duration::from_secs(1);

/// How often the picture changes over one whole pass. `read` gives the age it has at most and its
/// pixels. Two readings alone can fall on two rests of the pass that look the same, and readings
/// that begin after the first pass can end in the final still.
fn changes(mut read: impl FnMut() -> (Duration, Vec<u8>)) -> usize {
    let (start, mut last) = read();
    assert!(
        start < Duration::from_millis(PASS_MS.into()),
        "the first reading came {start:?} after the shortcut, past the first pass"
    );
    let mut before = start;
    let mut changes = 0;
    loop {
        let (at, next) = read();
        let step = at.saturating_sub(before);
        assert!(
            step <= LONGEST_STEP,
            "readings {step:?} apart cannot tell motion"
        );
        before = at;
        changes += usize::from(next != last);
        last = next;
        if at.saturating_sub(start) >= Duration::from_millis(PASS_MS.into()) {
            return changes;
        }
    }
}

/// How often the card that `press` brings changes over one pass. The window is watched while
/// `press` runs, which can end long after the card came, and its age counts from the last look
/// that found none.
fn motion_after(press: impl FnOnce(), mut pixels: impl FnMut() -> Option<Vec<u8>> + Send) -> usize {
    let mut absent = Instant::now();
    assert!(pixels().is_none(), "a HUD stood before the shortcut");
    std::thread::scope(|scope| {
        let watched = scope.spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(20);
            loop {
                let looked = Instant::now();
                if pixels().is_some() {
                    break;
                }
                absent = looked;
                assert!(looked < deadline, "the HUD window never came");
                std::thread::sleep(Duration::from_millis(50));
            }
            // Past the entrance of the card.
            std::thread::sleep(Duration::from_millis(600));
            changes(|| {
                std::thread::sleep(Duration::from_millis(100));
                let picture = pixels().expect("the HUD still stands");
                (absent.elapsed(), picture)
            })
        });
        press();
        watched
            .join()
            .unwrap_or_else(|failure| std::panic::resume_unwind(failure))
    })
}

/// The HUD read over one pass: the pictures move, and stand still under Reduce Motion. `pixels`
/// reads the HUD window alone, `None` while there is none.
pub fn hud_motion<D: Application>(
    desktop: &mut D,
    pid: u32,
    reduced: bool,
    pixels: impl FnMut() -> Option<Vec<u8>> + Send,
) {
    let before = desktop.frames();
    focus_fourth(desktop);
    let press = || {
        desktop.press_shortcut("swap-main");
        wait_said(desktop, pid, TITLE);
    };
    let changes = motion_after(press, pixels);
    eprintln!("Reduce Motion is {reduced}: {changes} changes in one pass");
    if reduced {
        assert_eq!(changes, 0, "the pictures moved under Reduce Motion");
    } else {
        // One change alone is a picture that came late, not motion.
        assert!(changes > 1, "the pictures stood still: {changes} changes");
    }
    assert_eq!(desktop.frames(), before, "the offer moved a window");
}

/// The shortcut of GNOME returns more than a second after the key: motion is still told from a
/// still card.
#[test]
fn a_shortcut_that_returns_late_does_not_hide_the_first_pass() {
    for moving in [true, false] {
        let shown = std::sync::Mutex::new(None::<Instant>);
        let press = || {
            std::thread::sleep(Duration::from_millis(800));
            *shown.lock().unwrap() = Some(Instant::now());
            std::thread::sleep(Duration::from_millis(PASS_MS.into()));
        };
        let changes = motion_after(press, || {
            let age = shown.lock().unwrap().as_ref()?.elapsed();
            let frame = if moving { age.as_millis() / 200 } else { 0 };
            Some(frame.to_le_bytes().to_vec())
        });
        assert_eq!(changes > 1, moving, "moving {moving}: {changes} changes");
    }
}

#[test]
fn one_pass_of_readings_tells_motion_from_a_still_or_late_picture() {
    use tessera_ui::preview::PreviewRect;
    use tessera_ui::preview::artwork::{Playback, swap_frames};
    let rects = |all: [[f64; 4]; 4]| {
        all.map(|[x, y, width, height]| PreviewRect {
            x,
            y,
            width,
            height,
        })
    };
    let tall = rects([
        [0., 0., 43., 54.],
        [43., 0., 43., 18.],
        [43., 18., 43., 18.],
        [43., 36., 43., 18.],
    ]);
    let wide = rects([
        [0., 0., 86., 27.],
        [0., 27., 29., 27.],
        [29., 27., 29., 27.],
        [58., 27., 28., 27.],
    ]);
    // Whole pixels: a move that a screen cannot show does not count.
    let picture = |ms: u32| -> Vec<u8> {
        let (now, suggested) =
            swap_frames(&tall, &wide, (86., 54.), Playback::At(ms)).expect("two layouts");
        now.iter()
            .chain(&suggested)
            .flat_map(|rect| [rect.x, rect.y, rect.width, rect.height])
            .flat_map(|side| (side.round() as i32).to_le_bytes())
            .collect()
    };
    let count = |first: u32, step: u32, shown: &dyn Fn(u32) -> Vec<u8>| {
        let mut next = first;
        changes(|| {
            let ms = next;
            next += step;
            (Duration::from_millis(ms.into()), shown(ms))
        })
    };
    for step in [250, 400, 600, 800, 1000] {
        for first in (0..PASS_MS).step_by(7) {
            let moved = count(first, step, &picture);
            assert!(moved > 1, "from {first} ms, each {step} ms: {moved}");
        }
        assert_eq!(count(0, step, &|_| picture(0)), 0, "a still picture moved");
        let late = |ms| if ms < 1000 { Vec::new() } else { picture(0) };
        assert_eq!(count(0, step, &late), 1, "a late picture");
    }
    for (first, step) in [(PASS_MS, 250), (0, 1001)] {
        let refused = std::panic::AssertUnwindSafe(|| count(first, step, &picture));
        assert!(
            std::panic::catch_unwind(refused).is_err(),
            "readings from {first} ms, each {step} ms, were trusted"
        );
    }
}

/// One way the application can break the rules above.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    None,
    CardOnTheSystemChannel,
    NoticeOnTheCardChannel,
    DismissMoves,
    CardStays,
    ButtonWithoutASuggestion,
    StaleApplies,
    OpeningMoves,
    OfferStaysOnLayouts,
    UndoKeepsTheExchange,
}

struct Fake {
    fault: Fault,
    system: bool,
    fits: bool,
    frames: Vec<Rect>,
    focused: Option<usize>,
    card: bool,
    accepted: bool,
}

struct FakeWatch(usize);

impl super::swap_offer::NoticeWatch for FakeWatch {
    fn wait_for(&self, text: &str) -> super::swap_offer::notify_monitor::NotifyEvidence {
        super::swap_offer::notify_monitor::NotifyEvidence {
            picture: super::swap_offer::notify_monitor::PictureEvidence::Absent,
            actions: Vec::new(),
            body: text.to_owned(),
        }
    }

    fn count(&self, _text: &str) -> usize {
        self.0
    }
}

impl Fake {
    fn new(fault: Fault, system: bool, fits: bool) -> Self {
        Self {
            fault,
            system,
            fits,
            frames: (0..4)
                .map(|x| Rect::new(x * 100, 0, 100, 100).unwrap())
                .collect(),
            focused: None,
            card: false,
            accepted: false,
        }
    }

    fn expected() -> ExpectedOffer {
        let mut frames = Self::new(Fault::None, true, true).frames;
        frames.swap(0, 3);
        ExpectedOffer {
            layout: tessera_core::layout::LayoutId::Wide,
            frames,
            outside_cycle: false,
        }
    }

    fn exchange(&mut self) {
        let last = self.frames.len() - 1;
        self.frames.swap(0, last);
    }
}

impl Desktop for Fake {
    fn start(&mut self, _config: &str) {}
    fn open_windows(
        &mut self,
        _minimum_sizes: &[(u32, u32)],
    ) -> Vec<tessera_backend::FrameExtents> {
        Vec::new()
    }
    fn frames(&mut self) -> Vec<Rect> {
        self.frames.clone()
    }
    fn focus_window(&mut self, index: usize) {
        self.focused = Some(index);
    }
    fn focused_window(&mut self) -> Option<usize> {
        self.focused
    }
    fn press_shortcut(&mut self, _name: &str) {
        self.card = !self.system || self.fault == Fault::CardOnTheSystemChannel;
    }
    fn press_button(&mut self, _label: &str) {}
    fn press_body(&mut self) {}
    fn capture(&mut self, _case: &str) {}
    fn notice_text(&mut self) -> String {
        TITLE.to_owned()
    }
    fn button_visible(&mut self, _label: &str) -> bool {
        true
    }
    fn stop(&mut self) {}
    fn watch_notices(&mut self, _test: &str) -> Box<dyn super::swap_offer::NoticeWatch> {
        Box::new(FakeWatch(usize::from(
            self.fault == Fault::NoticeOnTheCardChannel,
        )))
    }
}

impl Application for Fake {
    fn pid(&self) -> u32 {
        1
    }
    fn has_window(&mut self) -> bool {
        self.card
    }
    fn open_layouts(&mut self) {
        if self.fault == Fault::OpeningMoves {
            self.exchange();
        }
    }
    fn said(&mut self, _pid: u32) -> Vec<Said> {
        let node = |role: &str, name: &str| Said {
            role: role.to_owned(),
            name: name.to_owned(),
        };
        let mut said = if self.accepted {
            vec![
                node("label", "Music and Messages swapped places."),
                node("button", "Undo"),
            ]
        } else {
            vec![node("label", TITLE)]
        };
        if !self.fits {
            said.push(node("label", "No other layout has room"));
        }
        if self.fits && (!self.accepted || self.fault == Fault::OfferStaysOnLayouts)
            || self.fault == Fault::ButtonWithoutASuggestion
        {
            said.extend([node("button", APPLY), node("button", "Dismiss")]);
        }
        said
    }
    fn press(&mut self, _pid: u32, _says: &str, label: &str) {
        let stale = self.frames.len() < 4;
        if label == APPLY {
            self.accepted = !stale;
            if !stale || self.fault == Fault::StaleApplies {
                self.exchange();
            }
        } else if label == "Undo" {
            if self.fault != Fault::UndoKeepsTheExchange {
                self.exchange();
            }
        } else {
            self.card = self.fault == Fault::CardStays;
            if self.fault == Fault::DismissMoves {
                self.exchange();
            }
        }
    }
}

const FAKE_LIFETIME: Duration = Duration::from_secs(2);

fn fake_channel(fault: Fault) {
    system_channel_alone(&mut Fake::new(fault, true, true));
}

fn fake_dismiss(fault: Fault) {
    hud_dismiss(
        &mut Fake::new(fault, false, true),
        FAKE_LIFETIME,
        &Fake::expected(),
    );
}

fn fake_accept(fault: Fault) {
    hud_accept(&mut Fake::new(fault, false, true), &Fake::expected());
}

fn fake_no_fit(fault: Fault) {
    hud_no_fit(&mut Fake::new(fault, false, false));
}

fn fake_stale(fault: Fault) {
    hud_stale(
        &mut Fake::new(fault, false, true),
        FAKE_LIFETIME,
        |desktop| {
            desktop.frames.remove(1);
        },
    );
}

fn fake_layouts(fault: Fault) {
    accept_from_layouts(&mut Fake::new(fault, true, true), &Fake::expected());
}

#[test]
fn an_application_that_follows_the_rules_passes_every_check() {
    std::thread::scope(|scope| {
        for check in [
            fake_channel,
            fake_dismiss,
            fake_accept,
            fake_no_fit,
            fake_stale,
            fake_layouts,
        ] {
            scope.spawn(move || check(Fault::None));
        }
    });
}

type Check = fn(Fault);

#[test]
fn each_broken_answer_fails_its_check() {
    let cases: [(Check, Fault, &str); 13] = [
        (
            fake_channel,
            Fault::CardOnTheSystemChannel,
            "also showed a card",
        ),
        (
            fake_channel,
            Fault::NoticeOnTheCardChannel,
            "an earlier request still stands",
        ),
        (
            fake_dismiss,
            Fault::NoticeOnTheCardChannel,
            "also posted a system notification",
        ),
        (fake_dismiss, Fault::DismissMoves, "Dismiss moved a window"),
        (fake_dismiss, Fault::CardStays, "stayed after Dismiss"),
        (
            fake_accept,
            Fault::NoticeOnTheCardChannel,
            "also posted a system notification",
        ),
        (
            fake_accept,
            Fault::UndoKeepsTheExchange,
            "Undo on the card did not reach",
        ),
        (
            fake_no_fit,
            Fault::ButtonWithoutASuggestion,
            "without a suggestion has a button",
        ),
        (
            fake_no_fit,
            Fault::NoticeOnTheCardChannel,
            "also posted a system notification",
        ),
        (
            fake_stale,
            Fault::StaleApplies,
            "a stale offer moved a window",
        ),
        (
            fake_layouts,
            Fault::OpeningMoves,
            "opening Layouts moved a window",
        ),
        (
            fake_layouts,
            Fault::OfferStaysOnLayouts,
            "did not follow the accepted offer",
        ),
        (
            fake_layouts,
            Fault::UndoKeepsTheExchange,
            "Undo on Layouts did not reach",
        ),
    ];
    std::thread::scope(|scope| {
        for (check, fault, message) in cases {
            scope.spawn(move || {
                let failure = std::panic::catch_unwind(|| check(fault))
                    .expect_err(&format!("{fault:?} passed"));
                let failure = failure
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| {
                        failure
                            .downcast_ref::<&str>()
                            .map(|text| (*text).to_owned())
                    })
                    .expect("a message");
                assert!(failure.contains(message), "{fault:?}: {failure}");
            });
        }
    });
}
