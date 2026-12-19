// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::{CONFIG, capture_logs, fixture, rect, snapshot};

use tessera_app::runtime::daemon::DaemonNotifier;
use tessera_app::runtime::poller::stop_controller;
use tessera_app::wiring::Input;
use tessera_backend::WindowId;
use tessera_core::Command;
use tessera_i18n::Localizer;

/// A window that refuses its original frame at shutdown is reported by the
/// session as it happens, with its code. The shutdown must not log the same
/// refusal again from the feedback it returns.
#[test]
fn a_refusal_at_shutdown_is_logged_once() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    let mut inventory = snapshot();
    inventory.windows[0].frame = rect(200, 200, 300, 300);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();
    fx.session.drain_feedback();
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(WindowId::new(1));

    let notifier = DaemonNotifier::with_notify(|_| Ok(()));
    let localizer = Localizer::with_locale("en");

    let ((), logged) = capture_logs("warn", || {
        stop_controller(&mut fx.session, &notifier, &localizer);
    });

    let denied = fx.shared.take();
    assert!(
        denied.iter().any(|entry| entry == "geometry-denied:1"),
        "the window must have refused its frame: {denied:?}"
    );
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "the refusal must be logged exactly once: {logged}"
    );
    assert!(lines[0].contains("ERROR"), "{logged}");
}
