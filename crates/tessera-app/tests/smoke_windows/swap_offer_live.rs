// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared swap scenario on Windows: real windows, the real application and its real notices in
//! the banner and in Notification Center. What Windows was given comes from the toast history, what
//! it shows comes from UI Automation.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tessera_backend::FrameExtents;
use tessera_backend_test_support::live_session::needs_disposable_desktop;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;

use crate::common;
use crate::swap_offer::notify_monitor::{NotifyEvidence, PictureEvidence, PictureShape};
use crate::swap_offer::{self, Decision, Desktop, NoticeWatch, PictureOf};

const CYCLE: [LayoutId; 2] = [LayoutId::Tall, LayoutId::Wide];
/// Only the fixture windows are tiled, whatever else is open.
const CONFIG: &str = "tiling-enabled: true\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\nfloating-is-blacklist: false\nfloating:\n  - id: '*'\n    window-titles:\n      - '^tessera-swap-[1-4]$'\nswap-main:\n  mod: mod1\n  key: enter\n";
/// Every explanation of a refused swap starts with it.
const TITLE: &str = "This swap does not fit here";
const APPLY: &str = "Use this layout and swap";

/// The PowerShell process that holds the windows, the input and UI Automation.
struct Driver {
    child: Child,
    requests: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl Driver {
    fn ask(&mut self, request: &Value) -> Value {
        self.try_ask(request)
            .unwrap_or_else(|error| panic!("{request}: {error}"))
    }

    fn try_ask(&mut self, request: &Value) -> Result<Value, String> {
        writeln!(self.requests, "{request}").map_err(|error| error.to_string())?;
        let mut line = String::new();
        self.answers
            .read_line(&mut line)
            .map_err(|error| error.to_string())?;
        let mut answer: Value =
            serde_json::from_str(&line).map_err(|error| format!("{error}: {line:?}"))?;
        match answer.get("error") {
            Some(error) => Err(error.to_string()),
            None => Ok(answer["ok"].take()),
        }
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        // After a failed assertion too: the driver closes the windows, the application and
        // Notification Center, and answers when it is done. No answer means that it ended before.
        let _ = writeln!(self.requests, "{}", json!({ "op": "stop" }));
        let mut line = String::new();
        let _ = self.answers.read_line(&mut line);
        let _ = self.child.kill();
        let _ = self.child.wait();
        if line.trim() != r#"{"ok":true}"# {
            eprintln!("cleanup of the driver: {line:?}");
            assert!(std::thread::panicking(), "the case left something behind");
        }
    }
}

/// PowerShell answers an array of one element as the element, and an empty one as nothing.
fn texts(answer: Value) -> Vec<String> {
    match answer {
        Value::String(one) => vec![one],
        Value::Array(many) => many.into_iter().flat_map(texts).collect(),
        _ => Vec::new(),
    }
}

fn rect(value: &Value) -> Rect {
    let part = |index: usize| value[index].as_i64().expect("a number");
    Rect::new(
        i32::try_from(part(0)).unwrap(),
        i32::try_from(part(1)).unwrap(),
        u32::try_from(part(2)).unwrap(),
        u32::try_from(part(3)).unwrap(),
    )
    .expect("a visible rectangle")
}

/// Every value of `attribute` in `xml`, with the entities that Tessera writes resolved.
fn attributes(xml: &str, attribute: &str) -> Vec<String> {
    xml.split(&format!(" {attribute}=\""))
        .skip(1)
        .filter_map(|rest| rest.split_once('"'))
        .map(|(value, _)| {
            value
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&amp;", "&")
        })
        .collect()
}

/// The file behind a `file:///` URI.
fn local_file(uri: &str) -> PathBuf {
    let encoded = uri.strip_prefix("file:///").expect("a local picture");
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut rest = encoded.as_bytes().iter().copied();
    while let Some(byte) = rest.next() {
        bytes.push(if byte == b'%' {
            let digits = [rest.next().unwrap(), rest.next().unwrap()];
            u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap()
        } else {
            byte
        });
    }
    PathBuf::from(String::from_utf8(bytes).expect("a UTF-8 path"))
}

fn shape(width: u32, height: u32) -> PictureShape {
    let (width_i32, height_i32) = (
        i32::try_from(width).unwrap(),
        i32::try_from(height).unwrap(),
    );
    PictureShape {
        numbers: [width_i32, height_i32, width_i32 * 4, 8, 4],
        alpha: true,
        bytes: (width * height * 4) as usize,
    }
}

/// The size of the picture that a toast names, read from the file while Windows can still show it.
fn picture(xml: &str) -> PictureEvidence {
    let Some(uri) = attributes(xml, "src").pop() else {
        return PictureEvidence::Absent;
    };
    let bytes = std::fs::read(local_file(&uri)).expect("the picture of a live toast");
    assert_eq!(&bytes[12..16], b"IHDR", "not a PNG");
    let number = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!(&bytes[24..26], &[8, 6], "not 8-bit RGBA");
    PictureEvidence::Data(shape(number(16), number(20)))
}

/// What Tessera handed to Windows since the watch began.
struct ToastWatch {
    driver: Rc<RefCell<Driver>>,
    seen: RefCell<HashSet<String>>,
}

impl ToastWatch {
    fn fresh(&self, text: &str) -> Vec<String> {
        texts(self.driver.borrow_mut().ask(&json!({ "op": "toasts" })))
            .into_iter()
            .filter(|xml| xml.contains(text) && !self.seen.borrow().contains(xml))
            .collect()
    }
}

impl NoticeWatch for ToastWatch {
    fn wait_for(&self, expected_text: &str) -> NotifyEvidence {
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            if let Some(xml) = self.fresh(expected_text).pop() {
                let mut actions: Vec<String> = attributes(&xml, "arguments")
                    .into_iter()
                    .zip(attributes(&xml, "content"))
                    .flat_map(|(key, label)| [key, label])
                    .collect();
                // A press on the text of a toast with `launch` is an action too.
                if let Some(launch) = attributes(&xml, "launch").pop() {
                    actions.extend(["default".to_owned(), launch]);
                }
                let evidence = NotifyEvidence {
                    picture: picture(&xml),
                    actions,
                    body: xml.clone(),
                };
                self.seen.borrow_mut().insert(xml);
                return evidence;
            }
            assert!(
                Instant::now() < deadline,
                "Windows has no toast that says {expected_text:?}"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn count(&self, text: &str) -> usize {
        self.fresh(text).len()
    }
}

struct WindowsDesktop {
    driver: Rc<RefCell<Driver>>,
    captures: PathBuf,
    dir: tempfile::TempDir,
}

impl Drop for WindowsDesktop {
    fn drop(&mut self) {
        // The folder goes with the run, so a failed case says how far Tessera got. It prints only
        // levels, modules, codes, panic places, Tessera's own notice identifiers and whether the
        // focus agrees: a message can name a window, a path or a user.
        if !std::thread::panicking() {
            return;
        }
        // A second panic here would abort the process before the driver cleans up.
        match self
            .driver
            .borrow_mut()
            .try_ask(&json!({ "op": "focused" }))
        {
            Ok(front) => eprintln!(
                "focus: fixture={} observed={}",
                front[0],
                front[1].as_u64() == self.observed_focus()
            ),
            Err(error) => eprintln!("focus: {error}"),
        }
        let Ok(log) = std::fs::read(self.dir.path().join("app.err")) else {
            return;
        };
        let mut seen = BTreeMap::<String, usize>::new();
        for line in String::from_utf8_lossy(&log).lines() {
            if let Some((head, toast)) = line.split_once("handed to Windows toast=") {
                let at = head.split_whitespace().next().unwrap_or_default();
                eprintln!("toast handed to Windows at {at}: {toast}");
            }
            let mut words = line.split_whitespace().skip(1);
            let field = if let Some((_, place)) = line.split_once("panicked at ") {
                format!("panic {place}")
            } else if let (Some(level), Some(target)) = (words.next(), words.next())
                && target.starts_with("tessera")
            {
                let code = words
                    .find(|word| word.starts_with("code="))
                    .unwrap_or_default();
                format!("{level} {target} {code}")
            } else {
                continue;
            };
            *seen.entry(field).or_default() += 1;
        }
        for (field, count) in seen {
            eprintln!("app.err {count}x {field}");
        }
    }
}

impl WindowsDesktop {
    fn new() -> Self {
        crate::windows_live::wait_for_clear_desktop();
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("swap_offer.ps1");
        std::fs::write(&script, include_str!("swap_offer.ps1")).unwrap();
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .arg("-App")
            .arg(tessera_app_test_support::harness::cli::cli_test_binary())
            .arg("-Dir")
            .arg(dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("PowerShell");
        let captures = std::env::var_os("TESSERA_SURFACE_CAPTURES")
            .map_or_else(std::env::temp_dir, PathBuf::from);
        std::fs::create_dir_all(&captures).unwrap();
        Self {
            driver: Rc::new(RefCell::new(Driver {
                requests: child.stdin.take().unwrap(),
                answers: BufReader::new(child.stdout.take().unwrap()),
                child,
            })),
            captures,
            dir,
        }
    }

    fn ask(&self, request: &Value) -> Value {
        self.driver.borrow_mut().ask(request)
    }

    /// The window of Tessera's last `focus observed` line.
    fn observed_focus(&self) -> Option<u64> {
        let log = std::fs::read(self.dir.path().join("app.err")).ok()?;
        String::from_utf8_lossy(&log)
            .lines()
            .rev()
            .find(|line| line.contains("focus observed window="))?
            .rsplit_once("window=")?
            .1
            .trim()
            .parse()
            .ok()
    }

    fn work_area(&self) -> Rect {
        rect(&self.ask(&json!({ "op": "area" })))
    }

    /// Puts the fixture on the screen and asks for the swap that does not fit.
    fn show_offer(&mut self) -> swap_offer::ExpectedOffer {
        let work = self.work_area();
        let sizes = swap_offer::scaled_offer_minima(work, &CYCLE);
        let setup = swap_offer::setup(self, CONFIG, &sizes, work);
        let expected = swap_offer::prove_offer(work, &setup.frame_minima, &CYCLE);
        self.focus_fourth();
        self.press_shortcut("swap-main");
        expected
    }

    fn focus_fourth(&mut self) {
        self.focus_window(3);
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.focused_window() != Some(3) {
            assert!(Instant::now() < deadline, "window 4 did not gain focus");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// No window moves for `duration`.
    fn stays(&mut self, frames: &[Rect], duration: Duration, why: &str) {
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            assert_eq!(self.frames(), frames, "{why}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Desktop for WindowsDesktop {
    fn start(&mut self, config: &str) {
        self.ask(&json!({ "op": "start", "config": config }));
    }

    fn open_windows(&mut self, minimum_sizes: &[(u32, u32)]) -> Vec<FrameExtents> {
        let visible = self.ask(&json!({ "op": "open", "sizes": minimum_sizes }));
        eprintln!("fixtures visible={visible} of={}", minimum_sizes.len());
        // The driver already sets the minimum of the visible frame.
        vec![FrameExtents::new(0, 0, 0, 0); minimum_sizes.len()]
    }

    fn frames(&mut self) -> Vec<Rect> {
        self.ask(&json!({ "op": "frames" }))
            .as_array()
            .expect("the frames")
            .iter()
            .map(rect)
            .collect()
    }

    fn focus_window(&mut self, index: usize) {
        self.ask(&json!({ "op": "focus", "index": index }));
    }

    /// The fixture that has the focus both of Windows and of Tessera: a shortcut acts on the
    /// window that Tessera has observed, which lags behind the foreground window.
    fn focused_window(&mut self) -> Option<usize> {
        let answer = self.ask(&json!({ "op": "focused" }));
        let index = usize::try_from(answer[0].as_i64()?).ok()?;
        (answer[1].as_u64() == self.observed_focus()).then_some(index)
    }

    fn press_shortcut(&mut self, name: &str) {
        assert_eq!(name, "swap-main", "the driver knows one shortcut");
        self.ask(&json!({ "op": "swap" }));
    }

    fn press_button(&mut self, label: &str) {
        self.ask(&json!({ "op": "press", "label": label }));
    }

    fn press_body(&mut self) {
        self.ask(&json!({ "op": "body", "text": TITLE }));
    }

    fn capture(&mut self, case: &str) {
        self.ask(&json!({ "op": "text", "text": TITLE }));
        let path = self
            .captures
            .join(format!("tessera-swap-windows-{case}.png"));
        // An earlier run can have left a picture with this name.
        let _ = std::fs::remove_file(&path);
        // The driver answers `true` only after it wrote the file.
        if self.ask(&json!({ "op": "shot", "path": path })) == Value::Bool(true) {
            eprintln!("{case}: {}", path.display());
        } else {
            eprintln!("{case}: not captured, no notice was drawn");
        }
    }

    fn notice_text(&mut self) -> String {
        self.ask(&json!({ "op": "text", "text": TITLE }))
            .as_str()
            .expect("the words of the notice")
            .to_owned()
    }

    fn button_visible(&mut self, label: &str) -> bool {
        self.ask(&json!({ "op": "visible", "label": label })) == Value::Bool(true)
    }

    fn watch_notices(&mut self, _test: &str) -> Box<dyn NoticeWatch> {
        let watch = ToastWatch {
            driver: Rc::clone(&self.driver),
            seen: RefCell::default(),
        };
        let old = watch.fresh("");
        watch.seen.borrow_mut().extend(old);
        Box::new(watch)
    }

    fn picture_shape(&self, notice: PictureOf) -> PictureShape {
        match notice {
            PictureOf::Offer => shape(364, 180),
            PictureOf::Receipt => shape(160, 112),
        }
    }

    fn stop(&mut self) {
        self.ask(&json!({ "op": "stop" }));
    }
}

fn desktop(test: &str) -> Option<WindowsDesktop> {
    if !common::test_env::require_profile(test, &["windows"]) {
        return None;
    }
    needs_disposable_desktop(test);
    Some(WindowsDesktop::new())
}

#[test]
#[ignore = "live session: tiles four windows and presses system notices"]
fn swap_picture_live_apply_undo_and_dismiss() {
    let Some(mut desktop) = desktop("swap_picture_live_apply_undo_and_dismiss") else {
        return;
    };
    let work = desktop.work_area();
    let english = tessera_i18n::Localizer::with_locale("en");
    swap_offer::setup(&mut desktop, CONFIG, &[(0, 0); 4], work);
    swap_offer::shortcut_control(&mut desktop, work.x());
    desktop.stop();

    let sizes = swap_offer::scaled_offer_minima(work, &CYCLE);
    for decision in [Decision::Apply, Decision::Dismiss] {
        let setup = swap_offer::setup(&mut desktop, CONFIG, &sizes, work);
        let expected = swap_offer::prove_offer(work, &setup.frame_minima, &CYCLE);
        let applies = decision == Decision::Apply;
        let before = swap_offer::exercise(
            &mut desktop,
            if applies { "apply" } else { "dismiss" },
            decision,
            work.x(),
            &expected,
            &english,
        );
        if applies {
            swap_offer::undo(&mut desktop, &before);
        }
        desktop.stop();
    }
}

#[test]
#[ignore = "live session: tiles four windows and shows a system notice"]
fn swap_picture_live_no_fit_has_no_picture_or_button() {
    let Some(mut desktop) = desktop("swap_picture_live_no_fit_has_no_picture_or_button") else {
        return;
    };
    let work = desktop.work_area();
    let sizes = swap_offer::scaled_no_fit_minima(work, &CYCLE);
    let setup = swap_offer::setup(&mut desktop, CONFIG, &sizes, work);
    swap_offer::prove_no_fit(work, &setup.frame_minima, &CYCLE, 3);
    swap_offer::no_fit(&mut desktop, "no-fit", 3, "No other layout");
}

#[test]
#[ignore = "live session: tiles four windows and presses the text of a system notice"]
fn swap_picture_live_body_press_and_expiry_move_nothing() {
    let Some(mut desktop) = desktop("swap_picture_live_body_press_and_expiry_move_nothing") else {
        return;
    };
    desktop.show_offer();
    swap_offer::body_press(&mut desktop);
    desktop.stop();

    desktop.show_offer();
    desktop.capture("expiry");
    let before = desktop.frames();
    let observation = swap_offer::expiry(&mut desktop, Duration::from_secs(12));
    eprintln!("expiry observation: {observation:?}");
    assert_eq!(desktop.frames(), before, "the expired offer moved windows");
}

/// The hero is as wide as the notice, keeps its proportions at the scale of the desktop, and says
/// in words what it shows.
#[test]
#[ignore = "live session: tiles four windows and opens Notification Center"]
fn swap_picture_live_notification_center_shows_the_whole_comparison() {
    let Some(mut desktop) =
        desktop("swap_picture_live_notification_center_shows_the_whole_comparison")
    else {
        return;
    };
    desktop.show_offer();
    let before = desktop.frames();
    desktop.ask(&json!({ "op": "text", "text": TITLE }));
    desktop.ask(&json!({ "op": "center" }));
    let image = desktop.ask(&json!({ "op": "image" }));
    desktop.capture("notification-center");
    // Closes it again before an assertion can stop the test.
    desktop.ask(&json!({ "op": "close" }));
    let bounds = rect(&image["bounds"]);
    let ratio = f64::from(bounds.width()) / f64::from(bounds.height());
    assert!(
        (ratio - 364. / 180.).abs() < 0.05,
        "the hero is cut or stretched: {bounds:?}"
    );
    let words = image["name"].as_str().unwrap_or_default();
    assert!(
        words.contains(TITLE),
        "the hero has no alternative text: {words:?}"
    );
    assert_eq!(desktop.frames(), before, "opening the notice moved windows");
}

/// A button of a Tessera that quit starts Tessera and repeats no swap.
#[test]
#[ignore = "live session: tiles four windows and presses the notice of a Tessera that quit"]
fn swap_picture_live_button_after_quit_only_starts_tessera() {
    let Some(mut desktop) = desktop("swap_picture_live_button_after_quit_only_starts_tessera")
    else {
        return;
    };
    desktop.show_offer();
    let before = desktop.frames();
    desktop.ask(&json!({ "op": "text", "text": TITLE }));
    desktop.ask(&json!({ "op": "quit" }));
    desktop.press_button(APPLY);
    assert_eq!(
        desktop.ask(&json!({ "op": "restarted" })),
        Value::Bool(true),
        "the button did not start Tessera"
    );
    desktop.stays(
        &before,
        Duration::from_secs(5),
        "the button of an old notice moved windows",
    );
}

/// Kept next to the reader above: a wrong decoder would read the wrong picture.
#[test]
fn a_picture_uri_names_its_file() {
    assert_eq!(
        local_file("file:///C:/Users/name/A%20%26%20caf%C3%A9.png"),
        Path::new("C:/Users/name/A & café.png")
    );
}
