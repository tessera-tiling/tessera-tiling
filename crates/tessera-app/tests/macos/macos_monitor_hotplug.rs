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
use tessera_core::geometry::{RationalScale, Rect, Rotation};

#[path = "macos_windows_return.rs"]
mod macos_windows_return;

fn display(key: &str, x: i32, width: u32, height: u32) -> AxDisplaySnapshot {
    let area = Rect::new(x, 0, width, height).expect("rect");
    AxDisplaySnapshot {
        size_mm: (0, 0),
        output_id: OutputId::from_stable_key(key),
        name: key.to_owned(),
        full_area: area,
        work_area: Ok(area),
        primary: x == 0,
        scale: Ok(RationalScale::ONE),
        builtin: false,
        rotation: Ok(Rotation::Normal),
        edid_numbers: tessera_backend::Redacted::default(),
        uuid: Some(key.to_owned()),
    }
}

fn window(id: u64) -> AxWindowSnapshot {
    AxWindowSnapshot {
        window_id: WindowId::new(id),
        pid: Some(100 + u32::try_from(id).expect("small id")),
        app_id: format!("com.example.app{id}"),
        executable: format!("app{id}"),
        app_name: format!("App {id}"),
        title: format!("window {id}"),
        frame: Rect::new(0, 30, 900, 700).expect("rect"),
        focused: true,
        focused_in_app: true,
        minimized: false,
        off_space: false,
        fullscreen: false,
        kind: AxWindowKind::Standard,
        modal: false,
        resizable: true,
        movable: true,
        settable_attributes: HashSet::from([AxAttribute::Position, AxAttribute::Size]),
    }
}

fn session_on<C: AxClient + 'static>(client: Arc<C>) -> (App, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").expect("config");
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

/// Sleeps until the backend wakes the loop (the inventory worker published a read) or `deadline`.
fn wait_wake(session: &App, deadline: Instant) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let left = deadline.saturating_duration_since(Instant::now());
    assert!(!left.is_zero(), "no change reported");
    let fd = session
        .wake_fd()
        .expect("an observed session has a wake descriptor");
    let timeout = Timespec::try_from(left).expect("timeout");
    let _ = poll(&mut [PollFd::new(&fd, PollFlags::IN)], Some(&timeout));
}

/// Ticks until the session asks for a rebuild of the open Preferences window because the
/// monitors changed, waiting on the backend's wake descriptor between ticks; `false` when
/// `limit` passes first.
fn tick_until_monitors_change(session: &mut App, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        assert!(session.handle(Input::Tick).result.is_ok());
        if session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Outputs)
        {
            return true;
        }
        wait_wake(session, deadline);
    }
    false
}

#[test]
fn a_monitor_plugged_or_unplugged_changes_what_the_areas_page_offers_without_a_restart() {
    let client = MockAxClient::observable();
    client.set_displays(vec![display("one", 0, 1920, 1080)]);
    client.add_window(window(1));
    let client = Arc::new(client);
    let (mut session, _dir) = session_on(Arc::clone(&client));

    assert!(session.handle(Input::Tick).result.is_ok());
    session.take_preferences_changes();
    assert_eq!(offered(&session), 1, "one monitor: one destination");

    client.set_displays(vec![
        display("one", 0, 1920, 1080),
        display("two", 1920, 1080, 1920),
    ]);
    client.emit(AxNotification::DisplaysReconfigured);
    assert!(
        tick_until_monitors_change(&mut session, Duration::from_secs(5)),
        "the plug asks for a rebuild"
    );
    assert_eq!(
        offered(&session),
        2,
        "two monitors: the monitor to move to appears"
    );
    assert!(
        !session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Outputs),
        "asked once per change"
    );

    client.set_displays(vec![display("one", 0, 1920, 1080)]);
    client.emit(AxNotification::DisplaysReconfigured);
    assert!(
        tick_until_monitors_change(&mut session, Duration::from_secs(5)),
        "the unplug asks for a rebuild"
    );
    assert_eq!(offered(&session), 1, "one monitor: it is gone");

    client.set_displays(vec![
        display("one", 0, 1920, 1080),
        display("two", 1920, 1080, 1920),
    ]);
    client.emit(AxNotification::DisplaysReconfigured);
    assert!(
        tick_until_monitors_change(&mut session, Duration::from_secs(5)),
        "the reconnect asks for a rebuild"
    );
    assert_eq!(offered(&session), 2, "reconnected: it returns");
}

/// A portrait display's layout suggestion names it by its display name in the Preferences rows
/// and the HUD hint. Without EDID numbers its display UUID is the key Apply and Dismiss act on.
#[test]
fn a_layout_suggestion_names_the_display_and_keys_it_by_its_uuid() {
    let client = MockAxClient::observable();
    client.set_displays(vec![AxDisplaySnapshot {
        name: "LG HDR 4K".to_owned(),
        ..display("37D8832A-2D66-02CA-B9F7-8F30A301B230", 0, 1080, 1920)
    }]);
    client.add_window(window(1));
    let (mut session, _dir) = session_on(Arc::new(client));

    let rows = preferences_model(&session).layout_suggestions;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].name, "LG HDR 4K");
    assert_eq!(rows[0].output, "port-37d8832a-2d66-02ca-b9f7-8f30a301b230");
    assert!(
        rows[0].layout.is_some(),
        "a portrait display has a suggestion"
    );
    let hints: Vec<String> = session
        .drain_feedback()
        .into_iter()
        .map(|notice| notice.text)
        .collect();
    assert!(
        hints.iter().any(|hint| hint.contains("LG HDR 4K")),
        "{hints:?}"
    );
    assert!(
        hints
            .iter()
            .all(|hint| !hint.to_lowercase().contains("37d8832a")),
        "{hints:?}"
    );
}
