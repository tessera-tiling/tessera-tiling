// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared swap scenario on macOS: the signed Smoke application offers a layout in a system
//! notice, and its buttons move real windows and put them back.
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
use tessera_ui_test_support::macos::notification_center::{Drawn, Press, Unseen, look, press, ran};

#[allow(dead_code)] // The notice monitor and the HUD reader of the shared scenario are for Linux.
#[path = "../smoke_shared/swap_offer.rs"]
mod swap_offer;
use swap_offer::{Desktop, ExpiryObservation};

const CASE: &str = "swap_offer_live";
const CYCLE: [LayoutId; 2] = [LayoutId::Tall, LayoutId::Wide];
const CONFIG: &str = "tiling-enabled: true\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\n";
/// Every explanation of a refused swap starts with it.
const TITLE: &str = "This swap does not fit here";
/// Only the receipt of an accepted offer says it.
const RECEIPT: &str = "swapped places";
const UNDO: &str = "Undo";
/// How long the search for a notice or its button may take.
const LIMIT: Duration = Duration::from_secs(3);

struct Mac {
    // Stops before the windows close, so that it does not arrange the rest once more.
    controller: Option<MacSmokeController>,
    bundle: PathBuf,
    client: SystemAxClient,
    windows: OwnWindows,
    ids: Vec<WindowId>,
}

impl Mac {
    fn new(bundle: PathBuf) -> Self {
        Self {
            controller: None,
            bundle,
            client: SystemAxClient::new(),
            windows: OwnWindows::default(),
            ids: Vec::new(),
        }
    }

    fn work_area(&self) -> Rect {
        let displays = self.client.displays().expect("the displays");
        let primary = displays.into_iter().find(|display| display.primary);
        let area = primary.expect("a primary display").work_area;
        area.expect("the work area of the primary display")
    }

    /// Asks for the swap that does not fit and reads the words of the notice.
    fn ask(&mut self) -> Result<String, Unseen> {
        swap_offer::focus_fourth(self);
        self.press_shortcut("swap-main");
        words(TITLE)
    }
}

/// The words of the notice that says `mark`.
fn words(mark: &str) -> Result<String, Unseen> {
    look(mark, LIMIT, |drawn| {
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
            let pid = self.windows.open(&[&format!("{title}\t{width}\t{height}")]);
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
                    self.windows.mac_status(pid)
                );
            }
        }
        // The minimum of the fixture is the one of the whole window, which is what macOS reports.
        vec![FrameExtents::new(0, 0, 0, 0); minimum_sizes.len()]
    }

    fn frames(&mut self) -> Vec<Rect> {
        let frame = |&id| self.client.window(id).expect("a fixture window").frame;
        self.ids.iter().map(frame).collect()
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
        words(TITLE).unwrap_or_else(|unseen| panic!("{unseen}"))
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
        self.windows = OwnWindows::default();
        self.ids.clear();
    }
}

/// Returns why the case could not be observed: that is UNRUN, never a pass.
pub(super) fn run() -> Option<String> {
    tessera_backend_test_support::live_session::needs_disposable_desktop(CASE);
    let Some(bundle) = std::env::var_os("TESSERA_TEST_APP") else {
        return Some("needs TESSERA_TEST_APP, the signed Smoke application".into());
    };
    let mut mac = Mac::new(bundle.into());
    if !mac.client.is_process_trusted() {
        return Some("this bundle has no Accessibility permission".into());
    }
    let unseen = scenario(&mut mac).err()?;
    Some(unseen.to_string())
}

fn scenario(mac: &mut Mac) -> Result<(), Unseen> {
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

    mac.ask()?;
    mac.press_button(&dismiss);
    let until = Instant::now() + LIMIT;
    while Instant::now() < until {
        assert_eq!(mac.frames(), before, "Dismiss moved a window");
        std::thread::sleep(Duration::from_millis(100));
    }

    mac.ask()?;
    let lifetime = tessera_ui::notification::native_notice_lifetime(true) + Duration::from_secs(2);
    let left = swap_offer::expiry(mac, lifetime);
    assert_eq!(
        left,
        ExpiryObservation::NoVisibleButton,
        "the offer outlived its time"
    );
    println!("test result: ok. 1 passed; 0 failed");
    Ok(())
}
