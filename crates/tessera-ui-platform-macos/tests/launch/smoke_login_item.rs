// SPDX-License-Identifier: GPL-3.0-or-later
//! Start at login against macOS itself. It changes the login items of the account, so it runs
//! only in an account for tests (`TESSERA_TEST_ACCOUNT=1`) and only inside the signed
//! `app.tesseratiling.Smoke` bundle: macOS registers the bundle that asks.

use std::sync::Arc;

use tessera_ui::autostart::startup::SmAppServiceStatus;
use tessera_ui::{AutostartProvider, AutostartState};
use tessera_ui_platform_macos::autostart::agent::{
    MacOsAutostartBackend, MacOsLaunchAgentAutostartProvider,
};
use tessera_ui_platform_macos::autostart::backend::{
    NativeAutostartBackend, running_launch_agent_label,
};
use tessera_ui_platform_macos::autostart::service::SystemLaunchctl;
use tessera_ui_test_support::test_support::test_env::unrun;

const CASE: &str = "start_at_login_is_a_login_item_of_macos";
const SMOKE: &str = "app.tesseratiling.Smoke";

/// Takes the login item away when the test ends, pass or fail.
struct Off(MacOsLaunchAgentAutostartProvider);

impl Drop for Off {
    fn drop(&mut self) {
        if let Err(error) = self.0.try_disable() {
            eprintln!("the login item of {SMOKE} is still there: {error}");
        }
    }
}

#[test]
#[ignore = "changes the login items of the account: needs an account for tests"]
fn start_at_login_is_a_login_item_of_macos() {
    if std::env::var("TESSERA_TEST_ACCOUNT").as_deref() != Ok("1") {
        return unrun(CASE, "TESSERA_TEST_ACCOUNT=1", "needs an account for tests");
    }
    if running_launch_agent_label() != SMOKE {
        return unrun(CASE, SMOKE, "macOS registers only a bundle");
    }
    let home = tempfile::tempdir().unwrap();
    // What macOS says, read apart from the provider under test.
    let named = || NativeAutostartBackend::from_home(home.path(), SMOKE).sm_app_service_status();
    if named() != SmAppServiceStatus::NotRegistered {
        return unrun(CASE, SMOKE, "the bundle is a login item already");
    }
    let provider = Off(MacOsLaunchAgentAutostartProvider::with_backend(
        std::env::current_exe().unwrap(),
        Arc::new(NativeAutostartBackend::from_home(home.path(), SMOKE)),
        Arc::new(SystemLaunchctl),
        super::current_uid(),
    ));

    assert_eq!(provider.0.try_enable(), Ok(AutostartState::Enabled));
    assert_eq!(named(), SmAppServiceStatus::Enabled);
    assert_eq!(provider.0.try_disable(), Ok(AutostartState::Disabled));
    assert_eq!(named(), SmAppServiceStatus::NotRegistered);
}
