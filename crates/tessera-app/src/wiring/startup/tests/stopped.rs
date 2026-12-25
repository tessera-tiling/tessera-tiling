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
        tray_requests,
        wakes: Some(wakes),
        ..poll_context(
            ApplicationHandle::from_runtime(runtime.clone()),
            Rc::clone(&session),
            Rc::new(RefCell::new(silent_notifier())),
        )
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

/// A menu that the compositor draws is pressed over the connection itself: the stopped loop
/// still reads it.
#[cfg(unix)]
#[test]
fn a_press_that_arrives_on_the_connection_restarts_a_stopped_tessera() {
    use std::io::Write as _;
    use std::time::Duration;
    use tessera_app_test_support::harness::{Factory, FakeRuntime, Shared};
    let shared = std::sync::Arc::new(Shared::default());
    let (mut server, client) = std::os::unix::net::UnixStream::pair().unwrap();
    client.set_nonblocking(true).unwrap();
    shared.socket.set(client).expect("no descriptor yet");
    let (tray, tray_requests) = std::sync::mpsc::channel();
    let (waker, wakes) = crate::platform::wake_channel().expect("a wake channel");
    let tray = crate::runtime::wakeup::waking_sender(tray, waker);
    assert!(
        shared
            .surface_press
            .set(Box::new(move || tray(
                tessera_ui::tray::TrayAction::Relaunch
            )))
            .is_ok()
    );
    let factory: &'static Factory = Box::leak(Box::new(Factory(std::sync::Arc::clone(&shared))));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let session = Rc::new(RefCell::new(scripted_session(path, factory)));
    let runtime = FakeRuntime::default();
    poller::install(poller::PollContext {
        tray_requests,
        wakes: Some(wakes),
        ..poll_context(
            ApplicationHandle::from_runtime(runtime.clone()),
            Rc::clone(&session),
            Rc::new(RefCell::new(silent_notifier())),
        )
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
    // First the connection is ready, then the wake channel that the press went through.
    for _ in 0..10 {
        if session.borrow().relaunch_requested() {
            break;
        }
        let watches = runtime.0.borrow().readable.len();
        if let Some(ready) =
            (0..watches).find(|&at| runtime.wait_posted(at, Duration::from_millis(300)) > 0)
        {
            runtime.fire_readable_at(ready);
        }
    }
    assert!(
        session.borrow().relaunch_requested(),
        "the press in the menu restarts it"
    );
}

/// The extension drops a controller that sends no request for its idle limit, and with it the
/// menu that restarts Tessera: a stopped Tessera still asks for something within that limit.
#[test]
fn a_stopped_tessera_keeps_the_connection_of_the_menu_alive() {
    use std::time::Duration;
    use tessera_app_test_support::harness::{Factory, ManualClock, Shared};
    let shared = std::sync::Arc::new(Shared::default());
    assert!(shared.surface_press.set(Box::new(|| {})).is_ok());
    let clock = ManualClock::new();
    *shared.clock.lock().unwrap() = Some(clock.clone());
    let factory: &'static Factory = Box::leak(Box::new(Factory(std::sync::Arc::clone(&shared))));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let mut session = scripted_session(path, factory);
    let _ = session.stop_arranging();

    let limit = u64::from(tessera_backend::limits::EXTENSION_IDLE_DEADLINE_S);
    let (mut read_at, mut reads) = (0, 0);
    // A tick each second, as the heartbeat gives them.
    for second in 1..=3 * limit {
        clock.advance(Duration::from_secs(1));
        let _ = session.deliver_surface_presses();
        let asked = shared
            .log
            .lock()
            .unwrap()
            .iter()
            .filter(|entry| *entry == "fresh read")
            .count();
        if asked > reads {
            (read_at, reads) = (second, asked);
        }
        assert!(
            second - read_at < limit,
            "no request since second {read_at}"
        );
    }
    assert!(
        reads < 10,
        "a request now and then, not one a tick: {reads}"
    );
}

/// A Shell that restarts, or hangs, takes the panel menu with it: a stopped Tessera dials it
/// again, draws the menu there, hears one press and then sleeps.
#[cfg(target_os = "linux")]
mod a_lost_shell {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::time::Duration;
    use tessera_app_test_support::harness::{FakeRuntime, ManualClock};
    use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
    use tessera_backend_gnome::connector::{ConnectorState, GnomeConnector, Redialer};
    use tessera_backend_gnome::doubles::indicator_shell::IndicatorShell;
    use tessera_backend_gnome::doubles::{fake_shell::Dir, gnome_live::uid};
    use tessera_backend_gnome::indicator::GnomeIndicatorChannel;
    use tessera_backend_gnome::transport::DefaultPeerVerifier;

    #[derive(Clone, Copy, PartialEq)]
    enum Loss {
        Closes,
        StopsAnswering,
    }

    /// One turn of the loop: the timers that are due and the descriptors that are ready.
    fn turn(runtime: &FakeRuntime) -> usize {
        runtime.fire_timers();
        let watches = runtime.0.borrow().readable.len();
        let mut woke = 0;
        for at in 0..watches {
            if runtime.wait_posted(at, Duration::from_millis(20)) > 0 {
                runtime.fire_readable_at(at);
                woke += 1;
            }
        }
        woke
    }

    /// At most so many turns: each moves the manual clock one heartbeat, past every backoff.
    fn turn_until(
        runtime: &FakeRuntime,
        clock: &ManualClock,
        what: &str,
        mut done: impl FnMut() -> bool,
    ) {
        for _ in 0..600 {
            if done() {
                return;
            }
            clock.advance(tessera_core::timing::HEARTBEAT);
            turn(runtime);
        }
        panic!("no {what}");
    }

    fn restarts_from_the_panel_after(loss: Loss, tag: &str) {
        let dir = Dir::new(tag);
        let shell = IndicatorShell::start(&dir, true);
        // The extension the adapter compares with is the shipped one, not the machine's.
        let home = tempfile::tempdir().unwrap();
        let installed = tessera_backend_gnome::extension::installed_script(home.path());
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(
            &installed,
            tessera_backend_gnome::integrity::SHIPPED_EXTENSION_JS,
        )
        .unwrap();
        let clock = ManualClock::new();
        let adapter: &'static GnomeWaylandAdapter = Box::leak(Box::new(
            GnomeWaylandAdapter::new()
                .with_data_home(home.path())
                .with_clock(Arc::new(clock.clone()))
                .with_redial(Redialer::new(
                    GnomeConnector::new(dir.socket(), uid()),
                    DefaultPeerVerifier,
                )),
        ));
        let state = GnomeConnector::new(dir.socket(), uid())
            .connect(&mut adapter.client().lock().unwrap(), &DefaultPeerVerifier);
        assert!(
            matches!(state, ConnectorState::Connected { .. }),
            "{state:?}"
        );

        let (tray, tray_requests) = std::sync::mpsc::channel();
        let (waker, wakes) = crate::platform::wake_channel().expect("a wake channel");
        let tray = crate::runtime::wakeup::waking_sender(tray, waker);
        let presses = Arc::new(AtomicUsize::new(0));
        let channel = GnomeIndicatorChannel::new(adapter.client());
        let counted = Arc::clone(&presses);
        channel.set_sink(Arc::new(move |_, _| {
            counted.fetch_add(1, SeqCst);
            tray(tessera_ui::tray::TrayAction::Relaunch);
        }));

        let path = home.path().join("tessera.yml");
        std::fs::write(&path, "layouts: [tall]\n").unwrap();
        let registry = tessera_backend::BackendRegistry::new().register(adapter);
        let (app, _) = App::load_with_registry(path, "en", &registry).expect("a session");
        let session = Rc::new(RefCell::new(app));
        let runtime = FakeRuntime::default();
        let menu = br#"{"seq":1,"button_name":"b","tooltip":"t","icon_rgba":[],"organizing":true,"items":[]}"#;
        poller::install(poller::PollContext {
            tray_requests,
            wakes: Some(wakes),
            mirror_tray: Box::new(move |_, _| {
                let _ = channel.publish(menu);
            }),
            ..poll_context(
                ApplicationHandle::from_runtime(runtime.clone()),
                Rc::clone(&session),
                Rc::new(RefCell::new(silent_notifier())),
            )
        });
        let drawn = |shell: &IndicatorShell| shell.script.lock().unwrap().published.len();
        turn_until(&runtime, &clock, "first menu", || drawn(&shell) > 0);

        if loss == Loss::StopsAnswering {
            let mut script = shell.script.lock().unwrap();
            (script.mute, script.silent) = (true, true);
        }
        let _ = session.borrow_mut().stop_arranging();
        if loss == Loss::Closes {
            for _ in 0..3 {
                turn(&runtime);
            }
        } else {
            turn_until(&runtime, &clock, "lost link", || {
                !adapter.client().lock().unwrap().is_connected()
            });
        }
        // The fake serves one connection: the Shell that comes back is a new one.
        shell.crash();
        let shell = IndicatorShell::start(&dir, true);
        turn_until(&runtime, &clock, "menu on the new connection", || {
            drawn(&shell) > 0
        });
        for _ in 0..10 {
            turn(&runtime);
        }
        assert_eq!(
            turn(&runtime) + turn(&runtime),
            0,
            "a wake with nothing to do"
        );

        shell.pick(1, 1);
        turn_until(&runtime, &clock, "press", || {
            session.borrow().relaunch_requested()
        });
        assert_eq!(presses.load(SeqCst), 1);
        shell.crash();
    }

    #[test]
    fn a_closed_connection_is_dialed_again() {
        restarts_from_the_panel_after(Loss::Closes, "stopped-closed");
    }

    #[test]
    fn a_shell_that_stops_answering_is_dialed_again() {
        restarts_from_the_panel_after(Loss::StopsAnswering, "stopped-hung");
    }
}

/// The processor time this process used, in seconds.
#[cfg(target_os = "linux")]
fn processor_seconds() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    // The fields after the name in parentheses; user and system time are the 14th and the 15th.
    let fields: Vec<&str> = stat
        .rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    let ticks: f64 = fields[11..13]
        .iter()
        .map(|field| field.parse::<f64>().unwrap())
        .sum();
    // USER_HZ is 100 on every Linux system.
    ticks / 100.0
}

/// The loop of the interface that the desktop selects, over a connection that answers with
/// errors and keeps an unread event: once stopped, ten seconds take almost no processor time.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "private desktop with the plugin of its interface in TESSERA_UI_PLUGIN_DIR"]
fn a_stopped_tessera_leaves_the_processor_idle_live() {
    use std::io::Write as _;
    use std::time::{Duration, Instant};
    use tessera_app_test_support::harness::{Factory, Shared};
    assert_eq!(std::env::var("TESSERA_PRIVATE_DESKTOP").as_deref(), Ok("1"));
    let shared = std::sync::Arc::new(Shared::default());
    let (mut server, client) = std::os::unix::net::UnixStream::pair().unwrap();
    client.set_nonblocking(true).unwrap();
    shared.socket.set(client).expect("no descriptor yet");
    let factory: &'static Factory = Box::leak(Box::new(Factory(std::sync::Arc::clone(&shared))));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let selected =
        crate::platform::select_ui(&Default::default(), crate::StartupMode::Controller).unwrap();
    assert!(selected.fallback.is_none(), "{:?}", selected.fallback);
    let application = selected.application;
    let session = Rc::new(RefCell::new(scripted_session(path, factory)));
    let (_waker, wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _hold = application.lifecycle().hold();
    poller::install(poller::PollContext {
        wakes: Some(wakes),
        ..poll_context(
            application.clone(),
            Rc::clone(&session),
            Rc::new(RefCell::new(silent_notifier())),
        )
    });
    *shared.faults.fail_snapshot.lock().unwrap() = true;

    let used = Rc::new(std::cell::Cell::new(None));
    let (result, quits) = (Rc::clone(&used), application.clone());
    let begun = Instant::now();
    let mut from = None;
    application.timers().every(
        Duration::from_millis(500),
        Box::new(move || {
            match from {
                None if session.borrow().stopped() => {
                    server.write_all(&[1]).unwrap();
                    from = Some((Instant::now(), processor_seconds()));
                }
                Some((at, before)) if at.elapsed() >= Duration::from_secs(10) => {
                    result.set(Some(processor_seconds() - before));
                    quits.lifecycle().quit();
                    return false;
                }
                None if begun.elapsed() > Duration::from_secs(120) => {
                    quits.lifecycle().quit();
                    return false;
                }
                _ => {}
            }
            true
        }),
    );
    application.lifecycle().run(&["tessera"]);
    let used = used.get().expect("the session stops within two minutes");
    println!("{}: {used:.2} s of processor time in 10 s", selected.id);
    assert!(used < 0.5, "a stopped Tessera used {used:.2} s in 10 s");
}
