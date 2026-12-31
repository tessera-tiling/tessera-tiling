// SPDX-License-Identifier: GPL-3.0-or-later
//! A start at login on a configuration file that cannot be read.

use super::*;
use tessera_app_test_support::harness::{Factory, SCREEN_A, Shared, rect, snapshot, window};
use tessera_app_test_support::{assert_eq, assert_ne};
use tessera_ui::tray::TrayIcon;

const BROKEN: &str = "layouts: [tall]\nwindow-max-count: ]\n";

/// The whole start at login: Tessera moves nothing, writes nothing, opens no window, tells the
/// user once and marks its icon. The corrected file then arranges the windows with no restart.
#[test]
fn a_start_at_login_on_a_broken_file_waits_for_the_correction() {
    let shared = std::sync::Arc::new(Shared::default());
    *shared.apply_frames.lock().unwrap() = true;
    let mut desktop = snapshot();
    desktop.windows = [100, 150, 200]
        .into_iter()
        .zip(1..)
        .map(|(at, id)| window(id, SCREEN_A, rect(at, at, 600, 500)))
        .collect();
    *shared.inventory.lock().unwrap() = Some(desktop);
    let frames = || {
        let inventory = shared.inventory.lock().unwrap();
        let windows = &inventory.as_ref().expect("the desktop").windows;
        windows.iter().map(|info| info.frame).collect::<Vec<_>>()
    };
    let before = frames();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, BROKEN).unwrap();
    let factory: &'static Factory = Box::leak(Box::new(Factory(std::sync::Arc::clone(&shared))));
    let mut session = scripted_session(path.clone(), factory);
    let clock = tessera_backend_test_support::FakeClock::new();
    session.set_clock(Box::new(clock.clone()));

    let crate::CliMode::Gui(mode) = crate::parse_args(["--autostart"]).unwrap().mode else {
        panic!("--autostart starts the controller");
    };
    assert!(!mode.presents_preferences_on_start());
    session.wait_for_welcome_at_login();
    let mut startup_feedback =
        recovery_feedback(&session, mode.presents_preferences_on_start(), false);
    let session = Rc::new(RefCell::new(session));
    first_pass(
        &session,
        &Localizer::with_locale("en"),
        &mut startup_feedback,
    );

    let sign = |shown: &(TrayIcon, tessera_ui::toolkit::component::Tree)| {
        (shown.0, shown.1.root().attention.is_some())
    };
    let shown = Rc::new(RefCell::new(tray_tree(&tray_model(&session.borrow()))));
    let runtime = ManualLoop::default();
    let heard = Heard::default();
    let notifier = Notifier::with_strategies(
        NotificationStyle::System,
        Rc::new(heard.clone()),
        Rc::new(heard.clone()),
    );
    poller::install(poller::PollContext {
        startup_feedback,
        mirror_tray: Box::new({
            let shown = Rc::clone(&shown);
            move |icon, tree| *shown.borrow_mut() = (icon, tree)
        }),
        ..poll_context(
            ApplicationHandle::from_runtime(runtime.clone()),
            Rc::clone(&session),
            Rc::new(RefCell::new(notifier)),
        )
    });
    let ten_seconds = || {
        for _ in 0..10 {
            clock.advance(std::time::Duration::from_secs(1));
            assert!(runtime.tick());
        }
    };

    ten_seconds();
    assert_eq!(frames(), before, "no window moves");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), BROKEN);
    let told = session
        .borrow()
        .store
        .fault
        .as_ref()
        .expect("the file is broken")
        .notice(session.borrow().localizer())
        .text;
    assert_eq!(*heard.0.borrow(), [told], "the user is told once");
    assert_eq!(sign(&shown.borrow()), (TrayIcon::Disabled, true));

    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    ten_seconds();
    let after = frames();
    assert_ne!(after, before, "the corrected file arranges the windows");
    for (at, one) in after.iter().enumerate() {
        for other in &after[at + 1..] {
            assert_eq!(one.intersection(*other), None, "{after:?}");
        }
    }
    assert_eq!(sign(&shown.borrow()), (TrayIcon::Enabled, false));
    assert!(
        runtime.2.borrow().is_empty(),
        "no window opens: {:?}",
        runtime.2.borrow()
    );
}
