// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]

#[path = "common/mod.rs"]
mod common;
#[path = "provider/core_values.rs"]
mod core_values;
#[path = "common/guide_picture.rs"]
mod guide_picture;
#[path = "hud/mac_hud.rs"]
mod mac_hud;

fn main() -> std::process::ExitCode {
    const NAME: &str = "provider_core_values";
    fn case() {
        tessera_backend_test_support::live_session::needs_disposable_desktop(NAME);
        core_values::check_reported_permission_accent();
        core_values::run();
    }
    tessera_backend_test_support::runner::run_cases("tessera-ui-macos", NAME, &[(NAME, case)])
}
