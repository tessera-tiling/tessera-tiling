// SPDX-License-Identifier: GPL-3.0-or-later
//! Real native fullscreen: the session writes `AXFullScreen` on a window of a child process this
//! test spawns (a window of the writing process answers the write with `kAXErrorFailure`) and the
//! window owns a dedicated Space on the display it was on, covering that display; leaving gives
//! the display back.
//!
//! Needs Accessibility trust, and the Space switch is visible on the desktop it runs on, so it
//! runs only inside the signed `app.tesseratiling.Smoke` bundle (see AGENTS.md) and only with
//! `TESSERA_FULLSCREEN_LIVE=1`. `TESSERA_FULLSCREEN_CAPTURE_DIR` makes it write one
//! `fullscreen-display-<n>.req` (the `screencapture` arguments) per display while the window
//! is in the mode; the process that holds the Screen Recording grant answers each by writing
//! `<name>.png` and removing the request. `TESSERA_FULLSCREEN_ON_DISPLAY=<n>` (0-based,
//! `NSScreen.screens` order) opens the window on that display.
//! `TESSERA_LIVE_SCENARIO=two_displays` opens one window per display (0 and 1) and puts both in
//! the mode at once; `TESSERA_FULLSCREEN_HOLD_DIR` holds them there (see `drive_two_displays`).
//! `TESSERA_LIVE_SCENARIO=fixed_width` opens a window whose width cannot change and gives it a
//! taller and wider frame.
//! `harness = false`: `NSWindow` is main-thread only, and libtest runs tests off the main thread.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSColor, NSEventMask,
        NSScreen, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize, NSString};
    use tessera_backend::registry::SessionDriver;
    use tessera_backend_macos::MacOsAxSession;
    use tessera_backend_macos::client::{AxAttribute, AxClient, AxWindowSnapshot, SystemAxClient};
    use tessera_core::geometry::Rect;

    const TITLE: &str = "tessera-fullscreen-live";
    const STEP: Duration = Duration::from_secs(15);
    /// The pid of the child that owns the window.
    static HOST: AtomicU32 = AtomicU32::new(0);
    thread_local! {
        static HOST_STATE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    }

    /// The test window of the host process `me`.
    fn hosted_by(client: &SystemAxClient, me: u32) -> Option<AxWindowSnapshot> {
        client
            .windows()
            .ok()?
            .into_iter()
            .find(|w| w.pid == Some(me) && w.title == TITLE)
    }

    /// Polls until `done` accepts our window.
    fn wait_for(
        client: &SystemAxClient,
        what: &str,
        done: impl Fn(&AxWindowSnapshot) -> bool,
    ) -> AxWindowSnapshot {
        wait_for_host(client, HOST.load(Ordering::SeqCst), what, done)
    }

    /// Polls until `done` accepts the window of the host process `me`.
    fn wait_for_host(
        client: &SystemAxClient,
        me: u32,
        what: &str,
        done: impl Fn(&AxWindowSnapshot) -> bool,
    ) -> AxWindowSnapshot {
        let end = Instant::now() + STEP;
        loop {
            if let Some(window) = hosted_by(client, me).filter(&done) {
                return window;
            }
            if Instant::now() >= end {
                let seen = client.windows();
                let mine: Vec<_> = seen
                    .iter()
                    .flatten()
                    .filter(|w| w.pid == Some(me))
                    .map(|w| (&w.title, w.frame, w.fullscreen))
                    .collect();
                panic!(
                    "timed out waiting for: {what}; windows read: {:?}; ours: {mine:?}",
                    seen.as_ref().map(Vec::len)
                );
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Asks the capture process for one shot per display and waits until it has answered each.
    fn capture(dir: &Path, displays: usize) {
        let requests: Vec<PathBuf> = (1..=displays)
            .map(|n| dir.join(format!("fullscreen-display-{n}.req")))
            .collect();
        for (n, request) in requests.iter().enumerate() {
            std::fs::write(request, format!("-D {}", n + 1)).expect("the capture request");
        }
        let end = Instant::now() + Duration::from_secs(60);
        while requests.iter().any(|request| request.exists()) {
            assert!(Instant::now() < end, "the capture process never answered");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Everything that talks to the Accessibility API runs here: a window of this process
    /// answers it only while the main thread turns its run loop.
    fn drive(capture_dir: Option<PathBuf>) {
        let client = Arc::new(SystemAxClient::new());
        assert!(client.is_process_trusted(), "needs Accessibility trust");
        let session = MacOsAxSession::new(Arc::clone(&client));
        let facet = session
            .window_fullscreen()
            .expect("a trusted session advertises real fullscreen");

        let before = wait_for(&client, "the window to be listed", |_| true);
        // AppKit enables the attribute once the window is on screen and key.
        let end = Instant::now() + STEP;
        while !client
            .is_attribute_settable(before.window_id, AxAttribute::Fullscreen)
            .unwrap_or(false)
        {
            assert!(
                Instant::now() < end,
                "AXFullScreen never became settable: {:?}",
                client.is_attribute_settable(before.window_id, AxAttribute::Fullscreen)
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(!before.fullscreen);
        let displays = client.displays().expect("the displays read");
        let home = displays
            .iter()
            .find(|d| contains(d.full_area, before.frame))
            .expect("the window sits on one display")
            .clone();

        let entered = facet.set_fullscreen(before.window_id, true).expect("enter");
        println!("enter: {entered:?}");
        let inside = wait_for(&client, "AXFullScreen to read true", |w| w.fullscreen);
        // The Space transition animates; the window then covers the display it came from.
        // A notched display keeps its camera housing out of the window: full width, the bottom
        // edge on the display's, the top at the housing's lower edge.
        let covering = wait_for(&client, "the window to cover its display", |w| {
            w.frame.x() == home.full_area.x()
                && w.frame.width() == home.full_area.width()
                && w.frame.y() + i32::try_from(w.frame.height()).unwrap_or(0)
                    == home.full_area.y() + i32::try_from(home.full_area.height()).unwrap_or(0)
                && w.frame.y() - home.full_area.y() <= 64
        });
        println!(
            "fullscreen: frame {:?} == display {:?} ({} display(s)); window kind {:?}",
            covering.frame,
            home.name,
            displays.len(),
            inside.kind
        );
        // The session reports the full-screen window on the display of its Space.
        let snapshot = session.snapshot().expect("the session snapshot");
        let reported = snapshot
            .windows
            .iter()
            .find(|w| w.window == before.window_id)
            .map(|w| w.output);
        println!(
            "fullscreen: output {reported:?}, display output {:?}",
            home.output_id
        );
        assert_eq!(reported, Some(Some(home.output_id)));
        // The inspection carries the OS fullscreen fact the Windows-list badge reads
        // first: a live fullscreen window reports it, and never reports floating.
        // The inspection serves the last inventory, so it can lag the entering
        // Space by one refresh; poll until it carries the live AX fact.
        let end = Instant::now() + STEP;
        let inspected = loop {
            let found = session
                .inspection()
                .expect("inspection")
                .windows(
                    tessera_backend::InspectionRequest {
                        scope: tessera_backend::InspectionScope::All,
                        titles: tessera_backend::TitleVisibility::Visible,
                    },
                    &tessera_core::rules::WindowRuleSet::default(),
                )
                .expect("windows")
                .into_iter()
                .find(|w| w.id == before.window_id.raw());
            match found {
                Some(w) if w.fullscreen == tessera_core::observed::Observed::Known(true) => {
                    break w;
                }
                _ => {
                    assert!(
                        Instant::now() < end,
                        "inspection never reported AXFullScreen true: {found:?}"
                    );
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        };
        assert_eq!(
            inspected.fullscreen,
            tessera_core::observed::Observed::Known(true),
            "the inspection fact follows AXFullScreen"
        );
        assert_ne!(
            inspected.placement,
            tessera_core::rules::WindowPlacementClass::Floating,
            "a fullscreen window is never floating"
        );
        std::thread::sleep(Duration::from_secs(2));
        if let Some(dir) = &capture_dir {
            capture(dir, displays.len());
        }

        let left = facet
            .set_fullscreen(before.window_id, false)
            .expect("leave");
        println!("leave: {left:?}");
        // The Space transition animates, so the immediate re-read can still say fullscreen.
        let outside = wait_for(&client, "AXFullScreen to read false", |w| !w.fullscreen);
        assert_ne!(
            outside.frame.width(),
            home.full_area.width(),
            "the display is given back"
        );
        println!("macos_fullscreen_live: ok");
    }

    /// One host per display, each in native full screen on the display it opened on; the session
    /// reports each window on the display of its Space. With `TESSERA_FULLSCREEN_HOLD_DIR` both
    /// stay in the mode after `ready` appears there, until `release` does, so a Tessera app can
    /// list them meanwhile.
    fn drive_two_displays(pids: [u32; 2]) {
        let client = Arc::new(SystemAxClient::new());
        assert!(client.is_process_trusted(), "needs Accessibility trust");
        let session = MacOsAxSession::new(Arc::clone(&client));
        let facet = session
            .window_fullscreen()
            .expect("a trusted session advertises real fullscreen");
        let displays = client.displays().expect("the displays read");
        assert!(
            displays.len() >= 2,
            "needs two displays: {}",
            displays.len()
        );
        let mut entered = Vec::new();
        for pid in pids {
            let before = wait_for_host(&client, pid, "the window to be listed", |_| true);
            println!("host {pid}: frame {:?}", before.frame);
            let home = displays
                .iter()
                .find(|d| contains(d.full_area, before.frame))
                .expect("the window sits on one display")
                .clone();
            // AppKit enables the attribute once the window is on screen and key.
            let end = Instant::now() + STEP;
            while !client
                .is_attribute_settable(before.window_id, AxAttribute::Fullscreen)
                .unwrap_or(false)
            {
                assert!(Instant::now() < end, "AXFullScreen never became settable");
                std::thread::sleep(Duration::from_millis(100));
            }
            let result = facet.set_fullscreen(before.window_id, true).expect("enter");
            println!("enter {pid} on {:?}: {result:?}", home.name);
            wait_for_host(&client, pid, "AXFullScreen to read true", |w| w.fullscreen);
            entered.push((pid, before.window_id, home));
        }
        assert_ne!(
            entered[0].2.output_id, entered[1].2.output_id,
            "one window per display"
        );
        // The Space transitions animate before the session reads the windows back.
        std::thread::sleep(Duration::from_secs(2));
        let snapshot = session.snapshot().expect("the session snapshot");
        for (_, id, home) in &entered {
            let reported = snapshot
                .windows
                .iter()
                .find(|w| w.window == *id)
                .map(|w| w.output);
            println!(
                "two_displays: window {id:?} output {reported:?}, display {:?} output {:?}",
                home.name, home.output_id
            );
            assert_eq!(reported, Some(Some(home.output_id)));
        }
        if let Some(hold) = std::env::var_os("TESSERA_FULLSCREEN_HOLD_DIR").map(PathBuf::from) {
            std::fs::write(hold.join("ready"), "").expect("the ready file");
            let end = Instant::now() + Duration::from_secs(600);
            while !hold.join("release").exists() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        for (pid, id, _) in &entered {
            let left = facet.set_fullscreen(*id, false).expect("leave");
            println!("leave {pid}: {left:?}");
            wait_for_host(&client, *pid, "AXFullScreen to read false", |w| {
                !w.fullscreen
            });
        }
        println!("macos_fullscreen_two_displays: ok");
    }

    /// Minimize, hide and pointer warp on the host window; every change is undone before the next.
    fn drive_window_ops() {
        let client = Arc::new(SystemAxClient::new());
        assert!(client.is_process_trusted(), "needs Accessibility trust");
        let session = MacOsAxSession::new(Arc::clone(&client));
        let before = wait_for(&client, "the window to be listed", |_| true);
        assert!(!before.minimized);

        client
            .set_minimized(before.window_id, true)
            .expect("minimize");
        wait_for(&client, "the window to read minimized", |w| w.minimized);
        client
            .set_minimized(before.window_id, false)
            .expect("restore");
        let restored = wait_for(&client, "the window to read restored", |w| !w.minimized);
        println!(
            "minimize: window {:?} minimized and restored",
            restored.window_id
        );

        // Hide the whole app (Cmd-H): the inventory folds a hidden app into `minimized`.
        // The host hides and shows itself when asked (Cmd-H is the app's own action).
        let visible = |on: bool| {
            let state = HOST_STATE.with_borrow(|s| s.clone()).expect("state dir");
            std::fs::write(state.join(if on { "unhide" } else { "hide" }), "").expect("request");
        };
        visible(false);
        wait_for(&client, "the app to read hidden", |w| w.minimized);
        visible(true);
        wait_for(&client, "the app to read visible again", |w| !w.minimized);
        println!("hide: app hidden and shown again");

        // Pointer warp into the window, then back where it was.
        use tessera_backend::facets::PointerPosition;
        let origin = session.pointer().expect("the pointer reads");
        let frame = restored.frame;
        let target = (
            frame.x() + i32::try_from(frame.width() / 2).unwrap_or(0),
            frame.y() + i32::try_from(frame.height() / 2).unwrap_or(0),
        );
        client.warp_pointer(target.0, target.1).expect("warp");
        let end = Instant::now() + STEP;
        let landed = loop {
            let now = session.pointer().expect("the pointer reads");
            if (now.x - target.0).abs() <= 2 && (now.y - target.1).abs() <= 2 {
                break now;
            }
            assert!(
                Instant::now() < end,
                "the pointer never reached {target:?}: {now:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        };
        assert!(contains(
            restored.frame,
            Rect::new(landed.x, landed.y, 1, 1).expect("a 1x1 rect")
        ));
        client.warp_pointer(origin.x, origin.y).expect("warp back");
        println!("pointer warp: landed {landed:?} inside {frame:?}; restored to {origin:?}");
        println!("macos_window_ops_live: ok");
    }

    /// A window of fixed width takes the whole height of a tile that is wider than the window.
    fn drive_fixed_width() {
        let client = Arc::new(SystemAxClient::new());
        assert!(client.is_process_trusted(), "needs Accessibility trust");
        let session = MacOsAxSession::new(Arc::clone(&client));
        let before = wait_for(&client, "the window to be listed", |_| true);
        let displays = client.displays().expect("the displays read");
        let work = displays
            .iter()
            .find(|d| contains(d.full_area, before.frame))
            .and_then(|d| d.work_area.clone().ok())
            .expect("the work area of the window");
        let (x, y, width) = (before.frame.x(), work.y(), before.frame.width());
        let tile = Rect::new(x, y, width + 200, work.height()).expect("a tile");
        let answer = session
            .geometry_request()
            .expect("a trusted session moves windows")
            .request(before.window_id, tile)
            .expect("the request");
        println!("fixed width: tile {tile:?}, answer {answer:?}");
        let filled = Rect::new(x, y, width, work.height()).expect("the filled frame");
        wait_for(&client, "the window to fill the height", |w| {
            w.frame == filled
        });
        println!("macos_fixed_width_live: ok");
    }

    fn contains(area: Rect, frame: Rect) -> bool {
        frame.x() >= area.x()
            && frame.y() >= area.y()
            && frame.x() + i32::try_from(frame.width()).unwrap_or(i32::MAX)
                <= area.x() + i32::try_from(area.width()).unwrap_or(i32::MAX)
            && frame.y() + i32::try_from(frame.height()).unwrap_or(i32::MAX)
                <= area.y() + i32::try_from(area.height()).unwrap_or(i32::MAX)
    }

    pub fn main() {
        if std::env::var_os("TESSERA_FULLSCREEN_LIVE").is_none() {
            println!(
                "macos_fullscreen_live: ignored (switches Spaces in the real session); set TESSERA_FULLSCREEN_LIVE=1"
            );
            tessera_backend_test_support::live_session::mark_unrun(
                "TESSERA_FULLSCREEN_LIVE is not set",
            );
            return;
        }
        if let Some(state) = std::env::var_os("TESSERA_FULLSCREEN_HOST") {
            host(&PathBuf::from(state));
            return;
        }
        let scenario = std::env::var("TESSERA_LIVE_SCENARIO").unwrap_or_default();
        if scenario == "two_displays" {
            let hosts = [open_host(0), open_host(1)];
            let outcome = std::panic::catch_unwind(|| {
                drive_two_displays([hosts[0].0, hosts[1].0]);
            });
            for (_, state) in &hosts {
                close_host(state);
            }
            if outcome.is_err() {
                std::process::exit(1);
            }
            return;
        }
        let display = std::env::var("TESSERA_FULLSCREEN_ON_DISPLAY")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let (pid, state) = open_host(display);
        HOST.store(pid, Ordering::SeqCst);
        HOST_STATE.with_borrow_mut(|s| *s = Some(state.clone()));
        let capture_dir = std::env::var_os("TESSERA_FULLSCREEN_CAPTURE_DIR").map(PathBuf::from);
        let outcome = std::panic::catch_unwind(|| match scenario.as_str() {
            "window_ops" => drive_window_ops(),
            "fixed_width" => drive_fixed_width(),
            _ => drive(capture_dir),
        });
        close_host(&state);
        if outcome.is_err() {
            std::process::exit(1);
        }
    }

    /// Opens a window host on display `display` and returns its pid and state directory.
    fn open_host(display: usize) -> (u32, PathBuf) {
        // A process LaunchServices did not start is not in `NSWorkspace`, so its window would
        // never be listed: the host is another instance of this bundle, opened with `open -n`.
        let bundle = std::env::current_exe()
            .expect("own path")
            .ancestors()
            .nth(3)
            .expect("inside Contents/MacOS")
            .to_path_buf();
        let state = std::env::temp_dir().join(format!(
            "tessera-fullscreen-host-{}-{display}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&state);
        std::fs::create_dir_all(&state).expect("the state directory");
        let opened = std::process::Command::new("open")
            .args(["-n", "--env", "TESSERA_FULLSCREEN_LIVE=1"])
            .args([
                "--env",
                &format!("TESSERA_FULLSCREEN_HOST={}", state.display()),
                "--env",
                &format!("TESSERA_FULLSCREEN_ON_DISPLAY={display}"),
            ])
            .args(
                std::env::var("TESSERA_LIVE_SCENARIO")
                    .map(|name| ["--env".to_owned(), format!("TESSERA_LIVE_SCENARIO={name}")])
                    .into_iter()
                    .flatten(),
            )
            .arg(&bundle)
            // The host instance runs this one case in its own process (the runner runs a single
            // selected case in place), so LaunchServices keeps owning it and no other live case starts.
            .args(["--args", "macos_fullscreen_live", "--exact"])
            .status()
            .expect("open runs");
        assert!(opened.success(), "the window host did not open");
        let end = Instant::now() + STEP;
        let pid = loop {
            if let Some(pid) = std::fs::read_to_string(state.join("pid"))
                .ok()
                .and_then(|text| text.trim().parse::<u32>().ok())
            {
                break pid;
            }
            assert!(
                Instant::now() < end,
                "the window host never reported its pid"
            );
            std::thread::sleep(Duration::from_millis(100));
        };
        (pid, state)
    }

    /// Asks the host of `state` to leave and waits until it has.
    fn close_host(state: &Path) {
        // The host leaves when the stop file appears.
        let _ = std::fs::write(state.join("stop"), "");
        let end = Instant::now() + STEP;
        while std::fs::read_to_string(state.join("pid")).is_ok() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = std::fs::remove_dir_all(state);
    }

    /// The host: one titled, fullscreen-capable window, until the stop file appears in `state`.
    fn host(state: &Path) {
        let mtm = MainThreadMarker::new().expect("runs on the main thread (harness = false)");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.finishLaunching();
        let screens = NSScreen::screens(mtm);
        let index: usize = std::env::var("TESSERA_FULLSCREEN_ON_DISPLAY")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let visible = screens
            .objectAtIndex(index.min(screens.count() - 1))
            .visibleFrame();
        let frame = NSRect::new(
            NSPoint::new(visible.origin.x + 120.0, visible.origin.y + 120.0),
            NSSize::new(640.0, 400.0),
        );
        // SAFETY: a fresh allocation on the main thread, with a valid frame, style and backing.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                frame,
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        window.setTitle(&NSString::from_str(TITLE));
        window.setCollectionBehavior(NSWindowCollectionBehavior::FullScreenPrimary);
        if std::env::var("TESSERA_LIVE_SCENARIO").as_deref() == Ok("fixed_width") {
            window.setContentMinSize(NSSize::new(frame.size.width, 200.0));
            window.setContentMaxSize(NSSize::new(frame.size.width, f64::from(f32::MAX)));
        }
        // A solid fill, so the window is unmistakable in a capture.
        window.setBackgroundColor(Some(&NSColor::systemBlueColor()));
        window.makeKeyAndOrderFront(None);
        // Ordering front constrains the frame to the main display; move it back onto its own.
        window.setFrameOrigin(frame.origin);
        #[allow(deprecated, reason = "NSApp.activate needs macOS 14")]
        app.activateIgnoringOtherApps(true);

        std::fs::write(state.join("pid"), std::process::id().to_string()).expect("the pid file");
        while !state.join("stop").exists() {
            for (file, hide) in [("hide", true), ("unhide", false)] {
                if std::fs::remove_file(state.join(file)).is_ok() {
                    if hide {
                        app.hide(None);
                    } else {
                        app.unhide(None);
                    }
                }
            }
            // Real AppKit events, so the window draws and the Space transition finishes.
            let until = NSDate::dateWithTimeIntervalSinceNow(0.1);
            // SAFETY: the default mode constant is immutable; the call runs on the main thread.
            let event = unsafe {
                app.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&until),
                    NSDefaultRunLoopMode,
                    true,
                )
            };
            if let Some(event) = event {
                app.sendEvent(&event);
            }
        }
        window.close();
        let _ = std::fs::remove_file(state.join("pid"));
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
