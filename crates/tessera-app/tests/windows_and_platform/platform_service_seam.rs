// SPDX-License-Identifier: GPL-3.0-or-later
//! Service-manager notifications, service failures and the plugin list are answered by
//! the platform seam; the files that use them hold no operating-system branch.

#[test]
fn a_notification_without_a_service_manager_is_not_an_error() {
    use tessera_ui_test_support::test_support::test_env::{is_rerun, rerun_with_env};
    // A run inside a service unit reruns itself outside it: the child has no manager to tell.
    if !is_rerun() {
        let status = rerun_with_env(
            &[
                "a_notification_without_a_service_manager_is_not_an_error",
                "--nocapture",
            ],
            &[],
            &["NOTIFY_SOCKET", "WATCHDOG_USEC"],
        );
        assert!(status.success(), "the rerun outside a service unit failed");
        return;
    }
    // Outside a systemd unit there is nobody to tell.
    tessera_app::platform::notify_service_manager(
        tessera_app::runtime::daemon::Notification::Ready,
    )
    .expect("no service manager is not a failure");
    assert_eq!(tessera_app::platform::service_watchdog_interval(), None);
}
