// SPDX-License-Identifier: GPL-3.0-or-later
//! Measurement probe (not a test): times each step between a window event and a confirmed frame.
//! Runs only in the signed Smoke bundle. `TESSERA_RECONCILE_PROBE=1` is the full run and needs
//! `TESSERA_DISPOSABLE_DESKTOP=1`; a value that is not named here starts nothing. Hosts are fixed-size
//! windows of a child instance of this bundle, so a running Tessera leaves them floating.
//! `TESSERA_RECONCILE_PROBE=read` opens no window and starts no host: the reads and the idle ticks.
//! `TESSERA_RECONCILE_PROBE=quiet` runs beside a person: its hosts are no regular apps, their
//! windows are transparent, open behind all others and take no clicks, and it reads and writes
//! no other window.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};
    use std::ptr::NonNull;
    use std::sync::Arc;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSColor, NSEventMask,
        NSScreen, NSWindow, NSWindowStyleMask, NSWorkspace,
    };
    use objc2_application_services::AXUIElement;
    use objc2_core_foundation::{
        CFArray, CFRetained, CFRunLoop, CFString, CFType, kCFRunLoopDefaultMode,
    };
    use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize, NSString};
    use tessera_backend::registry::{BackendEvent, SessionDriver};
    use tessera_backend::{OperationResult, Snapshot, WindowId, WindowInfo};
    use tessera_backend_macos::MacOsAxSession;
    use tessera_backend_macos::client::{AxClient, SystemAxClient};
    use tessera_core::geometry::Rect;

    use crate::probe_limits::{Quiet, TICK, quantile};

    const STEP: Duration = Duration::from_secs(20);
    /// The bundle the smoke runner builds: what every host, and nothing else, runs as.
    const BUNDLE: &str = "app.tesseratiling.Smoke";
    /// The hosts, with two windows each, that are open during a whole quiet run.
    const CROWD: usize = 8;
    /// The longest quiet run; a host ends after it too.
    const QUIET_LIMIT: Duration = Duration::from_secs(150);

    /// The window of a host that `snapshot`, just read by `session`, lists and `known` does not.
    /// A window the person at the machine opens meanwhile is never measured or moved.
    fn new_host_window<'a, C: AxClient>(
        session: &MacOsAxSession<C>,
        snapshot: &'a Snapshot,
        known: &HashSet<WindowId>,
    ) -> Option<&'a WindowInfo> {
        snapshot.windows.iter().find(|w| {
            !known.contains(&w.window)
                && session
                    .window_metadata(w.window, None)
                    .is_ok_and(|meta| meta.is_some_and(|meta| meta.class == BUNDLE))
        })
    }

    fn probe_mode() -> String {
        std::env::var("TESSERA_RECONCILE_PROBE").unwrap_or_default()
    }

    /// Whether a person works at this Mac meanwhile; see the head of this file.
    fn quiet_mode() -> bool {
        probe_mode() == "quiet"
    }

    /// The client of a measured session: in the quiet mode it reads the hosts alone.
    fn measured_client() -> SystemAxClient {
        let client = SystemAxClient::new();
        if quiet_mode() {
            client.with_only_app(BUNDLE)
        } else {
            client
        }
    }

    fn ms(since: Instant) -> f64 {
        since.elapsed().as_secs_f64() * 1000.0
    }

    fn wall_ns() -> u128 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    }

    /// Turns the main run loop: `NSWorkspace` learns of started applications only there.
    fn pump(long: Duration) {
        // SAFETY: reading an immutable CF constant.
        let mode = unsafe { kCFRunLoopDefaultMode };
        CFRunLoop::run_in_mode(mode, long.as_secs_f64(), false);
    }

    /// One tick and how long it held the calling thread.
    fn timed_tick<C: AxClient>(
        session: &MacOsAxSession<C>,
        ticks: &mut Vec<f64>,
    ) -> Option<tessera_backend::BackendTick> {
        let start = Instant::now();
        let tick = session.tick().ok();
        ticks.push(ms(start));
        tick
    }

    /// CPU time the calling thread has used, in ms: a slow step with little of it waited.
    fn cpu_ms() -> f64 {
        let mut spent = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `spent` outlives the call.
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut spent) };
        spent.tv_sec as f64 * 1e3 + spent.tv_nsec as f64 / 1e6
    }

    /// Whether a compiler or a linker runs: it takes the processors the times depend on.
    fn building() -> bool {
        std::process::Command::new("pgrep")
            .args(["-x", "rustc|clang|ld|swift-frontend"])
            .stdout(std::process::Stdio::null())
            .status()
            .expect("pgrep runs")
            .success()
    }

    fn load() -> f64 {
        let mut avg = [0f64; 1];
        // SAFETY: the buffer holds one entry.
        unsafe { libc::getloadavg(avg.as_mut_ptr(), 1) };
        avg[0]
    }

    fn stats(label: &str, values: Vec<f64>) {
        if values.is_empty() {
            println!("STAT {label} n=0");
            return;
        }
        let n = values.len();
        let pick = |part: f64| quantile(&values, part).expect("a value");
        println!(
            "STAT {label} n={n} min={:.1} median={:.1} p90={:.1} max={:.1} sum={:.1} load={:.1}",
            pick(0.0),
            pick(0.5),
            pick(0.9),
            pick(1.0),
            values.iter().sum::<f64>(),
            load()
        );
    }

    fn scan(client: &SystemAxClient) -> (f64, usize) {
        let start = Instant::now();
        let windows = client.windows().map_or(0, |w| w.len());
        (ms(start), windows)
    }

    /// One raw attribute read of `el`: the AX error code and the value.
    fn raw(el: &AXUIElement, name: &str) -> (i32, Option<CFRetained<CFType>>) {
        let name = CFString::from_str(name);
        let mut out: *const CFType = std::ptr::null();
        // SAFETY: `out` outlives the call.
        let code = unsafe { el.copy_attribute_value(&name, NonNull::from(&mut out)) };
        // SAFETY: "Copy" rule.
        let value = NonNull::new(out.cast_mut()).map(|ptr| unsafe { CFRetained::from_raw(ptr) });
        (code.0, value)
    }

    /// Phase A: what one full scan costs, app by app and window by window.
    fn phase_a(client: &SystemAxClient) {
        let mut totals = Vec::new();
        for i in 0..7 {
            let (took, windows) = scan(client);
            println!(
                "A1 scan i={i} ms={took:.1} windows={windows} load={:.1}",
                load()
            );
            totals.push(took);
            pump(Duration::from_millis(200));
        }
        stats("A1 full scan ms", totals);

        let (mut lists, mut offs, mut apps) = (Vec::new(), Vec::new(), 0);
        for app in NSWorkspace::sharedWorkspace()
            .runningApplications()
            .to_vec()
        {
            if app.activationPolicy() != NSApplicationActivationPolicy::Regular {
                continue;
            }
            apps += 1;
            let pid = app.processIdentifier();
            let name = app
                .bundleIdentifier()
                .map_or_else(|| format!("pid:{pid}"), |s| s.to_string());
            // SAFETY: a valid pid.
            let root = unsafe { AXUIElement::new_application(pid) };
            // SAFETY: a live token and a positive timeout.
            let _ = unsafe { root.set_messaging_timeout(1.0) };
            let start = Instant::now();
            let (code, list) = raw(&root, "AXWindows");
            let list_ms = ms(start);
            let count = list
                .and_then(|v| v.downcast::<CFArray>().ok())
                // SAFETY: AXWindows is an array of CFType.
                .map(|a| unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(a) })
                .map_or(0, |a| a.iter().count());
            let start = Instant::now();
            if code == 0 {
                for attr in ["AXMainWindow", "AXFocusedWindow", "AXChildren"] {
                    let _ = raw(&root, attr);
                }
            }
            let off_ms = ms(start);
            println!(
                "A2 app={name} list_ms={list_ms:.1} offlist_ms={off_ms:.1} code={code} windows={count}"
            );
            lists.push(list_ms);
            offs.push(off_ms);
        }
        println!("A2 regular_apps={apps}");
        stats("A2 AXWindows per app ms", lists);
        stats("A2 main+focused+children per app ms", offs);

        let mut reads = Vec::new();
        for window in client.windows().unwrap_or_default() {
            let start = Instant::now();
            let ok = client.window(window.window_id).is_ok();
            let took = ms(start);
            println!(
                "A3 window app={} ok={ok} snapshot_ms={took:.1}",
                window.app_id
            );
            reads.push(took);
        }
        stats("A3 one window snapshot ms", reads);
    }

    /// Phase I: what the ticks of an idle session hold the calling thread for, with the parts of
    /// a tick that publishes an inventory. Opens no window.
    fn phase_idle(long: Duration) {
        let client = Arc::new(SystemAxClient::new());
        let mut displays = Vec::new();
        for _ in 0..20 {
            let start = Instant::now();
            let _ = client.displays();
            displays.push(ms(start));
            pump(Duration::from_millis(50));
        }
        stats("I displays read ms", displays);
        let session = MacOsAxSession::new(Arc::clone(&client));
        let (mut quiet, mut publishing) = (Vec::new(), Vec::new());
        let begin = Instant::now();
        while begin.elapsed() < long {
            let mut took = Vec::new();
            let (at, cpu) = (begin.elapsed(), cpu_ms());
            let tick = timed_tick(&session, &mut took);
            if took[0] > TICK {
                println!(
                    "I slow tick at={:.3}s ms={:.1} cpu_ms={:.1} inventory={} events={:?} pointer={:?}",
                    at.as_secs_f64(),
                    took[0],
                    cpu_ms() - cpu,
                    tick.as_ref().is_some_and(|tick| tick.snapshot.is_some()),
                    tick.as_ref().map(|tick| tick.events.len()),
                    client.pointer_location()
                );
            }
            if tick.is_some_and(|tick| tick.snapshot.is_some()) {
                publishing.extend(took);
            } else {
                quiet.extend(took);
            }
            pump(Duration::from_millis(1));
        }
        let slow = |ticks: &[f64]| ticks.iter().filter(|took| **took > TICK).count();
        println!(
            "I ticks over 5 ms: {} of {} without an inventory, {} of {} with one",
            slow(&quiet),
            quiet.len(),
            slow(&publishing),
            publishing.len()
        );
        stats("I tick without an inventory ms", quiet);
        stats("I tick that publishes an inventory ms", publishing);
        // After the ticks: the first list of a process is the slow one, and a tick must not
        // find it already paid by the probe.
        let mut on_screen = Vec::new();
        for _ in 0..40 {
            let start = Instant::now();
            let _ = client.screen_windows();
            on_screen.push(ms(start));
            pump(Duration::from_millis(50));
        }
        stats("I on-screen window list ms", on_screen);

        // A due deadline asks for a fresh tick: how long until a tick carries an inventory.
        let mut fresh = Vec::new();
        for _ in 0..12 {
            let end = Instant::now() + Duration::from_millis(700);
            while Instant::now() < end {
                let _ = session.tick();
                pump(Duration::from_millis(1));
            }
            let start = Instant::now();
            let mut tick = session.tick_fresh().ok();
            while tick.is_none_or(|tick| tick.snapshot.is_none()) && start.elapsed() < STEP {
                pump(Duration::from_millis(1));
                tick = session.tick().ok();
            }
            fresh.push(ms(start));
        }
        stats("F fresh tick to inventory ms", fresh);
    }

    /// Phase B: what an app that does not answer costs a scan.
    fn phase_b() {
        let client = SystemAxClient::new();
        let mut base = Vec::new();
        for _ in 0..5 {
            base.push(scan(&client).0);
        }
        stats("B0 baseline scan ms", base);

        let (_, never) = open_host("never", 0);
        pump(Duration::from_secs(1));
        let mut fresh = Vec::new();
        for _ in 0..3 {
            fresh.push(scan(&SystemAxClient::new()).0);
        }
        stats(
            "B1 scan, fresh client, one app that never answers ms",
            fresh,
        );
        let client = SystemAxClient::new();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(17) {
            let at = start.elapsed().as_secs_f64();
            let (took, _) = scan(&client);
            println!(
                "B1 same client t={at:.1}s scan_ms={took:.1} load={:.1}",
                load()
            );
            pump(Duration::from_millis(500));
        }
        close_host(&never);

        let (_, hang) = open_host("hang", 2);
        pump(Duration::from_secs(1));
        let client = SystemAxClient::new();
        let mut listed = Vec::new();
        for _ in 0..3 {
            listed.push(scan(&client).0);
        }
        stats("B2 scan, host listed and answering ms", listed);
        std::fs::write(hang.join("hang"), "").expect("the hang file");
        pump(Duration::from_millis(400));
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(8) {
            let at = start.elapsed().as_secs_f64();
            let (took, _) = scan(&client);
            println!(
                "B2 listed app hung t={at:.1}s scan_ms={took:.1} load={:.1}",
                load()
            );
            pump(Duration::from_millis(500));
        }
        close_host(&hang);
    }

    /// Phase C: a window opens; when the event, the inventory and the confirmed frame arrive.
    /// The quiet mode writes no frame. Then phase D, `starts` times. Returns the times to the event
    /// and to the inventory of the windows, and to the inventory of the first windows.
    fn phase_c(label: &str, reps: usize, starts: usize) -> [Vec<f64>; 3] {
        let (_, state) = open_host("live", if quiet_mode() { 0 } else { 3 });
        pump(Duration::from_secs(1));
        let mut ticks = Vec::new();
        let session = MacOsAxSession::new(Arc::new(measured_client()));
        let geometry =
            (!quiet_mode()).then(|| session.geometry_request().expect("a trusted session"));
        let mut known: HashSet<WindowId> = HashSet::new();
        let quiet = |known: &mut HashSet<WindowId>, long: Duration| {
            let end = Instant::now() + long;
            while Instant::now() < end {
                if let Ok(tick) = session.tick()
                    && let Some(snapshot) = tick.snapshot
                {
                    known.extend(snapshot.windows.iter().map(|w| w.window));
                }
                pump(Duration::from_millis(1));
            }
        };
        quiet(&mut known, Duration::from_secs(2));
        let (mut to_event, mut to_snapshot, mut write_call, mut to_confirm) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for rep in 0..reps {
            quiet(&mut known, Duration::from_millis(700));
            std::fs::write(state.join(format!("open-{rep}")), "").expect("the open file");
            let end = Instant::now() + STEP;
            let (mut event_at, mut snapshot_at, mut fresh) = (None, None, None);
            while snapshot_at.is_none() && Instant::now() < end {
                let Some(tick) = timed_tick(&session, &mut ticks) else {
                    continue;
                };
                for event in &tick.events {
                    if let BackendEvent::WindowAppeared(id) = event
                        && !known.contains(id)
                        && event_at.is_none()
                    {
                        event_at = Some((Instant::now(), wall_ns()));
                    }
                }
                if let Some(snapshot) = tick.snapshot
                    && let Some(new) = new_host_window(&session, &snapshot, &known)
                {
                    snapshot_at = Some((Instant::now(), wall_ns()));
                    fresh = Some((new.window, new.frame));
                    known.extend(snapshot.windows.iter().map(|w| w.window));
                }
                pump(Duration::from_millis(1));
            }
            let opened: Option<u128> = std::fs::read_to_string(state.join(format!("opened-{rep}")))
                .ok()
                .and_then(|text| text.trim().parse().ok());
            let (Some(opened), Some((snap_instant, snap_wall)), Some((window, frame))) =
                (opened, snapshot_at, fresh)
            else {
                println!("C {label} rep={rep} no snapshot listed the window in {STEP:?}");
                continue;
            };
            let event_ms = event_at.map(|(_, wall)| (wall.saturating_sub(opened)) as f64 / 1e6);
            let snapshot_ms = snap_wall.saturating_sub(opened) as f64 / 1e6;
            let after_event = event_at
                .map(|(at, _)| snap_instant.saturating_duration_since(at).as_secs_f64() * 1000.0);
            to_event.extend(event_ms);
            to_snapshot.push(snapshot_ms);
            let Some(geometry) = &geometry else {
                println!(
                    "C {label} rep={rep} open_to_event_ms={event_ms:.1?} open_to_snapshot_ms={snapshot_ms:.1} event_to_snapshot_ms={after_event:.1?} load={:.1}",
                    load()
                );
                continue;
            };
            let target = Rect::new(
                frame.x() + 40,
                frame.y() + 40,
                frame.width(),
                frame.height(),
            )
            .expect("a frame");
            let start = Instant::now();
            let result = geometry.request(window, target);
            let call_ms = ms(start);
            let kind = match &result {
                Ok(OperationResult::Applied { .. }) => "applied",
                Ok(OperationResult::PendingConfirmation { .. }) => "pending",
                Ok(OperationResult::Partial { .. }) => "partial",
                Ok(OperationResult::Denied { .. }) => "denied",
                Ok(OperationResult::Unsupported { .. }) => "unsupported",
                Err(_) => "error",
            };
            let mut confirm_ms = (kind == "applied").then_some(call_ms);
            let end = Instant::now() + Duration::from_secs(3);
            while confirm_ms.is_none() && Instant::now() < end {
                if let Some(tick) = timed_tick(&session, &mut ticks) {
                    for event in &tick.events {
                        if let BackendEvent::GeometryReconciled(outcome) = event
                            && outcome.window == window
                        {
                            confirm_ms = Some(ms(start));
                        }
                    }
                }
                pump(Duration::from_millis(1));
            }
            println!(
                "C {label} rep={rep} open_to_event_ms={event_ms:.1?} open_to_snapshot_ms={snapshot_ms:.1} event_to_snapshot_ms={after_event:.1?} write_call_ms={call_ms:.1} result={kind} write_to_confirm_ms={confirm_ms:.1?} load={:.1}",
                load()
            );
            write_call.push(call_ms);
            to_confirm.extend(confirm_ms);
        }
        if quiet_mode() {
            assert_eq!(to_snapshot.len(), reps, "missing window snapshots");
            assert_eq!(to_event.len(), reps, "missing window events");
        }
        stats(&format!("C {label} open to event ms"), to_event.clone());
        stats(
            &format!("C {label} open to snapshot ms"),
            to_snapshot.clone(),
        );
        stats(&format!("C {label} frame write call ms"), write_call);
        stats(
            &format!("C {label} frame write to confirmation ms"),
            to_confirm,
        );
        let slow = ticks.iter().filter(|took| **took > TICK).count();
        println!("C {label} ticks over 5 ms: {slow} of {}", ticks.len());
        stats(&format!("C {label} one tick ms"), ticks);
        close_host(&state);

        // Phase D: an application starts; when its first window is listed.
        let (mut first_event, mut first_listed) = (Vec::new(), Vec::new());
        for rep in 0..starts {
            quiet(&mut known, Duration::from_millis(1500));
            let asked = wall_ns();
            let (_, state) = open_host_with(&mut || {
                if let Ok(tick) = session.tick()
                    && let Some(snapshot) = tick.snapshot
                    && new_host_window(&session, &snapshot, &known).is_some()
                {
                    return Some(wall_ns());
                }
                pump(Duration::from_millis(1));
                None
            });
            let shown: Option<u128> = std::fs::read_to_string(state.join("shown"))
                .ok()
                .and_then(|text| text.trim().parse().ok());
            // The window may be listed while `open_host_with` still waited for the pid file.
            let mut listed = LISTED.with(|l| l.take());
            let mut event = None;
            let end = Instant::now() + STEP;
            while listed.is_none() && Instant::now() < end {
                if let Ok(tick) = session.tick() {
                    if event.is_none()
                        && tick.events.iter().any(|e| {
                            matches!(e, BackendEvent::WindowAppeared(id) if !known.contains(id))
                        })
                    {
                        event = Some(wall_ns());
                    }
                    if let Some(snapshot) = tick.snapshot
                        && new_host_window(&session, &snapshot, &known).is_some()
                    {
                        listed = Some(wall_ns());
                    }
                }
                pump(Duration::from_millis(1));
            }
            let since =
                |at: Option<u128>, from: Option<u128>| Some((at? as f64 - from? as f64) / 1e6);
            println!(
                "D {label} rep={rep} ask_to_shown_ms={:.1?} shown_to_event_ms={:.1?} shown_to_snapshot_ms={:.1?} load={:.1}",
                since(shown, Some(asked)),
                since(event, shown),
                since(listed, shown),
                load()
            );
            first_event.extend(since(event, shown));
            first_listed.extend(since(listed, shown));
            quiet(&mut known, Duration::from_millis(300));
            close_host(&state);
        }
        if quiet_mode() {
            assert_eq!(first_listed.len(), starts, "missing first windows");
        }
        stats(
            &format!("D {label} first window shown to event ms"),
            first_event,
        );
        stats(
            &format!("D {label} first window shown to snapshot ms"),
            first_listed.clone(),
        );
        drop(session);
        [to_event, to_snapshot, first_listed]
    }

    thread_local! {
        static LISTED: std::cell::Cell<Option<u128>> = const { std::cell::Cell::new(None) };
    }

    /// `open_host("live", 1)` that runs `step` while it waits for the pid file and keeps the
    /// first instant `step` reported.
    fn open_host_with(step: &mut dyn FnMut() -> Option<u128>) -> (u32, PathBuf) {
        LISTED.with(|l| l.set(None));
        let state = launch("live", 1);
        let end = Instant::now() + STEP;
        loop {
            if let Some(at) = step()
                && LISTED.with(|l| l.get()).is_none()
            {
                LISTED.with(|l| l.set(Some(at)));
            }
            if let Some(pid) = std::fs::read_to_string(state.join("pid"))
                .ok()
                .and_then(|text| text.trim().parse::<u32>().ok())
            {
                return (pid, state);
            }
            assert!(Instant::now() < end, "the host never reported its pid");
        }
    }

    /// Phase H: what the ticks hold the calling thread for while the pointer rests on a window of
    /// a host, again and again at two points of it. Returns the time of each tick.
    fn phase_hover(rests: i32) -> Vec<f64> {
        let client = Arc::new(measured_client());
        let session = MacOsAxSession::new(Arc::clone(&client));
        let mut known = HashSet::new();
        let end = Instant::now() + Duration::from_secs(2);
        while Instant::now() < end {
            if let Ok(tick) = session.tick()
                && let Some(snapshot) = tick.snapshot
            {
                known.extend(snapshot.windows.iter().map(|w| w.window));
            }
            pump(Duration::from_millis(1));
        }
        assert!(known.len() >= 2 * CROWD, "the crowd is not listed");
        let (_, state) = open_host("live", 1);
        let number = std::fs::read_to_string(state.join("window"))
            .expect("the host window")
            .parse()
            .expect("a window number");
        let end = Instant::now() + STEP;
        let (window, frame) = loop {
            assert!(Instant::now() < end, "no snapshot listed the host window");
            if let Ok(tick) = session.tick()
                && let Some(snapshot) = tick.snapshot
                && let Some(new) = new_host_window(&session, &snapshot, &known)
            {
                break (new.window, new.frame);
            }
            pump(Duration::from_millis(1));
        };
        let middle = (
            frame.x() + frame.width() as i32 / 2,
            frame.y() + frame.height() as i32 / 2,
        );
        let (mut ticks, mut entered) = (Vec::new(), false);
        for rest in 0..rests {
            client.point_at_host(number, (middle.0 + rest % 2, middle.1));
            let end = Instant::now() + Duration::from_millis(500);
            while Instant::now() < end {
                if let Some(tick) = timed_tick(&session, &mut ticks) {
                    entered |= tick
                        .events
                        .iter()
                        .any(|e| matches!(e, BackendEvent::PointerEntered(id) if *id == window));
                }
                pump(Duration::from_millis(1));
            }
        }
        assert!(entered, "the pointer never entered the host window");
        let slow = ticks.iter().filter(|took| **took > TICK).count();
        println!(
            "H pointer at rest ticks over 5 ms: {slow} of {}",
            ticks.len()
        );
        stats("H pointer at rest one tick ms", ticks.clone());
        drop(session);
        close_host(&state);
        ticks
    }

    fn drive() {
        if probe_mode() == "1" {
            tessera_backend_test_support::live_session::needs_disposable_desktop(
                "macos_reconcile_probe",
            );
        }
        let mtm = MainThreadMarker::new().expect("the main thread (harness = false)");
        let client = SystemAxClient::new();
        if quiet_mode() && !client.is_process_trusted() {
            tessera_backend_test_support::live_session::exit_unrun(
                "macos_reconcile_probe",
                "Accessibility permission",
                "the permission is not granted; nothing was started",
            );
        }
        assert!(client.is_process_trusted(), "needs Accessibility trust");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        if quiet_mode() {
            assert!(
                app.activationPolicy() == NSApplicationActivationPolicy::Accessory
                    && !app.isActive()
            );
        }
        println!("PROBE start load={:.1}", load());
        if quiet_mode() {
            // The end of the driver ends every host.
            std::thread::spawn(|| {
                std::thread::sleep(QUIET_LIMIT);
                eprintln!("macos_reconcile_probe: over {QUIET_LIMIT:?}, ended");
                std::process::exit(1);
            });
            // Supply a repeatable inventory in place of the person’s applications.
            let crowd: Vec<PathBuf> = (0..CROWD).map(|_| open_host("live", 2).1).collect();
            let [_, windows, first_windows] = phase_c("quiet", 9, 5);
            let (_, never) = open_host("never", 0);
            pump(Duration::from_secs(1));
            let [events_beside_silence, windows_beside_silence, _] =
                phase_c("one app never answers", 9, 0);
            let ticks_under_pointer = phase_hover(20);
            close_host(&never);
            crowd.iter().for_each(|state| close_host(state));
            println!("PROBE end load={:.1}", load());
            let run = Quiet {
                windows,
                first_windows,
                windows_beside_silence,
                events_beside_silence,
                ticks_under_pointer,
            };
            assert!(run.broken().is_empty(), "{}", run.broken().join("\n"));
            println!("macos_reconcile_probe: ok");
            return;
        }
        phase_a(&client);
        if probe_mode() == "read" {
            phase_idle(Duration::from_secs(30));
            println!("macos_reconcile_probe: ok");
            return;
        }
        let _ = phase_c("quiet", 9, 5);
        phase_b();
        let (_, never) = open_host("never", 0);
        pump(Duration::from_secs(1));
        let _ = phase_c("one app never answers", 9, 5);
        close_host(&never);
        println!("PROBE end load={:.1}", load());
        println!("macos_reconcile_probe: ok");
    }

    pub fn main() {
        let known = ["1", "read", "quiet"];
        if tessera_backend_test_support::runner::scenario("TESSERA_RECONCILE_PROBE", &known)
            .is_none()
        {
            println!("macos_reconcile_probe: ignored; set TESSERA_RECONCILE_PROBE=1");
            tessera_backend_test_support::live_session::mark_unrun(
                "TESSERA_RECONCILE_PROBE is not set",
            );
            return;
        }
        if let Some(state) = std::env::var_os("TESSERA_PROBE_HOST") {
            host(&PathBuf::from(state));
            return;
        }
        if !quiet_mode() {
            tessera_backend_test_support::live_session::mark_unrun(
                "measurement, not a test assertion",
            );
        } else if building() {
            println!("macos_reconcile_probe: UNRUN: a build runs on this Mac");
            tessera_backend_test_support::live_session::mark_unrun("a build runs on this Mac");
            return;
        }
        drive();
    }

    /// Opens a host instance of this bundle and returns its pid and state directory.
    fn open_host(mode: &str, windows: usize) -> (u32, PathBuf) {
        let state = launch(mode, windows);
        let end = Instant::now() + STEP;
        let pid = loop {
            if let Some(pid) = std::fs::read_to_string(state.join("pid"))
                .ok()
                .and_then(|text| text.trim().parse::<u32>().ok())
            {
                break pid;
            }
            assert!(Instant::now() < end, "the host never reported its pid");
            pump(Duration::from_millis(20));
        };
        (pid, state)
    }

    /// Starts a host and returns its state directory at once.
    fn launch(mode: &str, windows: usize) -> PathBuf {
        let bundle = std::env::current_exe()
            .expect("own path")
            .ancestors()
            .nth(3)
            .expect("inside Contents/MacOS")
            .to_path_buf();
        let state = std::env::temp_dir().join(format!(
            "tessera-probe-host-{}-{}",
            std::process::id(),
            wall_ns()
        ));
        std::fs::create_dir_all(&state).expect("the state directory");
        let opened = std::process::Command::new("open")
            .args(["-n", "-g"])
            .args([
                "--env",
                &format!("TESSERA_RECONCILE_PROBE={}", probe_mode()),
                "--env",
                &format!("TESSERA_PROBE_HOST={}", state.display()),
                "--env",
                &format!("TESSERA_PROBE_DRIVER={}", std::process::id()),
                "--env",
                &format!("TESSERA_PROBE_MODE={mode}"),
                "--env",
                &format!("TESSERA_PROBE_WINDOWS={windows}"),
            ])
            .arg(&bundle)
            .args(["--args", "macos_reconcile_probe", "--exact"])
            .status()
            .expect("open runs");
        assert!(opened.success(), "the host did not open");
        state
    }

    fn close_host(state: &Path) {
        let _ = std::fs::write(state.join("stop"), "");
        let end = Instant::now() + STEP;
        while state.join("pid").exists() && Instant::now() < end {
            pump(Duration::from_millis(20));
        }
        if quiet_mode() {
            assert!(!state.join("pid").exists(), "host did not close");
        }
        let _ = std::fs::remove_dir_all(state);
    }

    fn open_window(mtm: MainThreadMarker, index: usize) -> Retained<NSWindow> {
        let visible = NSScreen::screens(mtm).objectAtIndex(0).visibleFrame();
        let step = 28.0 * (index % 12) as f64;
        let frame = NSRect::new(
            NSPoint::new(
                visible.origin.x + 80.0 + step,
                visible.origin.y + 80.0 + step,
            ),
            NSSize::new(320.0, 200.0),
        );
        // No `Resizable`: a fixed-size window, which a running Tessera does not tile.
        // SAFETY: a fresh allocation on the main thread, with a valid frame, style and backing.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                frame,
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the window is owned by this vector, not by AppKit's close.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(&format!(
            "tessera-reconcile-probe-{index}"
        )));
        window.setBackgroundColor(Some(&NSColor::systemGrayColor()));
        if quiet_mode() {
            window.setIgnoresMouseEvents(true);
            window.setAlphaValue(0.0);
            window.orderBack(None);
            assert!(window.ignoresMouseEvents() && window.alphaValue() == 0.0);
        } else {
            window.orderFront(None);
        }
        window
    }

    /// The host: `live` answers and opens a window per `open-<n>` file; `hang` stops turning its
    /// run loop when the `hang` file appears; `never` never turns it.
    fn host(state: &Path) {
        let mtm = MainThreadMarker::new().expect("the main thread (harness = false)");
        let mode = std::env::var("TESSERA_PROBE_MODE").unwrap_or_default();
        let count: usize = std::env::var("TESSERA_PROBE_WINDOWS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(1);
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(if quiet_mode() {
            NSApplicationActivationPolicy::Accessory
        } else {
            NSApplicationActivationPolicy::Regular
        });
        app.finishLaunching();
        if quiet_mode() {
            assert!(
                app.activationPolicy() == NSApplicationActivationPolicy::Accessory
                    && !app.isActive()
            );
        }
        let mut windows: Vec<Retained<NSWindow>> =
            (0..count).map(|index| open_window(mtm, index)).collect();
        let _ = std::fs::write(state.join("shown"), wall_ns().to_string());
        if quiet_mode()
            && let Some(window) = windows.first()
        {
            std::fs::write(state.join("window"), window.windowNumber().to_string())
                .expect("the window number");
        }
        std::fs::write(state.join("pid"), std::process::id().to_string()).expect("the pid file");
        let (mut hung, mut next) = (mode == "never", 0usize);
        // The runner removes the directory when it ends, also after a failure or a timeout, and a
        // killed runner ends no driver, so a host also looks for its driver: it never outlives
        // the probe.
        let driver: libc::pid_t = std::env::var("TESSERA_PROBE_DRIVER")
            .ok()
            .and_then(|pid| pid.parse().ok())
            .expect("the driver of the host");
        // SAFETY: signal 0 sends nothing; it only asks whether the process exists.
        let driven = || unsafe { libc::kill(driver, 0) } == 0;
        let started = Instant::now();
        while state.exists() && !state.join("stop").exists() && driven() {
            // The person comes first: a host that is in front, or late, closes its windows.
            if quiet_mode() && (app.isActive() || started.elapsed() > QUIET_LIMIT) {
                eprintln!("host: active={}, ended early", app.isActive());
                break;
            }
            if mode == "hang" && state.join("hang").exists() {
                hung = true;
            }
            if hung {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            if std::fs::remove_file(state.join(format!("open-{next}"))).is_ok() {
                windows.push(open_window(mtm, count + next));
                let _ = std::fs::write(state.join(format!("opened-{next}")), wall_ns().to_string());
                next += 1;
            }
            let until = NSDate::dateWithTimeIntervalSinceNow(0.004);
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
        for window in &windows {
            window.close();
        }
        let _ = std::fs::remove_file(state.join("pid"));
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
