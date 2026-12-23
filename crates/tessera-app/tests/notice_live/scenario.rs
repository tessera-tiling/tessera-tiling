// SPDX-License-Identifier: GPL-3.0-or-later
use super::{StartupMode, platform};
use std::{cell::RefCell, rc::Rc};
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudPlacement};

pub(super) fn run(card_only: bool) {
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };
    use tessera_ui::{
        hud::{HudNotice, NoticeAction},
        toolkit::{component::TextRef, drawn::DrawnValues},
        tray::TrayAction::*,
    };
    if std::env::consts::OS == "macos" {
        let executable = std::env::current_exe().unwrap();
        assert!(
            executable.ends_with("NoticeSmoke.app/Contents/MacOS/notice_live"),
            "AppKit needs the signed smoke bundle on a dedicated test Mac"
        );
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
    let notice = HudNotice::from("Test notice".to_owned()).with_actions(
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
    let hud = Hud::for_application(&app, Duration::from_secs(6), en, DrawnValues::DEFAULT);
    hud.place_within(tessera_core::geometry::Rect::new(0, 0, 1024, 768).unwrap());
    hud.input().unwrap().bind(callback(true));
    let result = Rc::new(RefCell::new(Vec::new()));
    let events = result.clone();
    let running = app.clone();
    let mut system_left = if card_only { 0 } else { 3 };
    let mut pressed = None;
    let mut witness = card_only.then(FocusWindow::open);
    let placement = Rc::new(RefCell::new(None));
    let shown = placement.clone();
    let mut since = Instant::now();
    let mut waiting = false;
    app.timers().every(
        Duration::from_millis(100),
        Box::new(move || {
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
            if let Ok((card, action)) = rx.try_recv() {
                events.borrow_mut().push((card, action));
                if system_left == 0 {
                    pressed = Some(Instant::now());
                } else {
                    system_left -= 1;
                    waiting = false;
                }
            }
            // Allow time for the other process to observe a loss of focus on release.
            if pressed.is_some_and(|at| at.elapsed() >= Duration::from_millis(500))
                || since.elapsed() > Duration::from_secs(12)
            {
                hud.destroy();
                running.lifecycle().quit();
                return false;
            }
            true
        }),
    );
    app.lifecycle().run(&[]);
    if let Some(window) = &mut witness {
        assert!(
            window.0.try_wait().unwrap().is_none(),
            "the other window lost focus"
        );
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
}

// Use a separate process so the toolkit under test cannot supply its own focus verdict.
struct FocusWindow(std::process::Child);

impl FocusWindow {
    fn open() -> Self {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};

        let python = std::env::var_os("PYTHON").unwrap_or_else(|| "python3".into());
        let mut window = Self(
            Command::new(python)
                .args(["-c", include_str!("focus.py")])
                .stdout(Stdio::piped())
                .spawn()
                .expect("Python with Tk in the isolated desktop"),
        );
        let mut output = BufReader::new(window.0.stdout.take().unwrap());
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "focused", "the test window never got focus");
        window
    }
}

impl Drop for FocusWindow {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
