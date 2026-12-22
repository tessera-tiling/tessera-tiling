// SPDX-License-Identifier: GPL-3.0-or-later
use crate::wiring::session_helpers::{IsolatedFactory, Script, scripted_session};
use crate::wiring::{Input, WorkspaceWarning};
use tessera_backend::{BackendEvent, FrameExtents, WindowInfo};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_i18n::{Localizer, shipped_locales};

/// Every message the permission lifecycle logs exists in every shipped catalog.
#[test]
fn permission_log_messages_exist_in_every_shipped_locale() {
    for id in [
        super::LOG_EVENTS_PERMISSION_REVOKED,
        super::LOG_EVENTS_PERMISSION_GRANTED,
        super::LOG_EVENTS_MOUSE_RESIZE_FAILED,
        super::LOG_EVENTS_POINTER_RESIZE_RECEIVED,
        super::LOG_EVENTS_POINTER_RESIZE_IGNORED,
        super::LOG_EVENTS_POINTER_RESIZE_APPLIED,
        super::LOG_EVENTS_POINTER_RESIZE_RATIO,
        super::LOG_EVENTS_POINTER_RESIZE_KEPT,
        super::LOG_EVENTS_SHORTCUT_REREGISTER_FAILED,
        crate::wiring::lifecycle::LOG_BACKEND_REOPEN_FAILED,
        crate::wiring::lifecycle::LOG_BACKEND_EXPERIMENTAL.as_str(),
    ] {
        for locale in shipped_locales() {
            let text = Localizer::with_locale(locale).text(id);
            assert!(
                !text.is_empty() && text != id,
                "{id} is missing in {locale}"
            );
        }
    }
}

static SCRIPT_EVENT: Script = Script::new();
static FACTORY_EVENT: IsolatedFactory = IsolatedFactory(Some(&SCRIPT_EVENT));

static SCRIPT_OBSERVE: Script = Script::new();
static FACTORY_OBSERVE: IsolatedFactory = IsolatedFactory(Some(&SCRIPT_OBSERVE));

fn window_info(win: WindowId, frame: Rect) -> WindowInfo {
    WindowInfo {
        window: win,
        frame,
        client: frame,
        extents: Some(FrameExtents::default()),
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: None,
    }
}

#[test]
fn window_disappeared_event_evicts_pending_geometry_operations() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("tessera.yml");
    std::fs::write(&config_path, "layouts: [tall]\n").unwrap();

    let win = WindowId::new(42);
    let frame = Rect::new(10, 10, 200, 200).unwrap();

    // The snapshot keeps the window visible to observation so that ONLY the
    // WindowDisappeared event can evict the pending geometry operation.
    *SCRIPT_EVENT.windows.lock().unwrap() = vec![window_info(win, frame)];
    SCRIPT_EVENT.events.lock().unwrap().clear();

    let mut session = scripted_session(config_path, &FACTORY_EVENT);
    // One initial tick to register the window in state.windows.
    session.handle(Input::Tick).result.unwrap();
    assert!(session.state().window(win).is_some());

    session.diagnostics.record_geometry_dispatched(win, frame);
    assert_eq!(session.diagnostics.pending_geometry_operations_count(), 1);

    // Push the event onto the fake queue and drive the tick.
    SCRIPT_EVENT
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(win));
    session.handle(Input::Tick).result.unwrap();
    assert_eq!(session.diagnostics.pending_geometry_operations_count(), 0);

    // Clean up static script state.
    SCRIPT_EVENT.windows.lock().unwrap().clear();
    SCRIPT_EVENT.events.lock().unwrap().clear();
}

#[test]
fn snapshot_omitting_window_evicts_pending_geometry_operations_via_observe() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("tessera.yml");
    std::fs::write(&config_path, "layouts: [tall]\n").unwrap();

    let win = WindowId::new(99);
    let frame = Rect::new(10, 10, 200, 200).unwrap();

    // Start with the window present in the snapshot.
    *SCRIPT_OBSERVE.windows.lock().unwrap() = vec![window_info(win, frame)];
    SCRIPT_OBSERVE.events.lock().unwrap().clear();

    let mut session = scripted_session(config_path, &FACTORY_OBSERVE);
    // Initial tick observes the window and seeds state.windows.
    session.handle(Input::Tick).result.unwrap();
    assert!(session.state().window(win).is_some());

    session.diagnostics.record_geometry_dispatched(win, frame);
    assert_eq!(session.diagnostics.pending_geometry_operations_count(), 1);

    // Now the backend delivers a tick whose snapshot OMITS the window,
    // without any WindowDisappeared event in the queue.
    SCRIPT_OBSERVE.windows.lock().unwrap().clear();
    SCRIPT_OBSERVE.events.lock().unwrap().clear();

    session.handle(Input::Tick).result.unwrap();
    // observe.rs:prune_gone_windows must evict the pending geometry operation.
    assert_eq!(session.diagnostics.pending_geometry_operations_count(), 0);
}

static SCRIPT_PRUNE: Script = Script::new();
static FACTORY_PRUNE: IsolatedFactory = IsolatedFactory(Some(&SCRIPT_PRUNE));

/// A window the snapshot stops listing is forgotten by every per-window
/// collection the session keeps; the window it still lists keeps its entries.
#[test]
fn snapshot_omitting_window_prunes_session_state_and_keeps_survivors() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("tessera.yml");
    std::fs::write(&config_path, "layouts: [tall]\n").unwrap();

    let (gone, kept) = (WindowId::new(1), WindowId::new(2));
    let frame = Rect::new(10, 10, 200, 200).unwrap();
    *SCRIPT_PRUNE.windows.lock().unwrap() =
        vec![window_info(gone, frame), window_info(kept, frame)];
    SCRIPT_PRUNE.events.lock().unwrap().clear();

    let mut session = scripted_session(config_path, &FACTORY_PRUNE);
    session.handle(Input::Tick).result.unwrap();
    for window in [gone, kept] {
        session.state.record_first_frame(window);
        session
            .state
            .window_mut(window)
            .unwrap()
            .model
            .set_user_float(true);
        session
            .diagnostics
            .record_geometry_dispatched(window, frame);
        session
            .diagnostics
            .add_assignment_warnings(vec![WorkspaceWarning::AssignmentOutOfRange {
                window,
                index: 9,
            }]);
        assert!(session.overflow.schedule(window));
    }
    let mut seeded: Vec<_> = session
        .state
        .windows
        .values()
        .filter_map(|w| w.model.initial.map(|_| w.id()))
        .collect();
    seeded.sort_by_key(|window| window.raw());
    assert_eq!(seeded, [gone, kept]);

    *SCRIPT_PRUNE.windows.lock().unwrap() = vec![window_info(kept, frame)];
    session.handle(Input::Tick).result.unwrap();

    assert_eq!(
        session
            .state
            .windows
            .values()
            .filter_map(|w| w.model.initial.map(|_| w.id()))
            .collect::<Vec<_>>(),
        [kept]
    );
    assert_eq!(
        session
            .state
            .windows
            .values()
            .filter_map(|w| w.model.user_float().map(|_| w.id()))
            .collect::<Vec<_>>(),
        [kept]
    );
    assert_eq!(session.diagnostics.pending_geometry_operations_count(), 1);
    assert_eq!(
        session.diagnostics.assignment_warnings(),
        [WorkspaceWarning::AssignmentOutOfRange {
            window: kept,
            index: 9
        }]
    );
    assert!(session.overflow.schedule(gone), "gone window kept pending");
    assert!(!session.overflow.schedule(kept), "survivor lost pending");

    SCRIPT_PRUNE.windows.lock().unwrap().clear();
}
