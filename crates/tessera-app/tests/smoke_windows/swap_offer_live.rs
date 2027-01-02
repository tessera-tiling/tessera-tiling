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
use tessera_backend_test_support::live_session::{exit_unrun, needs_disposable_desktop};
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_ui::notification::native_notice_lifetime;
use tessera_ui::preferences::SwapAnswer;

use crate::common;
use crate::swap_offer::notify_monitor::{NotifyEvidence, PictureEvidence, PictureShape};
use crate::swap_offer::{self, Decision, Desktop, NoticeWatch, PictureOf};

pub(super) const CYCLE: [LayoutId; 2] = [LayoutId::Tall, LayoutId::Wide];
/// Only the fixture windows are tiled, whatever else is open. A layout suggestion for a second
/// display would stand in front of the notices.
pub(super) const CONFIG: &str = "tiling-enabled: true\nlayout-suggestions: false\nlayouts: [tall, wide]\nnew-windows-to-main: false\nfloat-small-windows: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\nfloating-is-blacklist: false\nfloating:\n  - id: '*'\n    window-titles:\n      - '^tessera-swap-[1-4]$'\nswap-main:\n  mod: mod1\n  key: enter\n";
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

pub(super) struct WindowsDesktop {
    driver: Rc<RefCell<Driver>>,
    captures: PathBuf,
    pub(super) dir: tempfile::TempDir,
    /// What the driver saw of the last button right before it pressed it.
    pressed: Value,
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
            pressed: Value::Null,
        }
    }

    pub(super) fn ask(&self, request: &Value) -> Value {
        self.driver.borrow_mut().ask(request)
    }

    /// What Tessera logged since its last start by the case.
    fn log(&self) -> String {
        std::fs::read(self.dir.path().join("app.err"))
            .map(|log| String::from_utf8_lossy(&log).into_owned())
            .unwrap_or_default()
    }

    /// The window of Tessera's last `focus observed` line.
    fn observed_focus(&self) -> Option<u64> {
        self.log()
            .lines()
            .rev()
            .find(|line| line.contains("focus observed window="))?
            .rsplit_once("window=")?
            .1
            .trim()
            .parse()
            .ok()
    }

    pub(super) fn work_area(&self) -> Rect {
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

    /// Keeps the picture of the notice that the last `text` found.
    fn shoot(&self, case: &str) {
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

    /// The picture that Tessera sent, and what Notification Center shows in its place. `None` when
    /// it did not come to rest there.
    fn hero_pixels(&self) -> Option<[Pixels; 2]> {
        let sizes = self.ask(&json!({ "op": "pixels" }));
        if sizes.is_null() {
            return None;
        }
        Some(["sent", "drawn"].map(|name| {
            let side = |at: usize| {
                usize::try_from(sizes[name][at].as_u64().expect("the side of a picture")).unwrap()
            };
            let bytes = std::fs::read(self.dir.path().join(format!("{name}.raw")))
                .expect("the pixels of a picture");
            Pixels::new(side(0), side(1), bytes)
        }))
    }

    /// The greatest age that the notice of the last press can have had.
    fn notice_age(&self) -> Duration {
        Duration::from_millis(self.pressed["age"].as_u64().expect("the age of the notice"))
    }

    /// Follows the Tessera that somebody else started until the windows rest. `None` when none did.
    fn follow_start(&mut self, offered: &[Rect]) -> Option<Start> {
        let started = self.ask(&json!({ "op": "started" }));
        let text = |key: &str| Some(started[key].as_str()?.to_owned());
        let (file, words) = (text("file")?, text("words")?);
        let begin = Instant::now();
        let mut frames = self.frames();
        let mut moved = begin;
        let mut reached = frames == offered;
        // A start takes some seconds before it arranges anything.
        while begin.elapsed() < Duration::from_secs(10) || moved.elapsed() < Duration::from_secs(3)
        {
            if begin.elapsed() >= Duration::from_secs(30) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            let now = self.frames();
            if now != frames {
                frames = now;
                moved = Instant::now();
                reached |= frames == offered;
            }
        }
        Some(Start {
            file,
            words,
            consoles: self
                .ask(&json!({ "op": "consoles" }))
                .as_u64()
                .expect("a count"),
            frames: (moved.elapsed() >= Duration::from_secs(3)).then_some(frames),
            offered: reached,
        })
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
        self.pressed = self.ask(&json!({ "op": "press", "label": label }));
    }

    fn press_body(&mut self) {
        self.ask(&json!({ "op": "body", "text": TITLE }));
    }

    fn capture(&mut self, case: &str) {
        self.ask(&json!({ "op": "text", "text": TITLE }));
        self.shoot(case);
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

pub(super) fn desktop(test: &str) -> Option<WindowsDesktop> {
    if !common::test_env::require_profile(test, &["windows"]) {
        return None;
    }
    needs_disposable_desktop(test);
    Some(WindowsDesktop::new())
}

/// Shows the offer and answers it. The windows before the answer.
fn answer_offer(desktop: &mut WindowsDesktop, case: &str, decision: Decision) -> Vec<Rect> {
    let work = desktop.work_area();
    let sizes = swap_offer::scaled_offer_minima(work, &CYCLE);
    let setup = swap_offer::setup(desktop, CONFIG, &sizes, work);
    let expected = swap_offer::prove_offer(work, &setup.frame_minima, &CYCLE);
    let english = tessera_i18n::Localizer::with_locale("en");
    swap_offer::exercise(desktop, case, decision, work.x(), &expected, &english)
}

#[test]
#[ignore = "live session: tiles four windows and presses system notices"]
fn swap_picture_live_apply_and_undo() {
    const TEST: &str = "swap_picture_live_apply_and_undo";
    let Some(mut desktop) = desktop(TEST) else {
        return;
    };
    let work = desktop.work_area();
    swap_offer::setup(&mut desktop, CONFIG, &[(0, 0); 4], work);
    swap_offer::shortcut_control(&mut desktop, work.x());
    desktop.stop();

    let before = answer_offer(&mut desktop, "apply", Decision::Apply);
    desktop.press_button("Undo");
    let deadline = Instant::now() + Duration::from_secs(10);
    // Windows takes a notice away when it accepts a press on it.
    std::thread::sleep(Duration::from_secs(1));
    let held = desktop.ask(&json!({ "op": "holds", "label": "Undo" }));
    let mut after = desktop.frames();
    while after != before && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
        after = desktop.frames();
    }
    let logged = logged(&desktop.log(), SwapAnswer::Undo);
    let verdict = if after == before {
        Ok(())
    } else {
        Err(lost_press(desktop.notice_age(), logged)
            .unwrap_or(Fault::Wrong("Tessera took Undo and the windows stayed")))
    };
    let facts = format!(
        "press={} held-after-1s={held} {logged:?} before={before:?} after={after:?}",
        desktop.pressed
    );
    settle(desktop, TEST, verdict, &facts);
}

#[test]
#[ignore = "live session: tiles four windows and presses a system notice"]
fn swap_picture_live_dismiss_keeps_the_arrangement() {
    const TEST: &str = "swap_picture_live_dismiss_keeps_the_arrangement";
    let Some(mut desktop) = desktop(TEST) else {
        return;
    };
    answer_offer(&mut desktop, "dismiss", Decision::Dismiss);
    // Windows that stay prove nothing about a press that did not arrive.
    let logged = logged(&desktop.log(), SwapAnswer::Dismiss);
    let verdict = lost_press(desktop.notice_age(), logged).map_or(Ok(()), Err);
    let facts = format!("press={} {logged:?}", desktop.pressed);
    settle(desktop, TEST, verdict, &facts);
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

/// The hero shows both layouts and the arrow whole, in their proportions at the scale of the
/// desktop, and says in words what it shows.
#[test]
#[ignore = "live session: tiles four windows and opens Notification Center"]
fn swap_picture_live_notification_center_shows_the_whole_comparison() {
    const TEST: &str = "swap_picture_live_notification_center_shows_the_whole_comparison";
    let Some(mut desktop) = desktop(TEST) else {
        return;
    };
    desktop.show_offer();
    let before = desktop.frames();
    desktop.ask(&json!({ "op": "text", "text": TITLE }));
    desktop.ask(&json!({ "op": "center" }));
    let answer = desktop.ask(&json!({ "op": "image" }));
    desktop.shoot("notification-center");
    let pixels = desktop.hero_pixels();
    // Closes it again before an assertion can stop the test.
    desktop.ask(&json!({ "op": "close" }));
    assert_eq!(desktop.frames(), before, "opening the notice moved windows");
    let parts = pixels.as_ref().map(hero_parts);
    let facts = format!(
        "{} hero={} parts sent and drawn: {parts:?}",
        answer["seen"], answer["hero"]["bounds"]
    );
    let verdict = center_verdict(&answer).and_then(|()| hero_verdict(pixels.as_ref()));
    settle(desktop, TEST, verdict, &facts);
}

/// A button of a Tessera that quit starts Tessera and repeats no swap. Windows gives that start the
/// settings of the account, so it can arrange the windows: two normal starts say how.
#[test]
#[ignore = "live session: tiles four windows and presses the notice of a Tessera that quit"]
fn swap_picture_live_button_after_quit_only_starts_tessera() {
    const TEST: &str = "swap_picture_live_button_after_quit_only_starts_tessera";
    let Some(mut desktop) = desktop(TEST) else {
        return;
    };
    // Every start has new windows in the same places and the same offer before it.
    let starts = [false, true, false].map(|from_the_notice| {
        let offered = desktop.show_offer().frames;
        desktop.ask(&json!({ "op": "text", "text": TITLE }));
        desktop.ask(&json!({ "op": "quit" }));
        if from_the_notice {
            desktop.press_button(APPLY);
        } else {
            desktop.ask(&json!({ "op": "normal" }));
        }
        let start = desktop.follow_start(&offered);
        desktop.stop();
        start
    });
    settle(
        desktop,
        TEST,
        start_verdict(&starts),
        &format!("normal, notice, normal: {starts:?}"),
    );
}

/// Why a case does not pass. What it could not observe is not a fault of Tessera, and not a pass.
#[derive(Debug, Eq, PartialEq)]
enum Fault {
    Unobserved(&'static str),
    Wrong(&'static str),
}

/// Ends the case by its verdict. `facts` hold no words of a notice.
fn settle(desktop: WindowsDesktop, test: &str, verdict: Result<(), Fault>, facts: &str) {
    match verdict {
        Ok(()) => {}
        Err(Fault::Wrong(why)) => panic!("{why}: {facts}"),
        Err(Fault::Unobserved(why)) => {
            // The exit runs no destructor, and this one cleans the desktop.
            drop(desktop);
            exit_unrun(test, "observation", &format!("{why}: {facts}"));
        }
    }
}

/// What the log of Tessera says about one answer to a notice since its start.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Logged {
    taken: usize,
    unmatched: usize,
}

fn logged(log: &str, answer: SwapAnswer) -> Logged {
    let answer = format!("answer: {answer:?} }}");
    let count = |wanted: &dyn Fn(&str) -> bool| log.lines().filter(|line| wanted(line)).count();
    Logged {
        taken: count(&|line| line.contains("source=\"tray\"") && line.contains(&answer)),
        unmatched: count(&|line| line.contains("Windows notice action did not match")),
    }
}

/// Where a press on a button was lost, `None` when Tessera took the answer. The notice was at most
/// `age` old.
fn lost_press(age: Duration, logged: Logged) -> Option<Fault> {
    if logged.taken > 0 {
        None
    } else if logged.unmatched == 0 {
        Some(Fault::Unobserved("the press did not reach Tessera"))
    } else if age >= native_notice_lifetime(true) {
        Some(Fault::Unobserved("the notice can have expired"))
    } else {
        Some(Fault::Wrong("Tessera refused a button of its notice"))
    }
}

/// The pixels of a picture in rows, four bytes each with the alpha last.
struct Pixels {
    width: usize,
    height: usize,
    bytes: Vec<u8>,
}

/// The left, top, right and bottom pixel of a part of a picture.
type Part = [usize; 4];

impl Pixels {
    fn new(width: usize, height: usize, bytes: Vec<u8>) -> Self {
        assert_eq!(bytes.len(), width * height * 4, "{width} by {height}");
        Self {
            width,
            height,
            bytes,
        }
    }

    fn at(&self, x: usize, y: usize) -> &[u8] {
        &self.bytes[(y * self.width + x) * 4..][..4]
    }

    /// The parts with content between `edge` and the same distance from the right side. Empty columns
    /// separate them.
    fn parts(&self, edge: usize, content: impl Fn(&[u8]) -> bool) -> Vec<Part> {
        let mut parts: Vec<Part> = Vec::new();
        let mut open = false;
        for x in edge..self.width.saturating_sub(edge) {
            let mut rows = (0..self.height).filter(|y| content(self.at(x, *y)));
            let top = rows.next();
            let bottom = rows.next_back().or(top);
            match (top.zip(bottom), parts.last_mut()) {
                (None, _) => open = false,
                (Some((top, bottom)), Some(part)) if open => {
                    *part = [part[0], part[1].min(top), x, part[3].max(bottom)];
                }
                (Some((top, bottom)), _) => {
                    parts.push([x, top, x, bottom]);
                    open = true;
                }
            }
        }
        parts
    }
}

/// The scale at which Windows draws the hero. It keeps its height and cuts its width.
fn hero_scale([sent, drawn]: &[Pixels; 2]) -> f64 {
    drawn.height as f64 / sent.height as f64
}

/// The parts of the picture that Tessera sent, and those on the screen.
fn hero_parts(pixels: &[Pixels; 2]) -> [Vec<Part>; 2] {
    let [sent, drawn] = pixels;
    // The frame of the notice covers some pixels at both sides.
    let edge = (5. * hero_scale(pixels)).ceil() as usize;
    // The left margin is empty.
    let plain = drawn.at(2 * edge, drawn.height / 2);
    [
        sent.parts(0, |pixel| pixel[3] >= 64),
        drawn.parts(edge, |pixel| {
            pixel.iter().zip(plain).any(|(a, b)| a.abs_diff(*b) > 24)
        }),
    ]
}

/// Every part that Tessera sent is on the screen, whole, in its place and in its proportions.
fn hero_verdict(pixels: Option<&[Pixels; 2]>) -> Result<(), Fault> {
    let Some(pixels) = pixels else {
        return Err(Fault::Unobserved("the picture did not come to rest"));
    };
    let scale = hero_scale(pixels);
    let [sent, drawn] = hero_parts(pixels);
    if sent.is_empty() {
        return Err(Fault::Wrong("the picture has no content"));
    }
    let same = |sent: &Part, drawn: &Part| {
        sent.iter()
            .zip(drawn)
            .all(|(sent, drawn)| (*sent as f64 * scale - *drawn as f64).abs() <= 2. * scale)
    };
    if sent.len() != drawn.len() || !sent.iter().zip(&drawn).all(|(a, b)| same(a, b)) {
        return Err(Fault::Wrong("the hero is cut, moved or stretched"));
    }
    Ok(())
}

/// Judges the picture only in a notice that Notification Center draws with its buttons.
fn center_verdict(answer: &Value) -> Result<(), Fault> {
    let seen = &answer["seen"];
    for (fact, missing) in [
        ("held", "Windows did not hold the notice"),
        ("center", "Notification Center did not open"),
        ("line", "Notification Center did not draw the notice"),
        ("own", "the notice could not be told from its neighbours"),
        ("buttons", "the notice stayed collapsed"),
    ] {
        if seen[fact] != true {
            return Err(Fault::Unobserved(missing));
        }
    }
    let hero = &answer["hero"];
    if hero.is_null() {
        // One look can come before the picture is drawn.
        return Err(if seen["looks"].as_u64() < Some(3) {
            Fault::Unobserved("the notice left before its picture could be read")
        } else {
            Fault::Wrong("the expanded notice shows no hero")
        });
    }
    if !hero["name"]
        .as_str()
        .is_some_and(|name| name.contains(TITLE))
    {
        return Err(Fault::Wrong("the hero has no alternative text"));
    }
    Ok(())
}

/// One start of Tessera after the case quit its own, and what it made of the windows.
#[derive(Clone, Debug)]
struct Start {
    file: String,
    words: String,
    consoles: u64,
    /// `None` when the windows did not come to rest.
    frames: Option<Vec<Rect>>,
    /// The windows were once in the places of the offered swap.
    offered: bool,
}

/// Compares the start from the notice with the normal starts before and after it. Tessera keeps
/// state between two starts, so only what both normal starts do is what a start does.
fn start_verdict([first, notice, last]: &[Option<Start>; 3]) -> Result<(), Fault> {
    let Some(notice) = notice else {
        return Err(Fault::Wrong("the button did not start Tessera"));
    };
    let (Some(first), Some(last)) = (first, last) else {
        return Err(Fault::Unobserved("a normal start did not run"));
    };
    if !first.words.is_empty()
        || !last.words.is_empty()
        || !notice.words.starts_with("----AppNotificationActivated:")
    {
        return Err(Fault::Unobserved("a start was of another kind"));
    }
    if first.offered || last.offered {
        return Err(Fault::Unobserved("a normal start looks like the offer"));
    }
    if notice.offered {
        return Err(Fault::Wrong("the button of an old notice swapped"));
    }
    if first.frames.is_none() || notice.frames.is_none() || last.frames.is_none() {
        return Err(Fault::Unobserved("the windows did not come to rest"));
    }
    if first.frames != last.frames {
        return Err(Fault::Unobserved("two normal starts differ"));
    }
    if notice.frames == first.frames {
        return Ok(());
    }
    let kind = |start: &Start| (start.file.clone(), start.consoles);
    Err(
        if kind(notice) == kind(first) && kind(notice) == kind(last) {
            Fault::Wrong("the start from an old notice is not a normal one")
        } else {
            Fault::Unobserved("the starts cannot be compared")
        },
    )
}

#[test]
fn a_lost_press_names_where_it_was_lost() {
    let line = |answer| {
        let action = tessera_ui::tray::TrayAction::AnswerSwap {
            id: "a".into(),
            answer,
        };
        format!("T DEBUG tessera_app::wiring::input: source=\"tray\" action={action:?}\n")
    };
    let refused = "T  WARN n: Windows notice action did not match a pending action\n";
    let young = Duration::from_secs(1);
    let undo = |log: &str, age| lost_press(age, logged(log, SwapAnswer::Undo));
    // The run on 0104455622: only the answer to the offer arrived.
    let apply = line(SwapAnswer::Apply);
    assert!(matches!(undo(&apply, young), Some(Fault::Unobserved(_))));
    let log = apply.clone() + refused;
    assert!(matches!(undo(&log, young), Some(Fault::Wrong(_))));
    let old = Duration::from_secs(60);
    assert!(matches!(undo(&log, old), Some(Fault::Unobserved(_))));
    assert_eq!(undo(&(apply + &line(SwapAnswer::Undo)), young), None);
}

#[test]
fn a_picture_is_judged_only_in_an_expanded_notice() {
    let good = json!({
        "seen": { "held": true, "center": true, "line": true, "own": true, "buttons": true, "looks": 3 },
        "hero": { "name": TITLE },
    });
    assert_eq!(center_verdict(&good), Ok(()));
    let with = |at: &str, value: Value| {
        let mut answer = good.clone();
        *answer.pointer_mut(at).expect("a known fact") = value;
        center_verdict(&answer)
    };
    for fact in ["held", "center", "line", "own", "buttons"] {
        let verdict = with(&format!("/seen/{fact}"), json!(false));
        assert!(matches!(verdict, Err(Fault::Unobserved(_))), "{fact}");
    }
    for (at, value) in [("/hero", Value::Null), ("/hero/name", json!(""))] {
        assert!(matches!(with(at, value), Err(Fault::Wrong(_))), "{at}");
    }
}

/// Notification Center shows 334 of the 364 pixels, so it cuts the suggested layout at the wider
/// places of macOS.
#[test]
fn a_cut_or_stretched_hero_fails() {
    use tessera_ui::notification::PicturePlatform;

    let mut notice =
        tessera_ui::hud::HudNotice::told(tessera_ui::toolkit::component::Level::Info, TITLE);
    let layout = tessera_ui::hud::HudPictureSource::BuiltIn;
    notice.comparison = Some((layout(LayoutId::Tall), layout(LayoutId::Wide)));
    let tree = tessera_ui::toolkit::tray::notification_of("Tessera", &notice);
    let picture = tree.root().notice_picture.as_ref().expect("a comparison");
    let sent = |platform| {
        let values = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT;
        let raster = picture.raster(platform, &values, true, false).unwrap();
        let pixels = raster.pixels;
        Pixels::new(pixels.width, pixels.height, pixels.rgba)
    };
    // The screen shows `width` by `height` pixels; `source` names the column that is drawn at one.
    let shown = |platform, (width, height): (usize, usize), source: fn(usize) -> usize| {
        let sent = sent(platform);
        let mut bytes = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let framed = x < 5 || x + 5 >= width;
                let pixel = sent.at(source(x), y * sent.height / height);
                let alpha = f64::from(pixel[3]) / 255.;
                bytes.extend(pixel[..3].iter().map(|part| match framed {
                    true => 25,
                    false => (f64::from(*part) * alpha + 242. * (1. - alpha)) as u8,
                }));
                bytes.push(255);
            }
        }
        hero_verdict(Some(&[sent, Pixels::new(width, height, bytes)]))
    };
    let windows = PicturePlatform::Windows;
    assert_eq!(shown(windows, (364, 180), |x| x), Ok(()), "a banner");
    assert_eq!(shown(windows, (334, 180), |x| x), Ok(()), "the center");
    assert_eq!(shown(windows, (501, 270), |x| x * 2 / 3), Ok(()), "at 150%");
    for (wrong, verdict) in [
        ("cut", shown(PicturePlatform::Macos, (334, 180), |x| x)),
        ("squeezed", shown(windows, (334, 180), |x| x * 364 / 334)),
        ("moved", shown(windows, (334, 180), |x| x + 15)),
    ] {
        assert!(matches!(verdict, Err(Fault::Wrong(_))), "{wrong}");
    }
    assert!(matches!(hero_verdict(None), Err(Fault::Unobserved(_))));
}

#[test]
fn an_old_notice_is_compared_with_normal_starts() {
    let frame = |x, y, width, height| Rect::new(x, y, width, height).unwrap();
    let start = |words: &str, frames| {
        Some(Start {
            file: "tessera.exe".into(),
            words: words.into(),
            consoles: 4,
            frames: Some(frames),
            offered: false,
        })
    };
    let moved = vec![frame(1284, 257, 1268, 42)];
    let normal = start("", moved.clone());
    let notice = start("----AppNotificationActivated: -Embedding", moved);
    let verdict = |notice: &Option<Start>, last: &Option<Start>| {
        start_verdict(&[normal.clone(), notice.clone(), last.clone()])
    };
    let change = |start: &Option<Start>, change: fn(&mut Start)| {
        let mut start = start.clone().unwrap();
        change(&mut start);
        Some(start)
    };
    assert_eq!(verdict(&notice, &normal), Ok(()));

    let other = change(&notice, |start| start.frames = Some(Vec::new()));
    for wrong in [
        None,
        other.clone(),
        change(&notice, |start| start.offered = true),
    ] {
        assert!(matches!(verdict(&wrong, &normal), Err(Fault::Wrong(_))));
    }
    for (notice, last) in [
        (notice.clone(), None),
        (normal.clone(), normal.clone()),
        (
            notice.clone(),
            change(&normal, |start| start.frames = Some(Vec::new())),
        ),
        (
            notice.clone(),
            change(&normal, |start| start.offered = true),
        ),
        (change(&notice, |start| start.frames = None), normal.clone()),
        (change(&other, |start| start.consoles = 5), normal.clone()),
    ] {
        let verdict = verdict(&notice, &last);
        assert!(matches!(verdict, Err(Fault::Unobserved(_))), "{verdict:?}");
    }
}

/// Kept next to the reader above: a wrong decoder would read the wrong picture.
#[test]
fn a_picture_uri_names_its_file() {
    assert_eq!(
        local_file("file:///C:/Users/name/A%20%26%20caf%C3%A9.png"),
        Path::new("C:/Users/name/A & café.png")
    );
}
