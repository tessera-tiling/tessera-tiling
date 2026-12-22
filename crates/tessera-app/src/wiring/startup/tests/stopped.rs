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
