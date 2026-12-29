// SPDX-License-Identifier: GPL-3.0-or-later
use super::{StartupMode, platform};
use std::{cell::RefCell, rc::Rc};
use tessera_backend::{BackendEvent, BackendSession, WindowId};
use tessera_backend_test_support::{assert_eq, live_session, own_windows::OwnWindows};
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudPlacement};

pub(super) fn run(card_only: bool, on_unavailable: impl FnOnce()) {
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };
    use tessera_ui::{
        hud::{HudNotice, NoticeAction},
        toolkit::{component::TextRef, drawn::DrawnValues},
        tray::TrayAction::*,
    };
    let name = if card_only {
        "notice_card_focus_live"
    } else {
        "notice_buttons_live"
    };
    if std::env::consts::OS == "macos" {
        let executable = std::env::current_exe().unwrap();
        assert!(
            executable.ends_with("NoticeSmoke.app/Contents/MacOS/notice_live"),
            "AppKit needs the signed smoke bundle on a dedicated test Mac"
        );
    } else {
        live_session::needs_disposable_desktop(name);
    }
    if !card_only {
        assert!(matches!(
            platform::notification_access(),
            tessera_ui::NotificationAccess::Granted | tessera_ui::NotificationAccess::NotApplicable
        ));
    }
    let selected = platform::select_ui(
        &tessera_config::AppConfig::default(),
        StartupMode::Controller,
    )
    .unwrap();
    assert!(selected.fallback.is_none());
    let provider = selected.id;
    if let Ok(requested) = std::env::var("TESSERA_UI") {
        assert_eq!(provider.as_str(), requested);
    }
    let app = selected.application;
    app.lifecycle().register().unwrap();
    assert!(!app.lifecycle().is_remote());
    let _hold = app.lifecycle().hold();
    let en = Arc::new(Localizer::with_locale("en"));
    let notice = HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Test notice")
        .with_actions(
            NoticeAction {
                label: TextRef::verbatim("Open"),
                action: OpenPreferences,
            },
            Some(NoticeAction {
                label: TextRef::verbatim("Copy"),
                action: CopyReport,
            }),
            &en,
        );
    let (tx, rx) = std::sync::mpsc::channel();
    let callback = |card: bool| -> tessera_ui::tray::TrayActionCallback {
        let tx = tx.clone();
        Arc::new(move |action| {
            let _ = tx.send((card, action));
        })
    };
    let system = (!card_only).then(|| {
        app.tray()
            .create_notifier(DrawnValues::DEFAULT, callback(false))
    });
    let hud = Hud::for_application(&app, Duration::from_secs(30), en, DrawnValues::DEFAULT);
    hud.place_within(tessera_core::geometry::Rect::new(0, 0, 1024, 768).unwrap());
    hud.input().unwrap().bind(callback(true));
    let result = Rc::new(RefCell::new(Vec::new()));
    let events = result.clone();
    let running = app.clone();
    let mut system_left = if card_only { 0 } else { 3 };
    let mut pressed = None;
    let mut windows = OwnWindows::default();
    let witness = if card_only {
        let Some(witness) = FocusWindow::open(&mut windows) else {
            drop(windows);
            platform::leave_integrations();
            unavailable(name, on_unavailable);
        };
        Some(witness)
    } else {
        None
    };
    let outcome = Rc::new(std::cell::Cell::new(None));
    let observed = outcome.clone();
    let placement = Rc::new(RefCell::new(None));
    let shown = placement.clone();
    let mut since = Instant::now();
    let mut waiting = false;
    #[cfg(target_os = "macos")]
    let mut card_action_requested = false;
    app.timers().every(
        Duration::from_millis(25),
        Box::new(move || {
            if let Some(window) = &witness
                && let Err(error) = window.check()
            {
                observed.set(Some(Err(error)));
                running.lifecycle().quit();
                return false;
            }
            if !waiting && pressed.is_none() {
                if system_left == 0 {
                    hud.show(&Hud::tree(&notice));
                    *shown.borrow_mut() = Some(hud.placement());
                } else if let Err(error) = system.as_ref().unwrap().try_deliver("Tessera", &notice)
                {
                    eprintln!("the system took no notice: {error:?}");
                    running.lifecycle().quit();
                    return false;
                }
                since = Instant::now();
                waiting = true;
            }
            #[cfg(target_os = "macos")]
            if card_only && waiting && !card_action_requested {
                if let Some(pressed) = tessera_ui_test_support::macos::press_own_button("Open") {
                    if !pressed {
                        observed.set(Some(Err(FocusError::ActionRefused)));
                        hud.destroy();
                        running.lifecycle().quit();
                        return false;
                    }
                    card_action_requested = true;
                }
            }
            if let Ok((card, action)) = rx.try_recv() {
                events.borrow_mut().push((card, action));
                if system_left == 0 {
                    pressed = Some(Instant::now());
                } else {
                    system_left -= 1;
                    waiting = false;
                }
            }
            // Require a final observation at least half a second after dispatch.
            if pressed.is_some_and(|at| at.elapsed() >= Duration::from_millis(500)) {
                observed.set(Some(Ok(())));
                hud.destroy();
                running.lifecycle().quit();
                return false;
            }
            if since.elapsed() > Duration::from_secs(30) {
                #[cfg(target_os = "macos")]
                if card_only && !card_action_requested {
                    observed.set(Some(Err(FocusError::ActionUnavailable)));
                }
                hud.destroy();
                running.lifecycle().quit();
                return false;
            }
            true
        }),
    );
    app.lifecycle().run(&[]);
    drop(windows);
    // The KWin script keeps a session nobody left for 30 seconds, and the next run waits only 10.
    platform::leave_integrations();
    match outcome.get() {
        Some(Ok(())) => {}
        Some(Err(FocusError::Unavailable)) => unavailable(name, on_unavailable),
        Some(Err(FocusError::ActionUnavailable)) => live_session::exit_unrun(
            name,
            "Accessibility",
            "the test notice action is not exposed",
        ),
        Some(Err(FocusError::ActionRefused)) => {
            panic!("the test notice button refused its accessibility press")
        }
        Some(Err(FocusError::Lost(id))) => panic!("focus moved to {id:?}"),
        None => panic!("{name} ended before the final observation"),
    }
    if card_only {
        assert_eq!(*result.borrow(), [(true, OpenPreferences)]);
        if provider == tessera_ui::UiProviderId::QT {
            assert_eq!(*placement.borrow(), Some(HudPlacement::Surface));
        }
    } else {
        assert_eq!(
            *result.borrow(),
            [
                (false, OpenPreferences),
                (false, CopyReport),
                (false, OpenPreferences),
                (true, OpenPreferences)
            ]
        );
    }
    println!("test {name} ... ok");
}

fn unavailable(name: &str, on_unavailable: impl FnOnce()) -> ! {
    on_unavailable();
    live_session::exit_unrun(
        name,
        "session inventory",
        "cannot observe the active witness window",
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FocusError {
    Lost(WindowId),
    Unavailable,
    ActionUnavailable,
    ActionRefused,
}

pub(super) fn check_focus(
    expected: WindowId,
    events: &[BackendEvent],
    active: Option<Option<WindowId>>,
) -> Result<(), FocusError> {
    let changes = events.iter().filter_map(|event| match event {
        BackendEvent::ActiveWindowChanged(id) => Some(*id),
        _ => None,
    });
    let mut missing = false;
    for id in changes.chain(active) {
        match id {
            Some(id) if id != expected => return Err(FocusError::Lost(id)),
            None => missing = true,
            _ => {}
        }
    }
    if missing {
        Err(FocusError::Unavailable)
    } else {
        Ok(())
    }
}

struct FocusWindow {
    session: BackendSession,
    id: WindowId,
}

impl FocusWindow {
    fn open(windows: &mut OwnWindows) -> Option<Self> {
        use std::time::{Duration, Instant};
        tessera_app_test_support::test_env::admit_live_peer();
        platform::serve_integrations(&Default::default()).ok()?;
        platform::wait_for_integrations();
        // X11 inspection sessions cannot enumerate windows.
        let session = platform::backend_registry().ok()?.select(None).ok()?;
        let pid = windows.focus_witness().ok()?;
        #[cfg(target_os = "macos")]
        {
            use tessera_backend_test_support::own_windows::{activate_mac_app, wait_for_mac_app};
            if !wait_for_mac_app(pid, Instant::now() + Duration::from_secs(10)) {
                return None;
            }
            activate_mac_app(pid);
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            #[cfg(target_os = "macos")]
            if tessera_backend_test_support::own_windows::mac_front_pid() != Some(pid) {
                tessera_backend_test_support::own_windows::wait_for_mac_app(
                    pid,
                    Instant::now() + Duration::from_millis(100),
                );
                continue;
            }
            let tick = session.tick_fresh().ok()?;
            if let Some(id) = tick.snapshot.and_then(|s| s.active_window)
                && session
                    .window_metadata(id)
                    .ok()
                    .flatten()
                    .and_then(|m| m.pid)
                    == Some(pid)
            {
                return Some(Self { session, id });
            }
            #[cfg(target_os = "macos")]
            tessera_backend_test_support::own_windows::wait_for_mac_app(
                pid,
                Instant::now() + Duration::from_millis(100),
            );
            #[cfg(not(target_os = "macos"))]
            std::thread::sleep(Duration::from_millis(50));
        }
        #[cfg(target_os = "macos")]
        eprintln!(
            "witness {pid} frontmost after wait: {:?}",
            tessera_backend_test_support::own_windows::mac_front_pid()
        );
        None
    }

    fn check(&self) -> Result<(), FocusError> {
        let tick = self
            .session
            .tick_fresh()
            .map_err(|_| FocusError::Unavailable)?;
        let active = tick.snapshot.map(|s| s.active_window);
        let result = check_focus(self.id, &tick.events, active);
        if result.is_err() {
            eprintln!(
                "witness check expected={:?} active={active:?} events={:?} result={result:?}",
                self.id, tick.events
            );
        }
        result
    }
}
