// SPDX-License-Identifier: GPL-3.0-or-later
use super::common::*;
use super::monitor;
use std::time::Duration;
use tessera_backend::{BackendEvent, Snapshot, WindowId};
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;
use tessera_core::observed::{Observed, Unobserved};

fn report(f: &mut Fixture, s: Snapshot) {
    *f.shared.inventory.lock().unwrap() = Some(s);
    f.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    f.session.handle(Input::Tick).result.unwrap();
}
fn displaced() -> Snapshot {
    let mut s = snapshot();
    s.windows[2].output = Some(SCREEN_A);
    s.windows[2].frame = rect(15, 15, 300, 300);
    s.windows[2].client = s.windows[2].frame;
    s
}
fn away() -> Snapshot {
    let mut s = displaced();
    s.outputs.pop();
    s
}
fn desk(config: &str) -> (Fixture, ManualClock) {
    let mut f = fixture_with(config, Some(snapshot()));
    let clock = f.manual_clock();
    report(&mut f, snapshot());
    clock.advance(Duration::from_secs(2));
    report(&mut f, snapshot());
    f.shared.take();
    (f, clock)
}
#[test]
fn flicker_waits_from_last_change_and_restores_even_when_every_monitor_slept() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    let mut empty = away();
    empty.outputs.clear();
    for s in [away(), empty, displaced()] {
        report(&mut f, s);
        clock.advance(Duration::from_millis(250));
        assert!(requested_frames(&f.shared.take()).is_empty());
    }
    clock.advance(Duration::from_millis(1749));
    f.session.handle(Input::Tick).result.unwrap();
    assert!(requested_frames(&f.shared.take()).is_empty());
    clock.advance(Duration::from_millis(1));
    f.session.handle(Input::Tick).result.unwrap();
    let sent = f.shared.take();
    assert!(
        requested_frames(&sent)
            .iter()
            .any(|&(id, x, ..)| id == 3 && x >= 1000),
        "{sent:?}"
    );
}
#[test]
fn a_command_ends_the_wait_before_it_changes_the_layout() {
    let (mut f, _) = desk("layouts: [tall, wide]\n");
    report(&mut f, away());
    report(&mut f, displaced());
    f.session
        .handle(Input::Command(Command::SelectLayout(
            tessera_core::layout::LayoutId::Wide,
        )))
        .result
        .unwrap();
    assert_eq!(
        f.session.state().window(WindowId::new(3)).unwrap().output(),
        output_id(&f.session, "B")
    );
}
#[test]
fn switch_off_keeps_immediate_layout() {
    let (mut f, _) = desk("return-windows-with-monitor: false\n");
    report(&mut f, away());
    assert!(!requested_frames(&f.shared.take()).is_empty());
}
#[test]
fn a_hidden_desktop_keeps_its_places() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    let mut hidden = snapshot();
    hidden.windows.pop();
    hidden.elsewhere = tessera_core::observed::Observed::Known(vec![WindowId::new(3)]);
    report(&mut f, hidden.clone());
    clock.advance(Duration::from_secs(3));
    report(&mut f, hidden.clone());
    let mut laptop = hidden.clone();
    laptop.outputs.pop();
    report(&mut f, laptop);
    report(&mut f, hidden.clone());
    clock.advance(Duration::from_secs(2));
    report(&mut f, hidden);
    report(&mut f, displaced());
    assert_eq!(
        f.session.state().window(WindowId::new(3)).unwrap().output(),
        output_id(&f.session, "B")
    );
}

#[test]
fn monitor_arrangements_restart_on_laptop_claims_by_class_and_last_frame() {
    restart(None);
    restart(Some(tessera_core::observed::Observed::Known(vec![
        WindowId::new(3),
    ])));
    restart(Some(tessera_core::observed::Observed::Unknown(
        tessera_core::observed::Unobserved::Unread,
    )));
}

fn restart(hidden: Option<tessera_core::observed::Observed<Vec<WindowId>>>) {
    let (mut f, clock) = desk("layouts: [tall]\n");
    for w in snapshot().windows {
        f.shared
            .metadata
            .lock()
            .unwrap()
            .insert(w.window, app_metadata("editor", "Editor", "private title"));
    }
    report(&mut f, away());
    clock.advance(Duration::from_secs(2));
    report(&mut f, away());
    report(&mut f, away());
    clock.advance(Duration::from_secs(2));
    report(&mut f, away());
    let path = f.config.with_file_name("monitor-arrangements.json");
    assert!(
        !std::fs::read_to_string(&path)
            .unwrap()
            .contains("private title")
    );
    let mut first = away();
    if let Some(elsewhere) = hidden {
        first.windows.pop();
        first.elsewhere = elsewhere;
    }
    *f.shared.inventory.lock().unwrap() = Some(first.clone());
    f.session = reopen(&f.config, &f.shared);
    let clock = f.manual_clock();
    report(&mut f, first);
    assert!(
        f.session
            .state()
            .window(WindowId::new(3))
            .is_none_or(|w| w.output() == output_id(&f.session, "A"))
    );
    report(&mut f, away());
    assert_eq!(
        f.session.state().window(WindowId::new(3)).unwrap().output(),
        output_id(&f.session, "A")
    );
    report(&mut f, displaced());
    clock.advance(Duration::from_secs(2));
    report(&mut f, displaced());
    assert_eq!(
        f.session.state().window(WindowId::new(3)).unwrap().output(),
        output_id(&f.session, "B")
    );
    std::fs::write(&f.config, "return-windows-with-monitor: false\n").unwrap();
    f.session.handle(Input::Reload).result.unwrap();
    assert!(!path.exists());
}

/// The notice says that no window was moved, and the file can turn the return off.
#[test]
fn a_monitor_that_returns_while_the_file_is_broken_moves_and_records_nothing() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    // The next run knows a window by its application and its place.
    for id in 1..=3 {
        let metadata = app_metadata("app", "App", "private");
        let mut all = f.shared.metadata.lock().unwrap();
        all.insert(WindowId::new(id), metadata);
    }
    report(&mut f, snapshot());
    let path = f.config.with_file_name("monitor-arrangements.json");
    let text = std::fs::read_to_string(&f.config).unwrap();
    f.session.handle(Input::Shutdown).result.unwrap();
    let recorded = std::fs::read(&path).unwrap();
    std::fs::write(&f.config, "layouts: ]\n").unwrap();
    *f.shared.inventory.lock().unwrap() = Some(snapshot());
    f.session = reopen(&f.config, &f.shared);
    f.session.set_clock(Box::new(clock.clone()));
    f.session.handle(Input::Start).result.unwrap();
    f.shared.take();
    for s in [snapshot(), away(), displaced(), displaced(), displaced()] {
        report(&mut f, s);
        clock.advance(Duration::from_secs(2));
        f.session.handle(Input::Tick).result.unwrap();
    }
    let sent = f.shared.take();
    assert!(requested_frames(&sent).is_empty(), "{sent:?}");
    assert_eq!(std::fs::read(&path).unwrap(), recorded);
    f.session.handle(Input::Shutdown).result.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), recorded, "after the quit");

    *f.shared.inventory.lock().unwrap() = Some(snapshot());
    f.session = reopen(&f.config, &f.shared);
    f.session.set_clock(Box::new(clock.clone()));
    f.session.handle(Input::Start).result.unwrap();
    std::fs::write(&f.config, text).unwrap();
    f.session.handle(Input::Reload).result.unwrap();
    report(&mut f, away());
    report(&mut f, displaced());
    clock.advance(Duration::from_secs(2));
    f.session.handle(Input::Tick).result.unwrap();
    assert!(returned(&f), "the corrected file returns windows again");
}

#[test]
fn blocked_windows_wait_across_a_second_flicker() {
    for maximized in [true, false] {
        blocked_across_flicker(maximized);
    }
}

fn blocked_across_flicker(maximized: bool) {
    let (mut f, clock) = desk("layouts: [tall]\n");
    for _ in 0..2 {
        report(&mut f, away());
        let mut back = displaced();
        let state = &mut back.windows[2].state;
        state.maximized = tessera_core::observed::Observed::Known(maximized);
        state.iconic = tessera_core::observed::Observed::Known(!maximized);
        report(&mut f, back.clone());
        for _ in 0..3 {
            clock.advance(Duration::from_secs(3));
            report(&mut f, back.clone());
        }
        assert_eq!(
            f.session.state().window(WindowId::new(3)).unwrap().output(),
            output_id(&f.session, "A")
        );
    }
    report(&mut f, displaced());
    assert_eq!(
        f.session.state().window(WindowId::new(3)).unwrap().output(),
        output_id(&f.session, "B")
    );
}

fn pending() -> Fixture {
    let (mut f, _) = desk("layouts: [tall, wide]\nmouse-resizes-windows: true\n");
    report(&mut f, away());
    report(&mut f, displaced());
    f.shared.take();
    f
}
fn returned(f: &Fixture) -> bool {
    f.session.state().window(WindowId::new(3)).unwrap().output() == output_id(&f.session, "B")
}
#[test]
fn preference_shortcut_and_tray_end_the_hold() {
    use tessera_core::layout::LayoutId;
    let mut f = pending();
    f.handle(Input::Preferences(
        tessera_ui::PreferencesChange::SelectLayout(LayoutId::Wide),
    ))
    .unwrap();
    assert!(returned(&f));
    let mut f = pending();
    f.handle(Input::Tray(tessera_ui::tray::TrayAction::SelectLayout(
        LayoutId::Wide,
    )))
    .unwrap();
    assert!(returned(&f));
    let mut f = pending();
    f.push_event(BackendEvent::ShortcutTriggered(
        tessera_backend::ShortcutAction::ToggleFloat,
    ));
    f.tick();
    assert!(returned(&f));
}
#[test]
fn control_port_reads_and_rejected_mutations_keep_the_hold() {
    use tessera_app::control::{ControlJob, PendingOps};
    use tessera_control::{AgentRequest, LocalRequest, Request};
    let mut f = pending();
    let mut pending = PendingOps::default();
    let mut submit = |f: &mut Fixture, request, allowed| {
        let (reply, _answer) = tokio::sync::oneshot::channel();
        pending.submit(
            &mut f.session,
            &|_| allowed,
            ControlJob {
                number: None,
                request,
                deadline: Duration::from_secs(1),
                reply,
            },
            std::time::Instant::now(),
        );
    };
    submit(&mut f, Request::Local(LocalRequest::ReadProfiles), true);
    assert!(!returned(&f));
    let custom = Request::Agent(AgentRequest::SelectCustomLayout("unavailable".into()));
    submit(&mut f, custom.clone(), false);
    assert!(!returned(&f));
    submit(&mut f, custom, true);
    assert!(returned(&f));
}
#[test]
fn user_drop_wins_and_pointer_resize_cannot_end_the_hold() {
    let mut f = pending();
    let id = WindowId::new(3);
    f.push_event(BackendEvent::WindowResizedByMouse {
        window: id,
        frame: rect(50, 50, 400, 300),
    });
    f.tick();
    assert!(!returned(&f));
    f.push_event(BackendEvent::WindowDropped {
        window: id,
        target: tessera_backend::DropTarget::Position { x: 2400, y: 925 },
    });
    f.tick();
    assert!(!returned(&f));
    assert!(f.session.state().window(id).unwrap().is_floating());
}
#[test]
fn a_late_identity_at_start_and_after_docking_never_requests_a_frame() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    let mut s = snapshot();
    s.outputs[1].identity = monitor(1, 1);
    let changed = |f: &mut Fixture, s: Snapshot| {
        *f.shared.inventory.lock().unwrap() = Some(s);
        f.session.handle(Input::Tick).result.unwrap();
        assert!(requested_frames(&f.shared.take()).is_empty());
    };
    changed(&mut f, s.clone());
    report(&mut f, away());
    report(&mut f, snapshot());
    clock.advance(Duration::from_secs(2));
    f.session.handle(Input::Tick).result.unwrap();
    f.shared.take();
    changed(&mut f, s);
}
#[test]
fn monitor_profile_is_in_force_for_the_only_return_layout() {
    use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
    let (mut f, clock) = desk(
        "layouts: [tall, wide]\nprofiles:\n  - name: desk\n    when: { outputs: { count-at-least: 2 } }\n    set: { layouts: [wide] }\n",
    );
    f.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(std::sync::Arc::new(
            FakeWallClock::default(),
        ))));
    f.session.with_feature_access(pro());
    report(&mut f, away());
    clock.advance(Duration::from_secs(2));
    report(&mut f, away());
    f.shared.take();
    report(&mut f, displaced());
    assert!(requested_frames(&f.shared.take()).is_empty());
    clock.advance(Duration::from_secs(2));
    f.session.handle(Input::Tick).result.unwrap();
    assert_eq!(f.session.active_profile().map(|p| p.as_str()), Some("desk"));
    assert!(returned(&f));
    let shown = f.session.state().effective(None);
    assert_eq!(shown.layout(), LayoutId::Wide);
    assert_eq!(shown.user().layout(), LayoutId::Tall);
    let log = f.shared.take();
    let frames = requested_frames(&log);
    assert_eq!(frames.iter().filter(|(id, ..)| *id == 3).count(), 1);
    assert!(frames.iter().any(|&(id, _, _, w, h)| id == 1 && w > h));
}

#[test]
fn a_refusal_keeps_the_recorded_output_for_the_next_dock() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    let id = WindowId::new(3);
    f.shared
        .geometry_answers
        .lock()
        .unwrap()
        .insert(id, tessera_backend::GeometryStatus::Rejected);
    report(&mut f, away());
    report(&mut f, displaced());
    for _ in 0..5 {
        clock.advance(Duration::from_secs(3));
        report(&mut f, displaced());
    }
    f.shared.geometry_answers.lock().unwrap().remove(&id);
    report(&mut f, away());
    report(&mut f, displaced());
    f.shared.take();
    clock.advance(Duration::from_secs(2));
    f.tick();
    assert!(returned(&f));
}
#[test]
fn moves_before_the_disconnect_cannot_overwrite_the_record() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    report(&mut f, displaced());
    clock.advance(Duration::from_secs(1));
    report(&mut f, away());
    report(&mut f, displaced());
    clock.advance(Duration::from_secs(2));
    f.tick();
    assert!(returned(&f));
}
#[test]
fn a_window_on_the_laptop_keeps_its_workspace_on_undock() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    report(&mut f, away());
    clock.advance(Duration::from_secs(2));
    report(&mut f, away());
    report(&mut f, away());
    clock.advance(Duration::from_secs(2));
    report(&mut f, away());
    report(&mut f, snapshot());
    clock.advance(Duration::from_secs(2));
    report(&mut f, snapshot());
    let mut laptop = away();
    let ws = tessera_core::WorkspaceId::new(1);
    laptop.windows[0].membership = ws.into();
    report(&mut f, laptop.clone());
    clock.advance(Duration::from_secs(2));
    report(&mut f, laptop);
    let s = f.session.state();
    assert!(
        s.effective_membership(s.window(WindowId::new(1)).unwrap())
            .contains(ws)
    );
}
#[test]
fn no_return_order_for_a_never_tiled_desk() {
    let (mut f, clock) = desk("tiling-enabled: false\n");
    report(&mut f, away());
    report(&mut f, displaced());
    clock.advance(Duration::from_secs(2));
    f.tick();
    assert!(!returned(&f));
    assert!(requested_frames(&f.shared.take()).is_empty());
}

#[test]
fn wait_deadline_replaces_a_pending_frame_deadline() {
    use tessera_app::wiring::Clock;
    let (mut f, clock) = desk("layouts: [tall, wide]\n");
    f.handle(Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Wide,
    )))
    .unwrap();
    report(&mut f, away());
    let end = clock.now() + Duration::from_secs(2);
    // Let the independent preference save run first.
    clock.advance(Duration::from_millis(500));
    f.tick();
    assert_eq!(f.session.next_deadline(), Some(end));
}

#[test]
fn an_excluded_monitor_cannot_claim_a_window_never_moved_by_tessera() {
    let mut first = snapshot();
    first.windows.pop();
    let mut f = fixture_with("layouts: [tall]\n", Some(first));
    let clock = f.manual_clock();
    let a = output_id(&f.session, "A");
    f.handle(Input::Command(Command::SelectScope(
        tessera_core::model::TilingScope::Output(a),
    )))
    .unwrap();
    report(&mut f, snapshot());
    clock.advance(Duration::from_secs(2));
    report(&mut f, snapshot());
    report(&mut f, away());
    report(&mut f, displaced());
    clock.advance(Duration::from_secs(2));
    f.tick();
    assert!(!returned(&f));
}

#[test]
fn a_backend_without_workspace_moves_only_returns_the_monitor() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    *f.shared.declared.lock().unwrap() =
        Some(FULL_X11_OPERATIONS.without(tessera_backend::BackendOperation::WindowWorkspaceMove));
    report(&mut f, away());
    let mut back = displaced();
    let ws = tessera_core::WorkspaceId::new(1);
    back.windows[2].membership = ws.into();
    report(&mut f, back);
    clock.advance(Duration::from_secs(2));
    f.tick();
    assert!(returned(&f));
    let s = f.session.state();
    assert!(
        s.effective_membership(s.window(WindowId::new(3)).unwrap())
            .contains(ws)
    );
}

#[test]
fn the_same_set_after_sleep_is_a_return() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    let mut empty = snapshot();
    empty.outputs.clear();
    report(&mut f, empty);
    clock.advance(Duration::from_secs(5));
    report(&mut f, displaced());
    assert!(!returned(&f));
    clock.advance(Duration::from_secs(2));
    f.tick();
    assert!(returned(&f));
}

#[test]
fn a_session_restore_step_does_not_release_held_frames() {
    use tessera_core::model::{IdentityField, OutputKey};
    use tessera_core::saved_session::{
        AppKey, SESSION_FORMAT_VERSION, SavedSession, SessionEntry, SessionName, SlotPlacement,
        WindowStateFlags,
    };
    let mut f = pending();
    let saved = SavedSession {
        version: SESSION_FORMAT_VERSION,
        name: SessionName::new("work").unwrap(),
        saved_at_unix: 1,
        entries: vec![SessionEntry {
            app: AppKey {
                field: IdentityField::WmClass,
                value: "absent".into(),
            },
            title_pattern: None,
            output: OutputKey::new("A"),
            workspace: None,
            slot: SlotPlacement::Tiled { order: 0 },
            state: WindowStateFlags::default(),
        }],
    };
    let launcher = f.session.session_launcher();
    f.session.with_feature_access(tessera_app::uniform_state(
        tessera_app::FeatureGate::Available,
    ));
    f.session
        .start_restore(saved, launcher.clone(), false)
        .unwrap();
    f.tick();
    assert!(f.session.restore_in_progress());
    assert!(!returned(&f));
    assert!(requested_frames(&f.shared.take()).is_empty());
}

fn unknown() -> Observed<Vec<WindowId>> {
    Observed::Unknown(Unobserved::Unread)
}
fn on_b(ids: &[u64], b: bool, elsewhere: &Observed<Vec<WindowId>>) -> Snapshot {
    let mut s = snapshot();
    s.windows.pop();
    for &id in ids {
        s.windows.push(if b {
            window(id, SCREEN_B, rect(1000, 0, 600, 700))
        } else {
            window(id, SCREEN_A, rect(15, 15, 600, 700))
        });
    }
    s.active_window = Some(WindowId::new(ids[0]));
    s.elsewhere = elsewhere.clone();
    s
}
fn undocked(ids: &[u64], elsewhere: &Observed<Vec<WindowId>>) -> Snapshot {
    let mut s = on_b(ids, false, elsewhere);
    s.outputs.pop();
    s
}
fn settle_for(f: &mut Fixture, clock: &ManualClock, s: &Snapshot) {
    report(f, s.clone());
    for _ in 0..3 {
        clock.advance(Duration::from_secs(2));
        report(f, s.clone());
    }
}

/// The splits of the BSP layout return with the monitor, also after a window was closed there.
fn splits_return(elsewhere: Observed<Vec<WindowId>>) {
    let mut f = fixture_with("layouts: [bsp]\n", Some(on_b(&[3, 5, 6], true, &elsewhere)));
    let clock = f.manual_clock();
    settle_for(&mut f, &clock, &on_b(&[3, 5, 6], true, &elsewhere));
    settle_for(&mut f, &clock, &on_b(&[3, 5], true, &elsewhere));
    f.handle(Input::Command(Command::FlipBspSplit)).unwrap();
    settle_for(&mut f, &clock, &on_b(&[3, 5], true, &elsewhere));
    let b = output_id(&f.session, "B");
    let before = f.session.state().placements_for_output(b).unwrap();
    settle_for(&mut f, &clock, &undocked(&[3, 5], &elsewhere));
    settle_for(&mut f, &clock, &on_b(&[3, 5], false, &elsewhere));
    let b = output_id(&f.session, "B");
    assert_eq!(f.session.state().placements_for_output(b).unwrap(), before);
}
#[test]
fn splits_return_when_the_system_lists_every_window() {
    splits_return(Observed::Known(Vec::new()));
}
#[test]
fn splits_return_when_the_system_does_not_say_which_windows_are_closed() {
    splits_return(unknown());
}

/// `opened` windows open and close one after the other, then a window of the second monitor returns.
fn returns_after(opened: u64, elsewhere: Observed<Vec<WindowId>>) {
    let mut f = fixture_with("layouts: [tall]\n", Some(on_b(&[1000], true, &elsewhere)));
    let clock = f.manual_clock();
    for id in 1000..1000 + opened {
        report(&mut f, on_b(&[id], true, &elsewhere));
    }
    settle_for(&mut f, &clock, &on_b(&[3], true, &elsewhere));
    settle_for(&mut f, &clock, &undocked(&[3], &elsewhere));
    settle_for(&mut f, &clock, &on_b(&[3], false, &elsewhere));
    assert!(returned(&f));
}
#[test]
fn a_long_session_still_returns_windows() {
    returns_after(300, Observed::Known(Vec::new()));
}
#[test]
fn a_short_session_returns_windows_when_the_system_does_not_say_which_are_closed() {
    returns_after(20, unknown());
}
#[test]
fn a_long_session_returns_windows_when_the_system_does_not_say_which_are_closed() {
    returns_after(300, unknown());
}

fn handle(handle: &str, older_keys: &[&str]) -> tessera_backend::OutputHandle {
    tessera_backend::OutputHandle {
        handle: handle.into(),
        older_keys: older_keys.iter().map(|key| (*key).into()).collect(),
    }
}

/// Two monitors with the same handle must not stop tiling.
fn second_monitor(config: &str, keys: [&str; 2]) {
    let mut one = snapshot();
    one.outputs.pop();
    one.windows.pop();
    let mut f = fixture_with(config, Some(one));
    for (out, key) in [SCREEN_A, SCREEN_B].into_iter().zip(keys) {
        f.shared
            .handles
            .lock()
            .unwrap()
            .insert(out, handle(key, &[]));
    }
    f.session = reopen(&f.config, &f.shared);
    let clock = f.manual_clock();
    f.tick();
    report(&mut f, snapshot());
    for _ in 0..5 {
        clock.advance(Duration::from_secs(1));
        f.tick();
    }
    f.shared.take();
    // Any later layout change must reach the windows.
    f.session
        .handle(Input::Command(Command::SelectLayout(LayoutId::Row)))
        .result
        .unwrap();
    for _ in 0..5 {
        clock.advance(Duration::from_secs(1));
        f.session.handle(Input::Tick).result.unwrap();
    }
    let sent = f.shared.take();
    let s = f.session.state();
    assert!(
        !requested_frames(&sent).is_empty(),
        "{sent:?} {:?} {:?}",
        s.effective(None).layout(),
        s.placements_for_output(output_id(&f.session, "A"))
    );
}
#[test]
fn two_monitors_with_their_own_storage_keys_keep_tiling() {
    second_monitor("layouts: [tall, row]\n", ["one", "two"]);
}
#[test]
fn two_monitors_with_one_storage_key_tile_with_the_switch_off() {
    let config = "layouts: [tall, row]\nreturn-windows-with-monitor: false\n";
    second_monitor(config, ["same", "same"]);
}
#[test]
fn two_monitors_with_one_storage_key_keep_tiling() {
    second_monitor("layouts: [tall, row]\n", ["same", "same"]);
}

/// A floating window that Tessera only brought back to its own place.
#[test]
fn quit_leaves_a_returned_floating_window_on_its_monitor() {
    let own = rect(1200, 100, 400, 300);
    let mut docked = snapshot();
    docked.windows[2].frame = own;
    docked.windows[2].client = own;
    let mut f = fixture_with("floating: ['*']\n", Some(docked.clone()));
    for w in &docked.windows {
        f.shared
            .metadata
            .lock()
            .unwrap()
            .insert(w.window, app_metadata("app", "Editor", "x"));
    }
    f.session = reopen(&f.config, &f.shared);
    let clock = f.manual_clock();
    settle_for(&mut f, &clock, &docked);
    let id = WindowId::new(3);
    assert!(
        f.session
            .state()
            .window(id)
            .unwrap()
            .model
            .initial
            .is_none()
    );
    settle_for(&mut f, &clock, &away());
    report(&mut f, displaced());
    for _ in 0..4 {
        clock.advance(Duration::from_secs(1));
        f.tick();
    }
    let now = |f: &Fixture| {
        f.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .window(id)
            .unwrap()
            .frame
    };
    assert_eq!(now(&f), own, "the monitor returned");
    f.handle(Input::Shutdown).unwrap();
    assert_eq!(now(&f), own, "quit moved a window that is in its own place");
}

/// Two equal monitors come back with new output ids: the left one is still the left one.
#[test]
fn equal_monitors_are_told_apart_by_position() {
    let twin = |mut s: Snapshot| {
        for o in &mut s.outputs {
            o.identity = monitor(2, 0);
        }
        s
    };
    let mut f = fixture_with("layouts: [tall]\n", Some(twin(snapshot())));
    let clock = f.manual_clock();
    settle_for(&mut f, &clock, &twin(snapshot()));
    let mut one = twin(snapshot());
    one.outputs.remove(0);
    for w in &mut one.windows {
        w.output = Some(SCREEN_B);
        w.frame = rect(1015, 15, 600, 700);
    }
    settle_for(&mut f, &clock, &one);
    // The left monitor returns as a new output with a higher id.
    let new = tessera_backend::OutputId::new(77);
    let mut back = one.clone();
    let mut left = twin(snapshot()).outputs.remove(0);
    left.output = new;
    left.name = "C".into();
    back.outputs.insert(0, left);
    settle_for(&mut f, &clock, &back);
    let s = f.session.state();
    let left = output_id(&f.session, "C");
    for id in [1, 2] {
        assert_eq!(s.window(WindowId::new(id)).unwrap().output(), left, "{id}");
    }
    assert_ne!(s.window(WindowId::new(3)).unwrap().output(), left);
}

/// Two windows of one program with the same last frame: after a restart Tessera cannot
/// tell them apart, so neither moves.
#[test]
fn an_ambiguous_match_after_a_restart_moves_nothing() {
    let mut both = snapshot();
    both.windows[1].output = Some(SCREEN_B);
    let gather = |s: &Snapshot| {
        let mut s = s.clone();
        for w in &mut s.windows {
            w.output = Some(SCREEN_A);
            w.frame = rect(15, 15, 600, 700);
            w.client = w.frame;
        }
        s
    };
    let mut f = fixture_with("layouts: [tall]\n", Some(both.clone()));
    for w in &both.windows {
        f.shared
            .metadata
            .lock()
            .unwrap()
            .insert(w.window, app_metadata("editor", "Editor", "x"));
    }
    let clock = f.manual_clock();
    settle_for(&mut f, &clock, &both);
    let mut laptop = gather(&both);
    laptop.outputs.pop();
    settle_for(&mut f, &clock, &laptop);
    f.session = reopen(&f.config, &f.shared);
    let clock = f.manual_clock();
    report(&mut f, laptop.clone());
    report(&mut f, gather(&both));
    for _ in 0..3 {
        clock.advance(Duration::from_secs(2));
        report(&mut f, gather(&both));
    }
    let a = output_id(&f.session, "A");
    for id in [1, 2, 3] {
        let w = f.session.state().window(WindowId::new(id)).unwrap();
        assert_eq!(w.output(), a, "{id}");
    }
}
/// A monitor that reports no frame yet has no place in the set: nothing returns, tiling goes on,
/// and the windows return once the monitor has its frame.
#[test]
fn a_monitor_without_a_frame_does_not_stop_tiling() {
    let (mut f, clock) = desk("layouts: [tall, row]\n");
    report(&mut f, away());
    clock.advance(Duration::from_secs(2));
    report(&mut f, away());
    let mut blind = displaced();
    blind.outputs[1].frame = None;
    f.shared.own_work_areas.lock().unwrap().remove(&SCREEN_B);
    report(&mut f, blind.clone());
    f.shared.take();
    f.session
        .handle(Input::Command(Command::SelectLayout(LayoutId::Row)))
        .result
        .unwrap();
    for _ in 0..3 {
        clock.advance(Duration::from_secs(1));
        f.session.handle(Input::Tick).result.unwrap();
    }
    assert!(!requested_frames(&f.shared.take()).is_empty());
    assert!(!returned(&f));
    report(&mut f, displaced());
    clock.advance(Duration::from_secs(2));
    f.tick();
    assert!(returned(&f));
}

/// A new process does not meet the windows of other Spaces on macOS, so an empty list of hidden
/// windows does not say that the window of the last run is closed.
#[test]
fn a_restart_keeps_the_place_of_a_window_the_new_process_has_not_met() {
    let (mut f, clock) = desk("layouts: [tall]\n");
    for w in snapshot().windows {
        f.shared
            .metadata
            .lock()
            .unwrap()
            .insert(w.window, app_metadata("editor", "Editor", "x"));
    }
    settle_for(&mut f, &clock, &away());
    let mut first = away();
    first.windows.pop();
    *f.shared.inventory.lock().unwrap() = Some(first.clone());
    *f.shared.lists_every_window.lock().unwrap() = false;
    f.session = reopen(&f.config, &f.shared);
    let clock = f.manual_clock();
    report(&mut f, first);
    report(&mut f, away());
    report(&mut f, displaced());
    clock.advance(Duration::from_secs(2));
    report(&mut f, displaced());
    assert!(returned(&f));
}

#[test]
fn a_file_that_turns_the_return_off_leaves_windows_where_the_system_put_them() {
    let (mut f, clock) = desk("layouts: [tall]\nreturn-windows-with-monitor: false\n");
    settle_for(&mut f, &clock, &away());
    settle_for(&mut f, &clock, &displaced());
    assert!(!returned(&f));
    assert!(
        !f.config
            .with_file_name("monitor-arrangements.json")
            .exists()
    );
}
