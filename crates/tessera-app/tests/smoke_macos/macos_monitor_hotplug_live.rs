// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS: a monitor connected or disconnected while the Preferences window is open changes what
//! the Areas page offers (the monitor cards, the move to another monitor) and marks the window
//! stale, so the poll loop rebuilds it in place: no restart of the window.
//!
//! The first test drives the session from a scripted display list. The second one
//! (`TESSERA_DISPLAY_LIVE=1`, `TESSERA_VDISPLAY_BIN=<helper>`) does the same on the real
//! displays of this Mac: the helper creates one virtual display for a few seconds, which the
//! session reads through CoreGraphics like any hot-plugged monitor.

#![allow(unused_imports)]

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tessera_app::wiring::{App, Input, preferences_model};
use tessera_backend::facets::OutputId;
use tessera_backend::{BackendRegistry, WindowId};
use tessera_backend_macos::MacOsAxFactory;
use tessera_backend_macos::client::{
    AxAttribute, AxClient, AxDisplaySnapshot, AxNotification, AxWindowKind, AxWindowSnapshot,
    SystemAxClient,
};
use tessera_backend_macos::mock::MockAxClient;
use tessera_backend_test_support::own_windows::OwnWindows;
use tessera_core::geometry::{RationalScale, Rect, Rotation};

fn session_on<C: AxClient + 'static>(client: Arc<C>) -> (App, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: false\n").expect("config");
    // The registry holds its factory for the life of the process: a test leaks the one it builds.
    let factory: &'static _ = Box::leak(Box::new(MacOsAxFactory::new(client)));
    let registry = BackendRegistry::new().register(factory);
    let (session, _) = App::load_with_registry(path, "en", &registry).expect("session");
    (session, dir)
}

/// The monitors the Areas page offers as the destination of a window, as the page reads them.
fn offered(session: &App) -> usize {
    preferences_model(session).monitor_move_targets.len()
}

/// Ticks until the session asks for a rebuild of the open Preferences window because the
/// monitors changed, or `limit` passes.
fn tick_until_monitors_change(session: &mut App, limit: Duration) -> bool {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        assert!(session.handle(Input::Tick).result.is_ok());
        if session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Outputs)
        {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// The displays of this Mac and none of its windows: this client reads no window and refuses every
/// write, so the session of the test cannot move a window of the person.
fn displays_only() -> Arc<SystemAxClient> {
    Arc::new(SystemAxClient::new().with_only_app("app.tesseratiling.no-such-app"))
}

/// Runs the helper that holds one virtual display for `seconds`, or until the value is dropped, also
/// by a failed test.
fn virtual_display(width: u32, height: u32, seconds: u32) -> OwnWindows {
    let helper = std::env::var_os("TESSERA_VDISPLAY_BIN").expect("TESSERA_VDISPLAY_BIN");
    let mut display = OwnWindows::default();
    display.start(
        std::process::Command::new(helper)
            .args([width.to_string(), height.to_string(), seconds.to_string()])
            .stdout(std::process::Stdio::null()),
    );
    display
}

fn skip_unrun(reason: &str) {
    tessera_ui_test_support::test_support::test_env::skip("macos_monitor_hotplug", reason);
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_a_real_display_plugged_and_unplugged_changes_what_the_areas_page_offers() {
    if std::env::var_os("TESSERA_DISPLAY_LIVE").is_none() {
        skip_unrun("needs the real displays; set TESSERA_DISPLAY_LIVE=1 and TESSERA_VDISPLAY_BIN");
        return;
    }
    if !SystemAxClient::new().is_process_trusted() {
        skip_unrun("this process has no Accessibility trust");
        return;
    }
    let (mut session, _dir) = session_on(displays_only());
    assert!(session.handle(Input::Tick).result.is_ok());
    session.take_preferences_changes();
    let before = offered(&session);
    println!("live: displays before = {before}");

    let display = virtual_display(1080, 1920, 14);
    assert!(
        tick_until_monitors_change(&mut session, Duration::from_secs(10)),
        "the real display plug asks for a rebuild"
    );
    let during = offered(&session);
    println!("live: displays during = {during} (portrait 1080x1920 added)");
    assert_eq!(during, before + 1);
    drop(display);
    assert!(
        tick_until_monitors_change(&mut session, Duration::from_secs(10)),
        "the real display unplug asks for a rebuild"
    );
    let after = offered(&session);
    println!("live: displays after = {after}");
    assert_eq!(after, before);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_two_virtual_displays_are_both_offered_as_move_destinations() {
    if std::env::var_os("TESSERA_DISPLAY_LIVE").is_none() {
        skip_unrun("needs the real displays; set TESSERA_DISPLAY_LIVE=1 and TESSERA_VDISPLAY_BIN");
        return;
    }
    if !SystemAxClient::new().is_process_trusted() {
        skip_unrun("this process has no Accessibility trust");
        return;
    }
    let (mut session, _dir) = session_on(displays_only());
    assert!(session.handle(Input::Tick).result.is_ok());
    session.take_preferences_changes();
    let before = offered(&session);

    let landscape = virtual_display(1920, 1080, 20);
    let portrait = virtual_display(1080, 1920, 20);
    let deadline = Instant::now() + Duration::from_secs(15);
    while offered(&session) < before + 2 && Instant::now() < deadline {
        tick_until_monitors_change(&mut session, Duration::from_secs(2));
    }
    let during = offered(&session);
    println!("live: displays before = {before}, with two virtual displays = {during}");
    drop((landscape, portrait));
    assert_eq!(
        during,
        before + 2,
        "every real display is a move destination"
    );
}

/// 1.1: the window-move effect the Areas "Move to monitor" action ends in, on a real window and
/// the second real (virtual) display: the AX position set lands the window on that display.
/// The action itself cannot run here: AppKit display reads (`NSScreen`) answer `OffMainThread`
/// on a test thread, so the session sees no work areas (`Err(OffMainThread)`).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_a_real_window_lands_on_the_second_virtual_display() {
    if std::env::var_os("TESSERA_DISPLAY_LIVE").is_none() {
        skip_unrun("set TESSERA_DISPLAY_LIVE=1 and TESSERA_VDISPLAY_BIN");
        return;
    }
    let client = SystemAxClient::new();
    if !client.is_process_trusted() {
        skip_unrun("this process has no Accessibility trust");
        return;
    }
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        skip_unrun(
            "a new display can move the windows of a person; set TESSERA_DISPOSABLE_DESKTOP=1",
        );
        return;
    }
    let known: Vec<_> = client
        .displays()
        .expect("displays")
        .into_iter()
        .map(|d| d.output_id)
        .collect();
    let display = virtual_display(1920, 1080, 40);
    let mut windows = OwnWindows::default();
    let own = windows.open(&["tessera-live-hotplug"]);
    let other = windows.open(&["tessera-live-hotplug-beside"]);
    std::thread::sleep(Duration::from_secs(6));
    let beside = || {
        client
            .windows()
            .expect("windows")
            .into_iter()
            .find(|w| w.pid == Some(other))
            .map(|w| (w.frame, w.title))
            .expect("the window of the other program is open")
    };
    let untouched = beside();
    let area = client
        .displays()
        .expect("displays")
        .into_iter()
        .find(|d| !known.contains(&d.output_id))
        .expect("the virtual display is attached")
        .full_area;
    let window = client
        .windows()
        .expect("windows")
        .into_iter()
        .find(|w| w.pid == Some(own))
        .expect("the window of this test is open");
    println!(
        "live: window before {:?}, target display {:?}",
        window.frame, area
    );
    let result = client.set_position(window.window_id, area.x() + 40, area.y() + 40);
    std::thread::sleep(Duration::from_secs(1));
    let after = client.window(window.window_id).expect("window after");
    println!("live: window after {:?}", after.frame);
    assert_eq!(beside(), untouched, "the window of another program changed");
    drop(windows);
    drop(display);
    assert!(result.is_ok(), "{result:?}");
    assert!(
        (area.x()..area.x() + area.width() as i32).contains(&after.frame.x())
            && (area.y()..area.y() + area.height() as i32).contains(&after.frame.y()),
        "the window is on the virtual display"
    );
}
