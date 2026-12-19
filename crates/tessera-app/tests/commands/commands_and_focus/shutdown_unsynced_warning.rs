// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::{capture_logs, fixture};

use tessera_app::runtime::daemon::DaemonNotifier;
use tessera_app::runtime::poller::stop_controller;
use tessera_core::Command;
use tessera_i18n::Localizer;

/// A save that was written but whose directory flush failed is still pending
/// at shutdown: the shutdown writes it, and the warning reaches the log
/// instead of being dropped with the feedback the shutdown returns.
#[test]
fn a_shutdown_flush_that_is_unsynced_is_logged() {
    let mut fx = fixture("per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\n");
    let _clock = fx.manual_clock();
    fx.session
        .set_directory_flush(tessera_app_test_support::failing_directory_flush);
    fx.handle(tessera_app::wiring::Input::Command(Command::ExpandMain))
        .map(drop)
        .unwrap();

    let notifier = DaemonNotifier::with_notify(|_| Ok(()));
    let localizer = Localizer::with_locale("en");

    let ((), logged) = capture_logs("warn", || {
        stop_controller(&mut fx.session, &notifier, &localizer);
    });

    let warning = localizer.text("error-config-saved-unsynced");
    assert!(
        logged.contains(&warning),
        "the shutdown must log {warning:?}: {logged}"
    );
}
