// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(any(target_os = "linux", target_os = "macos", windows))]
//! Tier 4 measurement probe, not an acceptance test: what the session's window system does
//! with frames a scrolling layout would ask for (partly or fully outside the work area, across
//! two outputs, minimized and restored, and many windows moved per step).
//!
//! It opens its own windows only, drives them through the backend facets the daemon uses
//! (geometry request, minimize, focus request, snapshot) and prints one line per measurement:
//! `probe=<case> platform=<p> requested=<rect> observed=<rect|none> ms=<n>` plus the result
//! the adapter reported. A refusal or a clamp is data; only a harness error fails the run.
//!
//! Run in a real session: `cargo nextest run --locked --profile tier4 --run-ignored only
//! -p tessera-app --test smoke_scrolling_feasibility --no-capture`.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tessera_backend::{BackendSession, GeometryOutcome, OperationResult, WindowId, WindowInfo};
use tessera_core::geometry::Rect;

/// Windows of the latency case, per run.
const LATENCY_COUNTS: [u32; 3] = [2, 4, 8];
/// Scroll steps per latency run.
const LATENCY_STEPS: u32 = 20;
/// How long the fixture windows may take to show up in the inventory.
const FIXTURE_DEADLINE: Duration = Duration::from_secs(20);
/// How long a state change (minimize, restore) may take to be observed.
const STATE_DEADLINE: Duration = Duration::from_secs(3);

#[cfg(target_os = "linux")]
const FIXTURE: &str = r#"
import sys, gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
windows = []
for title in sys.argv[1:]:
    window = Gtk.Window(title=title)
    window.set_default_size(320, 240)
    window.present()
    windows.append(window)
GLib.MainLoop().run()
"#;

#[cfg(windows)]
const FIXTURE: &str = r#"
Add-Type -AssemblyName System.Windows.Forms
$forms = @(foreach ($title in $args) {
    $form = New-Object System.Windows.Forms.Form
    $form.Text = $title
    $form.Width = 320
    $form.Height = 240
    $form.Show()
    $form
})
[System.Windows.Forms.Application]::Run($forms[0])
"#;

#[cfg(target_os = "macos")]
const FIXTURE: &str = r#"
function run(argv) {
    ObjC.import('Cocoa');
    var app = $.NSApplication.sharedApplication;
    app.setActivationPolicy($.NSApplicationActivationPolicyRegular);
    var windows = [];
    argv.forEach(function (title, i) {
        var window = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
            $.NSMakeRect(100 + 30 * i, 100 + 30 * i, 320, 240), 15, 2, false);
        window.title = title;
        window.makeKeyAndOrderFront(null);
        windows.push(window);
    });
    app.activateIgnoringOtherApps(true);
    app.run;
}
"#;

/// The fixture process; killed when dropped, so its windows go with it.
struct Fixture {
    child: Child,
    _dir: tempfile::TempDir,
}

impl Fixture {
    fn spawn(titles: &[String]) -> Self {
        let dir = tempfile::tempdir().expect("fixture dir");
        #[cfg(target_os = "linux")]
        let command = {
            let mut command = Command::new("python3");
            command.arg("-c").arg(FIXTURE);
            command
        };
        #[cfg(windows)]
        let command = {
            let script = dir.path().join("fixture.ps1");
            std::fs::write(&script, FIXTURE).expect("fixture script");
            let mut command = Command::new("powershell.exe");
            command
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(script);
            command
        };
        #[cfg(target_os = "macos")]
        let command = {
            let script = dir.path().join("fixture.js");
            std::fs::write(&script, FIXTURE).expect("fixture script");
            let mut command = Command::new("osascript");
            command.args(["-l", "JavaScript"]).arg(script);
            command
        };
        let mut command = command;
        let child = command
            .args(titles)
            .stdin(Stdio::null())
            .spawn()
            .expect("fixture process");
        Self { child, _dir: dir }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn show(rect: Option<Rect>) -> String {
    rect.map_or_else(
        || "none".to_owned(),
        |r| format!("{}x{}{:+}{:+}", r.width(), r.height(), r.x(), r.y()),
    )
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("probe rect")
}

fn right(r: Rect) -> i32 {
    r.x() + i32::try_from(r.width()).expect("width")
}

fn intersects(a: Rect, b: Rect) -> bool {
    a.x() < right(b)
        && b.x() < right(a)
        && a.y() < b.y() + i32::try_from(b.height()).expect("height")
        && b.y() < a.y() + i32::try_from(a.height()).expect("height")
}

/// The result the adapter reported, in one word, and the frame it observed, if any.
fn verdict(result: &OperationResult<GeometryOutcome>) -> (String, Option<Rect>) {
    match result {
        OperationResult::Applied { observed, .. } => {
            (format!("{}", observed.status), Some(observed.effective))
        }
        OperationResult::Partial { observed, detail } => (
            format!(
                "partial:{}:{detail:?}",
                observed.map_or_else(|| "-".to_owned(), |o| o.status.to_string())
            ),
            observed.map(|o| o.effective),
        ),
        OperationResult::PendingConfirmation { .. } => ("pending".to_owned(), None),
        OperationResult::Denied { reason } => (format!("denied:{reason:?}"), None),
        OperationResult::Unsupported { reason } => (format!("unsupported:{reason:?}"), None),
    }
}

struct Probe {
    session: BackendSession,
    platform: String,
}

impl Probe {
    fn info(&self, window: WindowId) -> Option<WindowInfo> {
        let snapshot = self.session.driver().snapshot().expect("snapshot");
        snapshot.window(window).cloned()
    }

    /// The fixture windows by title, once every one is in the inventory.
    fn find(&self, titles: &[String]) -> Vec<WindowId> {
        let deadline = Instant::now() + FIXTURE_DEADLINE;
        loop {
            let _ = self.session.driver().tick_fresh();
            let snapshot = self.session.driver().snapshot().expect("snapshot");
            let found: Vec<Option<WindowId>> = titles
                .iter()
                .map(|title| {
                    snapshot.windows.iter().map(|w| w.window).find(|&window| {
                        self.session
                            .window_metadata(window)
                            .ok()
                            .flatten()
                            .is_some_and(|m| &m.title == title)
                    })
                })
                .collect();
            if found.iter().all(Option::is_some) {
                return found.into_iter().flatten().collect();
            }
            assert!(
                Instant::now() < deadline,
                "harness: fixture windows {titles:?} not in the inventory"
            );
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// The window's frame after a fresh read.
    fn frame(&self, window: WindowId) -> Option<Rect> {
        let _ = self.session.driver().tick_fresh();
        self.info(window).map(|i| i.frame)
    }

    /// Sends one geometry request; when the adapter answers before observing, polls the
    /// frame until it differs from `before` or the state deadline passes.
    fn request(
        &self,
        window: WindowId,
        target: Rect,
        before: Option<Rect>,
        start: Instant,
    ) -> (String, Option<Rect>) {
        let result = self
            .session
            .geometry_request()
            .expect("geometry request facet")
            .request(window, target);
        let (result, observed) = match result {
            Ok(result) => verdict(&result),
            Err(error) => (format!("error:{error}"), None),
        };
        if observed.is_some() {
            return (result, observed);
        }
        loop {
            let read = self.frame(window);
            if read != before || before == Some(target) {
                return (result, read);
            }
            if start.elapsed() >= STATE_DEADLINE {
                return (result, None);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// One geometry request, timed to the observed frame, printed.
    fn place(&self, case: &str, window: WindowId, target: Rect) -> Option<Rect> {
        let before = self.frame(window);
        let start = Instant::now();
        let (result, observed) = self.request(window, target, before, start);
        let ms = start.elapsed().as_millis();
        let info = self.info(window);
        let mapped = info.as_ref().map_or_else(
            || "absent".to_owned(),
            |i| format!("iconic={:?}", i.state.iconic.known()),
        );
        println!(
            "probe={case} platform={} requested={} before={} observed={} result={result} {mapped} ms={ms}",
            self.platform,
            show(Some(target)),
            show(before),
            show(observed),
        );
        observed
    }

    /// Waits for the window's iconic state to read `iconic`; the elapsed time when it does.
    fn wait_iconic(&self, window: WindowId, iconic: bool, start: Instant) -> Option<u128> {
        while start.elapsed() < STATE_DEADLINE {
            let _ = self.session.driver().tick_fresh();
            if self
                .info(window)
                .is_some_and(|i| i.state.iconic.known() == Some(&iconic))
            {
                return Some(start.elapsed().as_millis());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }
}

fn percentile(sorted: &[u128], p: usize) -> u128 {
    sorted[(sorted.len() * p).div_ceil(100).saturating_sub(1)]
}

#[test]
#[ignore = "live session: measures the real window system; run with --run-ignored only"]
fn scrolling_feasibility_probe() {
    // The Linux fixture is a PyGObject GTK 4 script: without them no fixture window maps.
    #[cfg(target_os = "linux")]
    if !Command::new("python3")
        .args(["-c", "import gi; gi.require_version('Gtk', '4.0')"])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
    {
        tessera_backend_test_support::live_session::skip(
            "scrolling_feasibility_probe",
            "the fixture needs python3 with PyGObject and GTK 4 introspection",
        );
        return;
    }
    let titles: Vec<String> = (0..8)
        .map(|i| format!("tessera-scroll-probe-{}-{i}", std::process::id()))
        .collect();
    // The fixture maps its windows before the session reads its first inventory: the macOS
    // adapter lists the running apps once its process has no run loop to refresh them.
    let _fixture = Fixture::spawn(&titles);
    std::thread::sleep(Duration::from_secs(2));
    tessera_app::platform::use_session_folders();
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
        .expect("harness: integrations");
    tessera_app::platform::wait_for_integrations();
    let session = tessera_app::platform::backend_registry()
        .expect("harness: backend registry")
        .select(None)
        .expect("harness: backend session");
    let probe = Probe {
        platform: format!("{}/{}", std::env::consts::OS, session.id()),
        session,
    };
    let snapshot = probe.session.driver().snapshot().expect("snapshot");
    let outputs: Vec<Rect> = snapshot
        .outputs
        .iter()
        .filter(|o| o.connected)
        .filter_map(|o| o.frame)
        .collect();
    let primary = snapshot
        .outputs
        .iter()
        .filter(|o| o.connected && o.frame.is_some())
        .max_by_key(|o| o.primary)
        .expect("harness: a connected output");
    let area = probe
        .session
        .output_geometry()
        .and_then(|g| g.work_area(primary.output))
        .unwrap_or(snapshot.screen);
    let width = area.width() / 3;
    let height = area.height() / 2;
    let w = i32::try_from(width).expect("width");
    println!(
        "probe=setup platform={} work_area={} outputs={} column={}",
        probe.platform,
        show(Some(area)),
        outputs
            .iter()
            .map(|o| show(Some(*o)))
            .collect::<Vec<_>>()
            .join(","),
        show(Some(rect(0, 0, width, height))),
    );

    let windows = probe.find(&titles);
    let first = windows[0];
    let home = rect(area.x(), area.y(), width, height);
    probe.place("home", first, home);

    // A: partly outside the work area, left and right.
    probe.place(
        "A-left",
        first,
        rect(area.x() - w / 2, area.y(), width, height),
    );
    probe.place(
        "A-right",
        first,
        rect(right(area) - w / 2, area.y(), width, height),
    );
    // B: fully outside, right and left.
    probe.place(
        "B-right",
        first,
        rect(right(area) + 10, area.y(), width, height),
    );
    probe.place(
        "B-left",
        first,
        rect(area.x() - w - 10, area.y(), width, height),
    );

    // C: a frame that crosses the edge of the work area where another output starts.
    let primary_frame = primary.frame.expect("primary frame");
    match outputs.iter().find(|o| **o != primary_frame) {
        Some(&other) => {
            let seam = if other.x() >= right(primary_frame) {
                right(primary_frame) - w / 2
            } else {
                primary_frame.x() - w / 2
            };
            let observed = probe.place("C-seam", first, rect(seam, area.y(), width, height));
            println!(
                "probe=C-bleed platform={} other={} bleeds={}",
                probe.platform,
                show(Some(other)),
                observed.is_some_and(|o| intersects(o, other)),
            );
        }
        None => println!(
            "probe=C-seam platform={} GAP=one-connected-output",
            probe.platform
        ),
    }
    probe.place("home", first, home);

    // D: minimize, then restore through a focus request.
    let start = Instant::now();
    let minimized = probe
        .session
        .window_minimize()
        .map(|m| m.minimize_window(first));
    let sent = start.elapsed().as_millis();
    let seen = probe.wait_iconic(first, true, start);
    println!(
        "probe=D-minimize platform={} result={minimized:?} sent_ms={sent} observed_iconic_ms={seen:?} taskbar=unobserved animation=unobserved",
        probe.platform,
    );
    let start = Instant::now();
    let restored = probe.session.window_focus_request().map(|f| f.focus(first));
    let sent = start.elapsed().as_millis();
    let seen = probe.wait_iconic(first, false, start);
    let active = probe
        .session
        .driver()
        .snapshot()
        .ok()
        .and_then(|s| s.active_window);
    println!(
        "probe=D-restore platform={} via=focus-request result={restored:?} sent_ms={sent} observed_restored_ms={seen:?} focused={} taskbar=unobserved animation=unobserved",
        probe.platform,
        active == Some(first),
    );
    let frame = probe.info(first).map(|i| i.frame);
    println!(
        "probe=D-frame platform={} requested={} observed={} ms=0",
        probe.platform,
        show(Some(home)),
        show(frame),
    );

    // E: N columns scrolled by a quarter column per step; one step places every column.
    for count in LATENCY_COUNTS {
        let columns = &windows[..usize::try_from(count).expect("count")];
        let mut steps: Vec<u128> = Vec::new();
        let mut placements: Vec<u128> = Vec::new();
        let mut unobserved = 0;
        for step in 0..LATENCY_STEPS {
            // Scrolls a quarter column and back, so every target differs from the frame
            // before it and stays where the case A and B placements already landed.
            let offset = i32::try_from(step % 2).expect("step") * w / 4;
            let start = Instant::now();
            for (i, &window) in columns.iter().enumerate() {
                let x = area.x() + i32::try_from(i).expect("index") * w - offset;
                let target = rect(x, area.y(), width, height);
                let before = probe.info(window).map(|i| i.frame);
                let placed = Instant::now();
                if probe.request(window, target, before, placed).1.is_some() {
                    placements.push(placed.elapsed().as_millis());
                } else {
                    unobserved += 1;
                }
            }
            steps.push(start.elapsed().as_millis());
        }
        steps.sort_unstable();
        placements.sort_unstable();
        println!(
            "probe=E platform={} n={count} steps={LATENCY_STEPS} median_ms={} p95_ms={} max_ms={} placement_median_ms={:?} unobserved_placements={unobserved}",
            probe.platform,
            percentile(&steps, 50),
            percentile(&steps, 95),
            steps[steps.len() - 1],
            (!placements.is_empty()).then(|| percentile(&placements, 50)),
        );
    }
}
