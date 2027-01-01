// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared swap scenario on macOS: the signed Smoke application offers a layout in a system
//! notice or on its own card, and the buttons move real windows and put them back.
//!
//! `tessera do swap-main` asks for the swap, so this case proves nothing about the shortcut. The
//! test process carries the bundle identifier of the application too, and macOS may hand the answer
//! to a press to either of them. It therefore only reads the screen and never connects to
//! Notification Center: a lost answer fails the case, because then no window moves.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use tessera_app_test_support::macos_smoke_controller::MacSmokeController;
use tessera_backend::FrameExtents;
use tessera_backend_macos::client::{AxClient, SystemAxClient};
use tessera_backend_test_support::own_windows::{OwnWindows, beside_a_person, wait_for_mac_app};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_ui::notification::{NotificationError, native_notice_lifetime};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_test_support::macos::app_windows::{self, Element};
use tessera_ui_test_support::macos::notification_center::{Drawn, Press, Unseen, look, press, ran};

#[allow(dead_code)] // The notice monitor and the HUD reader of the shared scenario are for Linux.
#[path = "../smoke_shared/swap_offer.rs"]
mod swap_offer;
use swap_offer::notify_monitor::{NotifyEvidence, PictureEvidence};
use swap_offer::{Desktop, ExpectedOffer, ExpiryObservation, NoticeWatch};
// Another process sees the pictures of the card only with the permission to record the screen, so
// their motion is not read here.
#[allow(dead_code)]
#[path = "../smoke_shared/swap_offer_acceptance.rs"]
mod acceptance;
use acceptance::{Application, Said};

const CYCLE: [LayoutId; 2] = [LayoutId::Tall, LayoutId::Wide];
const CONFIG: &str = "tiling-enabled: true\nlayout-suggestions: false\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\n";
/// Every explanation of a refused swap starts with it.
const TITLE: &str = "This swap does not fit here";
/// The explanation of a swap that no layout fits.
const NO_FIT: &str = "No other layout has room";
/// Only the receipt of an accepted offer says it.
const RECEIPT: &str = "swapped places";
const UNDO: &str = "Undo";
/// How long the search for a notice or its button may take. It ends at the first hit.
const LIMIT: Duration = Duration::from_secs(10);
/// How long the first notice of a session may take, and how long a press is watched. A card in place
/// of that notice still stands then.
const SHORT: Duration = Duration::from_secs(3);

struct Mac {
    // Stops before the windows close, so that it does not arrange the rest once more.
    controller: Option<MacSmokeController>,
    bundle: PathBuf,
    client: SystemAxClient,
    /// One process for each window, so that one of them can close alone.
    windows: Vec<OwnWindows>,
    ids: Vec<WindowId>,
}

/// The notices on the screen. This process never asks Notification Center what it holds.
struct Banner;

impl NoticeWatch for Banner {
    fn wait_for(&self, text: &str) -> NotifyEvidence {
        look(text, LIMIT, |_| Some(())).unwrap_or_else(|unseen| panic!("{unseen}"));
        NotifyEvidence {
            picture: PictureEvidence::Unobservable,
            actions: Vec::new(),
            body: text.to_owned(),
        }
    }

    fn count(&self, text: &str) -> usize {
        match look(text, Duration::from_millis(500), |_| Some(())) {
            Ok(()) => 1,
            Err(Unseen::Absent(_)) => 0,
            Err(unseen) => panic!("{unseen}"),
        }
    }
}

impl Mac {
    fn new(bundle: PathBuf) -> Self {
        Self {
            controller: None,
            bundle,
            client: SystemAxClient::new(),
            windows: Vec::new(),
            ids: Vec::new(),
        }
    }

    fn work_area(&self) -> Rect {
        let displays = self.client.displays().expect("the displays");
        let primary = displays.into_iter().find(|display| display.primary);
        let area = primary.expect("a primary display").work_area;
        area.expect("the work area of the primary display")
    }

    /// Starts the application on the channel `style` with the windows `sizes` under Tall.
    fn begin(&mut self, style: &str, cycle: &[LayoutId], sizes: &[(u32, u32)]) -> Vec<(u32, u32)> {
        self.stop();
        let names: Vec<&str> = cycle.iter().map(|layout| layout.key()).collect();
        let config = CONFIG
            .replace("layouts: [tall, wide]", &format!("layouts: [{}]", names.join(", ")))
            .replace("notification-style: system", &format!("notification-style: {style}"));
        let work = self.work_area();
        swap_offer::setup(self, &config, sizes, work).frame_minima
    }

    /// Starts with a swap that another layout fits, and says which one.
    fn offer(&mut self, style: &str, cycle: &[LayoutId]) -> ExpectedOffer {
        let work = self.work_area();
        let sizes = swap_offer::scaled_offer_minima(work, cycle);
        let minima = self.begin(style, cycle, &sizes);
        swap_offer::prove_offer(work, &minima, cycle)
    }

    /// Starts with a swap that no layout fits.
    fn no_offer(&mut self, style: &str) {
        let work = self.work_area();
        let sizes = swap_offer::scaled_no_fit_minima(work, &CYCLE);
        let minima = self.begin(style, &CYCLE, &sizes);
        swap_offer::prove_no_fit(work, &minima, &CYCLE, 3);
    }

    /// The windows of the application.
    fn shown(&self) -> Vec<Vec<Element>> {
        app_windows::windows(self.pid())
            .unwrap_or_else(|code| panic!("the application does not answer: {}", code.0))
    }

    /// Waits for the element that `find` picks in one of the windows of the application.
    fn element(&self, what: &str, find: impl Fn(&[Element]) -> Option<usize>) -> Element {
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            for mut window in self.shown() {
                if let Some(index) = find(&window) {
                    return window.swap_remove(index);
                }
            }
            assert!(Instant::now() < deadline, "the application shows no {what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Asks for the swap that does not fit and reads the words of the notice, the first of a session.
    fn ask(&mut self) -> Result<String, Unseen> {
        self.ask_within(SHORT)
    }

    fn ask_within(&mut self, limit: Duration) -> Result<String, Unseen> {
        swap_offer::focus_fourth(self);
        self.press_shortcut("swap-main");
        words(TITLE, limit)
    }

    /// Asks again in a session that has shown a notice: one that never comes is then a fault.
    fn ask_again(&mut self) -> Result<String, Unseen> {
        self.ask_within(LIMIT).map_err(|unseen| match unseen {
            Unseen::Absent(_) => panic!("no notice after an earlier one was shown: {unseen}"),
            other => other,
        })
    }
}

/// The words of the notice that says `mark`.
fn words(mark: &str, limit: Duration) -> Result<String, Unseen> {
    look(mark, limit, |drawn| {
        let all: Vec<&str> = drawn
            .iter()
            .flat_map(|one| &one.words)
            .map(String::as_str)
            .collect();
        Some(all.join("\n"))
    })
}

fn press_notice(mark: &str, target: Press) {
    let code = press(mark, target, LIMIT).unwrap_or_else(|unseen| panic!("{target:?}: {unseen}"));
    println!("{target:?}: {}", code.0);
    // The windows prove a press that macOS did not confirm.
    assert_ne!(ran(code), Some(false), "macOS refused {target:?}");
}

impl Desktop for Mac {
    /// Only the fixture windows are tiled, whatever else is open.
    fn start(&mut self, config: &str) {
        let titles = [1, 2, 3, 4].map(|number| format!("tessera-swap-{number}"));
        let guard = beside_a_person(&titles.each_ref().map(String::as_str));
        let config = format!("{config}{guard}");
        let started = MacSmokeController::start(&self.bundle, &config);
        if matches!(&started, Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied) {
            tessera_backend_test_support::live_session::exit_unrun(
                crate::selected(),
                "Accessibility",
                "the copied Smoke bundle has no Accessibility grant",
            );
        }
        self.controller = Some(started.expect("the signed Smoke application starts"));
    }

    /// One process per window, and the next one only after Tessera has placed the last: the order
    /// of the windows is then the order of the neutral plan.
    fn open_windows(&mut self, minimum_sizes: &[(u32, u32)]) -> Vec<FrameExtents> {
        for (index, (width, height)) in minimum_sizes.iter().enumerate() {
            let title = format!("tessera-swap-{}", index + 1);
            let mut windows = OwnWindows::default();
            let pid = windows.open(&[&format!("{title}\t{width}\t{height}")]);
            let deadline = Instant::now() + Duration::from_secs(20);
            loop {
                wait_for_mac_app(pid, deadline);
                let all = self.client.windows().expect("the windows");
                // The fixture opens every window 640 wide at x 100.
                let placed = all.iter().find(|window| {
                    window.pid == Some(pid)
                        && window.title == title
                        && (window.frame.x(), window.frame.width()) != (100, 640)
                });
                if let Some(window) = placed {
                    self.ids.push(window.window_id);
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "Tessera did not place {title}; its process: {}",
                    windows.mac_status(pid)
                );
            }
            self.windows.push(windows);
        }
        // The minimum of the fixture is the one of the whole window, which is what macOS reports.
        vec![FrameExtents::new(0, 0, 0, 0); minimum_sizes.len()]
    }

    fn frames(&mut self) -> Vec<Rect> {
        // A window that closed has no frame.
        let frame = |&id| Some(self.client.window(id).ok()?.frame);
        self.ids.iter().filter_map(frame).collect()
    }

    fn focus_window(&mut self, index: usize) {
        self.client
            .set_focused(self.ids[index], true)
            .expect("the fixture window takes the focus");
    }

    fn focused_window(&mut self) -> Option<usize> {
        self.ids.iter().position(|&id| {
            self.client.app_frontmost(id) == Ok(true)
                && self.client.app_focused_window_is(id) == Ok(true)
        })
    }

    fn press_shortcut(&mut self, name: &str) {
        // The command acts on the focus that Tessera has observed, which lags behind the screen.
        std::thread::sleep(Duration::from_secs(1));
        let controller = self.controller.as_ref().expect("a running application");
        let asked = controller.command().args(["do", name]).output();
        // A refused swap can be an error of the command; the windows and the notice tell.
        println!("do {name}: {}", asked.expect("the command runs").status);
    }

    fn press_button(&mut self, label: &str) {
        let mark = if label == UNDO { RECEIPT } else { TITLE };
        press_notice(mark, Press::Button(label));
    }

    fn press_body(&mut self) {
        press_notice(TITLE, Press::Text);
    }

    fn capture(&mut self, case: &str) {
        println!("{case}: {}", self.notice_text());
    }

    fn notice_text(&mut self) -> String {
        words(TITLE, LIMIT).unwrap_or_else(|unseen| panic!("{unseen}"))
    }

    fn button_visible(&mut self, label: &str) -> bool {
        let shows = |drawn: &[Drawn]| {
            let said = |one: &Drawn| {
                one.says(label) || one.actions.iter().any(|action| action.contains(label))
            };
            drawn.iter().any(said).then_some(())
        };
        look(TITLE, Duration::from_millis(500), shows).is_ok()
    }

    fn stop(&mut self) {
        self.controller = None;
        self.windows.clear();
        self.ids.clear();
    }

    fn watch_notices(&mut self, _test: &str) -> Box<dyn NoticeWatch> {
        Box::new(Banner)
    }
}

impl Application for Mac {
    fn pid(&self) -> u32 {
        self.controller
            .as_ref()
            .expect("a running application")
            .pid()
    }

    fn has_window(&mut self) -> bool {
        !self.shown().is_empty()
    }

    /// A second start hands the request over; the page is then picked in the sidebar.
    fn open_layouts(&mut self) {
        let controller = self.controller.as_ref().expect("a running application");
        let asked = controller.command().arg("--preferences").output();
        let asked = asked.expect("the command runs");
        assert!(asked.status.success(), "--preferences: {}", asked.status);
        let page = SectionId::Layouts.title(&tessera_i18n::Localizer::with_locale("en"));
        let row = self.element("row of Layouts", |window| {
            let name = window.iter().position(|one| one.words.contains(&page))?;
            window[..name].iter().rposition(|one| one.role == "AXRow")
        });
        let code = row.select();
        assert_ne!(ran(code), Some(false), "macOS refused the row: {}", code.0);
    }

    fn said(&mut self, _pid: u32) -> Vec<Said> {
        let said = |one: Element| {
            let role = match one.role.as_str() {
                "AXButton" => "button".to_owned(),
                _ => one.role,
            };
            one.words.into_iter().map(move |name| Said {
                role: role.clone(),
                name,
            })
        };
        self.shown().into_iter().flatten().flat_map(said).collect()
    }

    fn press(&mut self, _pid: u32, says: &str, label: &str) {
        let button = self.element(label, |window| {
            window
                .iter()
                .any(|one| one.words.iter().any(|words| words.contains(says)))
                .then(|| {
                    window.iter().position(|one| {
                        one.role == "AXButton" && one.words.iter().any(|words| words == label)
                    })
                })?
        });
        let code = button.press();
        // The windows prove a press that macOS did not confirm.
        assert_ne!(ran(code), Some(false), "macOS refused {label}: {}", code.0);
    }
}

/// Runs `swap_card_live` on the card of the application, or `swap_offer_live` on its system notice.
/// Returns why the case could not be observed: that is UNRUN, never a pass.
pub(super) fn run(case: &str) -> Option<String> {
    tessera_backend_test_support::live_session::needs_disposable_desktop(case);
    let Some(bundle) = std::env::var_os("TESSERA_TEST_APP") else {
        return Some("needs TESSERA_TEST_APP, the signed Smoke application".into());
    };
    let mut mac = Mac::new(bundle.into());
    if !mac.client.is_process_trusted() {
        return Some("this bundle has no Accessibility permission".into());
    }
    let scenario = match case {
        "swap_card_live" => card_scenario,
        _ => notice_scenario,
    };
    match scenario(&mut mac) {
        Ok(()) => {
            println!("test result: ok. 1 passed; 0 failed");
            None
        }
        Err(unseen) => Some(unseen.to_string()),
    }
}

/// The card and nothing else on its channel, the notice and nothing else on the other, and the
/// offer that waits on Layouts.
fn card_scenario(mac: &mut Mac) -> Result<(), Unseen> {
    let lifetime = native_notice_lifetime(true);
    let expected = mac.offer("hud", &CYCLE);
    acceptance::hud_accept(mac, &expected);
    acceptance::hud_dismiss(mac, lifetime, &expected);
    acceptance::hud_stale(mac, lifetime, |mac| drop(mac.windows.remove(1)));

    let outside = mac.offer("hud", &CYCLE[..1]);
    acceptance::hud_outside(mac, &outside);

    mac.no_offer("hud");
    acceptance::hud_no_fit(mac);

    let expected = mac.offer("system", &CYCLE);
    // Says first whether this session shows notices at all.
    if let Err(unseen) = mac.ask() {
        // Without the permission for notices the application shows its card on purpose and says why.
        let english = tessera_i18n::Localizer::with_locale("en");
        let missing = [
            NotificationError::PermissionDenied,
            NotificationError::PermissionPending,
        ]
        .map(|refusal| refusal.text(&english));
        let pid = mac.pid();
        let said = mac.said(pid);
        let refused = |one: &Said| missing.iter().any(|text| one.name.contains(text));
        assert!(
            said.is_empty() || said.iter().any(refused),
            "a card stands where the notice belongs: {said:?}"
        );
        return Err(unseen);
    }
    mac.press_button("Dismiss");
    let deadline = Instant::now() + LIMIT;
    while Banner.count(TITLE) > 0 {
        assert!(Instant::now() < deadline, "the notice stayed after Dismiss");
        std::thread::sleep(Duration::from_millis(100));
    }
    acceptance::system_channel_alone(mac);
    acceptance::press_the_text(mac);
    acceptance::accept_from_layouts(mac, &expected);
    Ok(())
}

fn notice_scenario(mac: &mut Mac) -> Result<(), Unseen> {
    let english = tessera_i18n::Localizer::with_locale("en");
    let [apply, dismiss] =
        ["ui-swap-offer-apply", "ui-swap-offer-dismiss"].map(|key| english.text(key));
    let work = mac.work_area();

    // Without minimum sizes the same command exchanges the windows.
    swap_offer::setup(mac, CONFIG, &[(0, 0); 4], work);
    swap_offer::shortcut_control(mac, work.x());
    mac.stop();

    let sizes = swap_offer::scaled_offer_minima(work, &CYCLE);
    let setup = swap_offer::setup(mac, CONFIG, &sizes, work);
    let expected = swap_offer::prove_offer(work, &setup.frame_minima, &CYCLE);
    let layout = tessera_ui::preferences::layout_label(expected.layout, &english);
    let before = mac.frames();

    let text = mac.ask()?;
    assert!(
        text.contains(&layout),
        "the offer names no {layout:?}: {text:?}"
    );
    assert_eq!(
        mac.frames(),
        before,
        "the offer moved a window without consent"
    );
    mac.press_button(&apply);
    swap_offer::wait_for_frames(mac, &expected.frames, "the accepted offer");
    swap_offer::undo(mac, &before);

    mac.ask_again()?;
    mac.press_button(&dismiss);
    let until = Instant::now() + SHORT;
    while Instant::now() < until {
        assert_eq!(mac.frames(), before, "Dismiss moved a window");
        std::thread::sleep(Duration::from_millis(100));
    }

    mac.ask_again()?;
    let lifetime = native_notice_lifetime(true);
    let left = swap_offer::expiry(mac, lifetime + Duration::from_secs(2));
    assert_eq!(
        left,
        ExpiryObservation::NoVisibleButton,
        "the offer outlived its time"
    );

    mac.ask_again()?;
    swap_offer::body_press(mac);

    acceptance::stale(mac, lifetime, |mac| drop(mac.windows.remove(1)));

    mac.no_offer("system");
    let before = mac.frames();
    let text = mac.ask_again()?;
    assert!(text.contains(NO_FIT), "no explanation: {text:?}");
    for label in [&apply, &dismiss] {
        assert!(
            !mac.button_visible(label),
            "a notice without a suggestion has the button {label:?}"
        );
    }
    assert_eq!(mac.frames(), before, "the explanation moved a window");
    Ok(())
}
