// SPDX-License-Identifier: GPL-3.0-or-later
use super::common::*;
use std::time::Duration;
use tessera_backend::{BackendEvent, Snapshot, WindowId};
use tessera_core::commands::Command;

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
    s.outputs[1].identity = tessera_backend::MonitorIdentity::new("ABC", "dock", "1");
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
    use tessera_core::saved_session::{SESSION_FORMAT_VERSION, SavedSession, SessionName};
    let mut f = pending();
    // An empty restore could complete immediately if the tick advanced it.
    let saved = SavedSession {
        version: SESSION_FORMAT_VERSION,
        name: SessionName::new("work").unwrap(),
        saved_at_unix: 1,
        entries: vec![],
    };
    let launcher = f.session.session_launcher();
    f.session
        .start_restore(saved, launcher.as_ref(), false)
        .unwrap();
    f.tick();
    assert!(f.session.restore_in_progress());
    assert!(!returned(&f));
    assert!(requested_frames(&f.shared.take()).is_empty());
}
