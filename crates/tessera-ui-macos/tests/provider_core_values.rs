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

fn main() {
    let mut report = tessera_backend_test_support::report::Report::from_env(
        "tessera-ui-macos::provider_core_values",
        &["provider_core_values"],
    )
    .expect("cannot write test report plan");
    if !common::disposable_desktop() {
        if let Some(report) = &mut report {
            report
                .case(
                    "provider_core_values",
                    tessera_backend_test_support::report::Outcome::Unrun(
                        "a person can work on this desktop",
                    ),
                    std::time::Duration::ZERO,
                )
                .expect("cannot write test report case");
        }
        tessera_backend_test_support::live_session::needs_disposable_desktop(
            "provider_core_values",
        );
    }
    if let Some(report) = &mut report {
        let started = std::time::Instant::now();
        let result = std::panic::catch_unwind(|| {
            core_values::check_reported_permission_accent();
            core_values::run();
        });
        let outcome = if result.is_ok() {
            tessera_backend_test_support::report::Outcome::Passed
        } else {
            tessera_backend_test_support::report::Outcome::Failed("provider case panicked")
        };
        report
            .case("provider_core_values", outcome, started.elapsed())
            .expect("cannot write test report case");
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    } else {
        core_values::check_reported_permission_accent();
        core_values::run();
    }
}
