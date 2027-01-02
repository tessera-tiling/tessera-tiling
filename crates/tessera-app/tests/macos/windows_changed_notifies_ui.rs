// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS: a window that opens or closes by itself marks the open preferences window stale, so
//! the poll loop rebuilds the "Areas and windows" page without a command from the UI.

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use tessera_app::wiring::{App, Input};
use tessera_backend::facets::OutputId;
use tessera_backend::{BackendRegistry, WindowId};
use tessera_backend_macos::MacOsAxFactory;
use tessera_backend_macos::client::{
    AxAttribute, AxDisplaySnapshot, AxNotification, AxWindowKind, AxWindowSnapshot,
};
use tessera_backend_macos::mock::MockAxClient;
use tessera_core::geometry::{RationalScale, Rect, Rotation};

fn window(id: u64, x: i32) -> AxWindowSnapshot {
    AxWindowSnapshot {
        window_id: WindowId::new(id),
        pid: Some(100 + u32::try_from(id).expect("small id")),
        app_id: format!("com.example.app{id}"),
        executable: format!("app{id}"),
        app_name: format!("App {id}"),
        title: format!("window {id}"),
        frame: Rect::new(x, 30, 900, 700).expect("rect"),
        focused: id == 1,
        focused_in_app: id == 1,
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

static FACTORY: LazyLock<MacOsAxFactory<MockAxClient>> = LazyLock::new(|| {
    let client = MockAxClient::observable();
    let area = Rect::new(0, 0, 1920, 1080).expect("rect");
    client.set_displays(vec![AxDisplaySnapshot {
        size_mm: (0, 0),
        output_id: OutputId::from_stable_key("one"),
        name: "one".to_owned(),
        full_area: area,
        work_area: Ok(area),
        primary: true,
        scale: Ok(RationalScale::ONE),
        builtin: false,
        rotation: Ok(Rotation::Normal),
        edid_numbers: tessera_backend::Redacted::default(),
        uuid: Some("one".to_owned()),
    }]);
    client.add_window(window(1, 0));
    MacOsAxFactory::new(Arc::new(client))
});

/// Sleeps until the backend wakes the loop (the worker published a read) or `deadline`.
fn wait_wake(session: &App, deadline: std::time::Instant) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let left = deadline.saturating_duration_since(std::time::Instant::now());
    assert!(!left.is_zero(), "no change reported");
    let fd = session
        .wake_fd()
        .expect("an observed session has a wake descriptor");
    let timeout = Timespec::try_from(left).expect("timeout");
    let _ = poll(&mut [PollFd::new(&fd, PollFlags::IN)], Some(&timeout));
}

/// Ticks until the Preferences window is told the windows changed (an observed session
/// publishes its inventory from a worker, so the tick that reports it is not fixed).
fn tick_until_changed(session: &mut App) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        assert!(session.handle(Input::Tick).result.is_ok());
        if session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Windows)
        {
            return true;
        }
        wait_wake(session, deadline);
    }
}

#[test]
fn a_window_that_opens_or_closes_by_itself_marks_the_preferences_window_stale() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").expect("config");
    let client = FACTORY.client().clone();
    let registry = BackendRegistry::new().register(&*FACTORY);
    let (mut session, _) = App::load_with_registry(path, "en", &registry).expect("session");

    assert!(session.handle(Input::Tick).result.is_ok());
    session.take_preferences_changes();
    assert!(session.handle(Input::Tick).result.is_ok());
    assert!(
        !session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Windows),
        "an unchanged set of windows asks for nothing"
    );

    client.add_window(window(2, 900));
    client.emit(AxNotification::WindowCreated(WindowId::new(2)));
    assert!(tick_until_changed(&mut session), "a window opened");
    assert!(
        !session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Windows),
        "asked once per change"
    );

    client.remove_window(WindowId::new(2));
    client.emit(AxNotification::WindowDestroyed(WindowId::new(2)));
    assert!(tick_until_changed(&mut session), "a window closed");
}
