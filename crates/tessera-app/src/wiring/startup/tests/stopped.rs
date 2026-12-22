// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
#[test]
fn ten_failed_ticks_leave_a_stopped_session_until_restart() {
    #[derive(Default)]
    struct Notices(RefCell<Vec<tessera_ui::hud::HudNotice>>);
    impl tessera_ui::NotificationStrategy for Notices {
        fn try_deliver(
            &self,
            _: &str,
            notice: &tessera_ui::hud::HudNotice,
        ) -> Result<(), tessera_ui::NotificationError> {
            self.0.borrow_mut().push(notice.clone());
            Ok(())
        }
    }
    let delivered = Rc::new(Notices::default());
    let recorder = Notifier::with_strategies(
        NotificationStyle::System,
        delivered.clone(),
        delivered.clone(),
    );
    use crate::runtime::daemon::DaemonNotifier;
    use std::sync::atomic::Ordering::SeqCst;
    static SCRIPT: Script = Script::new();
    static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let session = Rc::new(RefCell::new(scripted_session(path.clone(), &FACTORY)));
    let runtime = ManualLoop::default();
    install_loop(
        &runtime,
        Rc::clone(&session),
        Rc::new(RefCell::new(recorder)),
        Rc::default(),
        DaemonNotifier::with_notify(|_| Ok(())),
        Rc::new(poller::ReadinessGate::new()),
    );
    SCRIPT.events_fail.store(true, SeqCst);
    for _ in 0..10 {
        assert!(runtime.tick());
    }
    let calls = SCRIPT.calls.load(SeqCst);
    assert!(calls >= 10);
    for _ in 0..3 {
        assert!(runtime.tick());
    }
    let mut session = session.borrow_mut();
    assert!(!session.state().policy.tiling_enabled);
    assert!(
        session
            .handle(Input::Tray(tessera_ui::tray::TrayAction::ToggleTiling))
            .result
            .is_err()
    );
    session
        .handle(Input::Preferences(
            tessera_ui::preferences::PreferencesChange::SetWindowMargins(true),
        ))
        .result
        .unwrap();
    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .contains("window-margins: true")
    );
    let notices = delivered.0.borrow();
    let actions: Vec<_> = notices
        .iter()
        .filter_map(|notice| notice.actions.as_ref())
        .collect();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].0.action, tessera_ui::tray::TrayAction::Relaunch);
    session.handle(Input::Shutdown).result.unwrap();
    assert_eq!(SCRIPT.calls.load(SeqCst), calls);
    assert_eq!(SCRIPT.frames.load(SeqCst), 0);
}

/// The connection answers with errors but lives, and the stopped loop reads none of its events:
/// an unread event does not run it again, and the tray still wakes it.
#[cfg(unix)]
#[test]
fn a_stopped_loop_sleeps_over_unread_events_and_wakes_for_the_tray() {
    use std::io::Write as _;
    use std::time::Duration;
    use tessera_app_test_support::harness::{Factory, FakeRuntime, Shared};
    let shared = std::sync::Arc::new(Shared::default());
    let (mut server, client) = std::os::unix::net::UnixStream::pair().unwrap();
    client.set_nonblocking(true).unwrap();
    shared.socket.set(client).expect("no descriptor yet");
    let factory: &'static Factory = Box::leak(Box::new(Factory(std::sync::Arc::clone(&shared))));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let session = Rc::new(RefCell::new(scripted_session(path, factory)));
    let runtime = FakeRuntime::default();
    let (tray, tray_requests) = std::sync::mpsc::channel();
    let (waker, wakes) = crate::platform::wake_channel().expect("a wake channel");
    let tray = crate::runtime::wakeup::waking_sender(tray, waker);
    poller::install(poller::PollContext {
        session: Rc::clone(&session),
        app_notifier: Rc::new(RefCell::new(silent_notifier())),
        hud: Rc::default(),
        application: ApplicationHandle::from_runtime(runtime.clone()),
        relaunch_flag: Rc::new(std::cell::Cell::new(false)),
        terminal_backend_error: Rc::new(RefCell::new(None)),
        active_locale: Rc::new(std::cell::Cell::new("en")),
        signals: SignalSource::install().expect("signal source"),
        notifier: crate::runtime::daemon::DaemonNotifier::with_notify(|_| Ok(())),
        readiness: Rc::new(poller::ReadinessGate::new()),
        tray_requests,
        mcp_waker: Err(crate::runtime::wakeup::WakeUnavailable::Missing),
        wakes: Some(wakes),
        mirror_tray: Box::new(|_, _| {}),
        reconcile_tray: Box::new(|| {}),
        startup_feedback: Vec::new(),
    });
    *shared.faults.fail_snapshot.lock().unwrap() = true;
    for _ in 0..30 {
        if session.borrow().stopped() {
            break;
        }
        runtime.fire_timers();
    }
    assert!(session.borrow().stopped(), "ten failed ticks stop it");

    server.write_all(&[1]).unwrap();
    let mut ticks = 0;
    // The watch of the connection is the first one, the wake channel the second.
    while ticks < 50
        && runtime.0.borrow().readable.len() > 1
        && runtime.wait_posted(0, Duration::from_millis(300)) > 0
    {
        runtime.fire_readable();
        ticks += 1;
    }
    assert!(
        ticks <= 1,
        "one unread event ran {ticks} ticks without a pause"
    );

    tray(tessera_ui::tray::TrayAction::Relaunch);
    let channel = runtime.0.borrow().readable.len() - 1;
    assert!(runtime.wait_posted(channel, Duration::from_secs(2)) > 0);
    runtime.fire_readable_at(channel);
    assert!(
        session.borrow().relaunch_requested(),
        "the tray restarts it"
    );
}
