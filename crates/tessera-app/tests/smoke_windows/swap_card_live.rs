// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared swap scenario on the card of Tessera itself on Windows, and the answer from Layouts:
//! real windows, the real application and its own windows as UI Automation reads them.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tessera_core::layout::LayoutId;
use tessera_ui::notification::native_notice_lifetime;
use tessera_ui::preferences::navigation::SectionId;

use crate::swap_offer::{self, ExpectedOffer};
use crate::swap_offer_acceptance::{self as acceptance, Application, Said};
use crate::swap_offer_live::{CONFIG, CYCLE, WindowsDesktop, desktop};

const TITLE: &str = "This swap does not fit here";
/// How long the card and the notice of an offer stand.
const LIFETIME: Duration = native_notice_lifetime(true);

/// The PowerShell process that reads and presses the windows of the application.
struct Reader {
    /// Ends when its input closes, and then puts the animation setting of Windows back.
    _child: Child,
    requests: ChildStdin,
    answers: BufReader<ChildStdout>,
    // The script of the running process.
    _dir: tempfile::TempDir,
}

impl Reader {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("swap_card.ps1");
        std::fs::write(&script, include_str!("swap_card.ps1")).unwrap();
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .arg("-App")
            .arg(tessera_app_test_support::harness::cli::cli_test_binary())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("PowerShell");
        Self {
            requests: child.stdin.take().unwrap(),
            answers: BufReader::new(child.stdout.take().unwrap()),
            _child: child,
            _dir: dir,
        }
    }

    fn ask(&mut self, request: &Value) -> Value {
        writeln!(self.requests, "{request}").expect("the reader takes requests");
        let mut line = String::new();
        self.answers.read_line(&mut line).expect("an answer");
        let mut answer: Value =
            serde_json::from_str(&line).unwrap_or_else(|error| panic!("{error}: {line:?}"));
        if let Some(error) = answer.get("error") {
            panic!("{request}: {error}");
        }
        answer["ok"].take()
    }
}

/// One reader for the process of the case: `Application` is implemented on the desktop itself.
static READER: LazyLock<Mutex<Reader>> = LazyLock::new(|| Mutex::new(Reader::new()));

fn ask(request: &Value) -> Value {
    READER
        .lock()
        .unwrap_or_else(|broken| broken.into_inner())
        .ask(request)
}

impl Application for WindowsDesktop {
    fn pid(&self) -> u32 {
        let pid = self.ask(&json!({ "op": "pid" })).as_u64();
        u32::try_from(pid.expect("a running application")).unwrap()
    }

    /// Whether a visible window of the application holds the card. The application keeps windows
    /// of its own that show nothing.
    fn has_window(&mut self) -> bool {
        let pid = self.pid();
        self.said(pid).iter().any(|node| node.name.contains(TITLE))
    }

    fn open_layouts(&mut self) {
        let page = SectionId::Layouts.title(&tessera_i18n::Localizer::with_locale("en"));
        let dir = self.dir.path();
        ask(&json!({ "op": "layouts", "pid": self.pid(), "dir": dir, "page": page }));
    }

    fn said(&mut self, pid: u32) -> Vec<Said> {
        ask(&json!({ "op": "said", "pid": pid }))["elements"]
            .as_array()
            .expect("the elements")
            .iter()
            .map(|node| Said {
                role: if node["button"] == true {
                    "button"
                } else {
                    "text"
                }
                .to_owned(),
                name: node["name"].as_str().expect("a name").to_owned(),
            })
            .collect()
    }

    fn press(&mut self, pid: u32, says: &str, label: &str) {
        ask(&json!({ "op": "press", "pid": pid, "says": says, "label": label }));
    }
}

fn config(style: &str, cycle: &[LayoutId]) -> String {
    let names: Vec<_> = cycle.iter().map(|layout| layout.key()).collect();
    CONFIG
        .replace(
            "layouts: [tall, wide]",
            &format!("layouts: [{}]", names.join(", ")),
        )
        .replace(
            "notification-style: system",
            &format!("notification-style: {style}"),
        )
}

/// Starts the application on the channel `style` with an offer from `cycle` ready to be asked for.
fn ready(desktop: &mut WindowsDesktop, style: &str, cycle: &[LayoutId]) -> ExpectedOffer {
    let work = desktop.work_area();
    let sizes = swap_offer::scaled_offer_minima(work, cycle);
    let setup = swap_offer::setup(desktop, &config(style, cycle), &sizes, work);
    swap_offer::prove_offer(work, &setup.frame_minima, cycle)
}

fn take_one(desktop: &mut WindowsDesktop) {
    desktop.ask(&json!({ "op": "take", "index": 1 }));
}

#[test]
#[ignore = "live session: tiles four windows and presses the card of Tessera"]
fn swap_card_live_apply_and_undo() {
    let Some(mut desktop) = desktop("swap_card_live_apply_and_undo") else {
        return;
    };
    let expected = ready(&mut desktop, "hud", &CYCLE);
    acceptance::hud_accept(&mut desktop, &expected);
}

#[test]
#[ignore = "live session: tiles four windows and presses the card of Tessera"]
fn swap_card_live_dismiss_keeps_the_arrangement() {
    let Some(mut desktop) = desktop("swap_card_live_dismiss_keeps_the_arrangement") else {
        return;
    };
    let expected = ready(&mut desktop, "hud", &CYCLE);
    acceptance::hud_dismiss(&mut desktop, LIFETIME, &expected);
}

#[test]
#[ignore = "live session: tiles four windows and shows the card of Tessera"]
fn swap_card_live_no_fit_only_explains() {
    let Some(mut desktop) = desktop("swap_card_live_no_fit_only_explains") else {
        return;
    };
    let work = desktop.work_area();
    let sizes = swap_offer::scaled_no_fit_minima(work, &CYCLE);
    let setup = swap_offer::setup(&mut desktop, &config("hud", &CYCLE), &sizes, work);
    swap_offer::prove_no_fit(work, &setup.frame_minima, &CYCLE, 3);
    acceptance::hud_no_fit(&mut desktop);
}

#[test]
#[ignore = "live session: tiles four windows and presses the card of Tessera"]
fn swap_card_live_outside_the_cycle_says_so_and_applies() {
    let Some(mut desktop) = desktop("swap_card_live_outside_the_cycle_says_so_and_applies") else {
        return;
    };
    let expected = ready(&mut desktop, "hud", &CYCLE[..1]);
    acceptance::hud_outside(&mut desktop, &expected);
}

#[test]
#[ignore = "live session: tiles four windows, closes one and presses the card of Tessera"]
fn swap_card_live_refuses_a_stale_offer() {
    let Some(mut desktop) = desktop("swap_card_live_refuses_a_stale_offer") else {
        return;
    };
    ready(&mut desktop, "hud", &CYCLE);
    acceptance::hud_stale(&mut desktop, LIFETIME, take_one);
}

#[test]
#[ignore = "live session: tiles four windows, closes one and presses a system notice"]
fn swap_notice_live_refuses_a_stale_offer() {
    let Some(mut desktop) = desktop("swap_notice_live_refuses_a_stale_offer") else {
        return;
    };
    ready(&mut desktop, "system", &CYCLE);
    acceptance::stale(&mut desktop, LIFETIME, take_one);
}

#[test]
#[ignore = "live session: tiles four windows and shows a system notice"]
fn swap_notice_live_shows_no_card() {
    let Some(mut desktop) = desktop("swap_notice_live_shows_no_card") else {
        return;
    };
    ready(&mut desktop, "system", &CYCLE);
    acceptance::system_channel_alone(&mut desktop);
}

#[test]
#[ignore = "live session: tiles four windows and opens Preferences"]
fn swap_offer_live_waits_on_layouts_after_a_press_on_its_text() {
    let Some(mut desktop) = desktop("swap_offer_live_waits_on_layouts_after_a_press_on_its_text")
    else {
        return;
    };
    let expected = ready(&mut desktop, "system", &CYCLE);
    acceptance::press_the_text(&mut desktop);
    acceptance::accept_from_layouts(&mut desktop, &expected);
}

fn motion(test: &str, reduced: bool) {
    let Some(mut desktop) = desktop(test) else {
        return;
    };
    let animated = ask(&json!({ "op": "animate", "on": !reduced }));
    assert_eq!(animated, !reduced, "Windows did not take the setting");
    ready(&mut desktop, "hud", &CYCLE);
    let pid = desktop.pid();
    // The case presses and reads through the other reader at the same time.
    let mut screen = Reader::new();
    let look = json!({ "op": "pixels", "pid": pid, "says": TITLE });
    acceptance::hud_motion(&mut desktop, pid, reduced, move || {
        Some(screen.ask(&look).as_str()?.as_bytes().to_vec())
    });
}

#[test]
#[ignore = "live session: tiles four windows and looks at the card of Tessera"]
fn swap_card_live_moves_with_motion_enabled() {
    motion("swap_card_live_moves_with_motion_enabled", false);
}

#[test]
#[ignore = "live session: tiles four windows and looks at the card of Tessera"]
fn swap_card_live_stands_still_under_reduce_motion() {
    motion("swap_card_live_stands_still_under_reduce_motion", true);
}
