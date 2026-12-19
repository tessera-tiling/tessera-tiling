// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service status` on systemd prints the observed state as one
//! localized line and exits 0: a stopped unit is a state, not a failure, and
//! `systemctl status`'s English text and exit 3 never reach the user.

use tessera_app::cli::service_cli::status_to;
use tessera_i18n::FluentArgs;
use tessera_i18n::Localizer;
use tessera_ui_linux_test_support::freedesktop::FakeServiceManager;

fn manager(enabled: &'static str, active: &'static str) -> FakeServiceManager {
    FakeServiceManager::new()
        .answering("show", "/usr/lib/systemd/user/tessera.service")
        .answering("is-enabled", enabled)
        .answering("is-active", active)
        .strict()
}

fn line(locale: &str, manager: &FakeServiceManager) -> String {
    let mut out = Vec::new();
    status_to(manager, &Localizer::with_locale(locale), &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

fn expected_line(locale: &str, enabled: &str, state: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("unit", "installed");
    args.set("enabled", enabled);
    args.set("state", state);
    Localizer::with_locale(locale).text_with("cli-service-status-systemd", &args)
}

#[test]
fn stopped_unit_is_a_translated_line_and_not_an_error() {
    let manager = manager("enabled", "inactive");
    let text = line("en", &manager);
    assert_eq!(text.lines().count(), 1, "{text}");
    assert_eq!(text.trim_end(), expected_line("en", "enabled", "stopped"));
    assert!(!text.contains("inactive"), "systemd's word leaked: {text}");
    assert!(
        manager.executed.borrow().is_empty(),
        "status only queries, it never runs `systemctl status`"
    );
}

#[test]
fn running_and_failed_units_keep_their_own_state() {
    let running = line("en", &manager("enabled", "active"));
    assert_eq!(
        running.trim_end(),
        expected_line("en", "enabled", "running")
    );
    let failed = line("en", &manager("disabled", "failed"));
    assert_eq!(failed.trim_end(), expected_line("en", "disabled", "failed"));
}

#[test]
fn a_unit_systemd_does_not_know_reads_as_not_installed() {
    let manager = FakeServiceManager::new()
        .answering("show", "")
        .answering("is-enabled", "not-found")
        .answering("is-active", "inactive")
        .strict();
    let text = line("en", &manager);
    assert!(text.contains("not installed"), "{text}");
}

#[test]
fn the_status_line_exists_in_every_shipped_locale() {
    let english = line("en", &manager("enabled", "inactive"));
    for locale in tessera_i18n::shipped_locales() {
        let text = line(locale, &manager("enabled", "inactive"));
        assert!(
            !text.trim().is_empty() && !text.contains("cli-service-status"),
            "{locale}: {text}"
        );
        if locale != "en" {
            assert_ne!(text, english, "{locale} fell back to English");
        }
    }
}

#[test]
fn a_unit_still_starting_or_stopping_is_neither_running_nor_stopped() {
    // `Type=notify` + `Restart=on-failure`: `activating` until `READY=1` and
    // during the `RestartSec` gap before each automatic restart.
    let starting = line("en", &manager("enabled", "activating"));
    assert_eq!(
        starting.trim_end(),
        expected_line("en", "enabled", "starting")
    );
    let stopping = line("en", &manager("enabled", "deactivating"));
    assert_eq!(
        stopping.trim_end(),
        expected_line("en", "enabled", "stopping")
    );
}

/// systemctl(1) ACTIVE states: `refreshing` is active, `maintenance` is inactive
/// with a maintenance operation running.
#[test]
fn refreshing_counts_as_running_and_maintenance_as_stopping() {
    let refreshing = line("en", &manager("enabled", "refreshing"));
    assert_eq!(
        refreshing.trim_end(),
        expected_line("en", "enabled", "running")
    );
    let maintenance = line("en", &manager("enabled", "maintenance"));
    assert_eq!(
        maintenance.trim_end(),
        expected_line("en", "enabled", "stopping")
    );
}

#[test]
fn a_status_value_systemd_does_not_name_is_an_error_not_a_guess() {
    for (enabled, active, unknown) in [
        ("enabled", "bogus-state", "bogus-state"),
        ("enabled", "", ""),
        ("surprising", "active", "surprising"),
    ] {
        let mut out = Vec::new();
        let error = status_to(
            &manager(enabled, active),
            &Localizer::with_locale("en"),
            &mut out,
        )
        .expect_err("an unknown value is no observed state");
        assert_eq!(
            error.message_id(),
            tessera_app::message_ids::SERVICE_UNIT_STATUS
        );
        assert_eq!(error.detail(), Some(unknown));
        assert!(out.is_empty(), "nothing is printed for an unknown state");
    }
}

#[test]
fn starting_and_stopping_read_differently_from_stopped_in_every_shipped_locale() {
    for locale in tessera_i18n::shipped_locales() {
        let stopped = line(locale, &manager("enabled", "inactive"));
        for active in ["activating", "deactivating"] {
            let text = line(locale, &manager("enabled", active));
            assert_ne!(
                text, stopped,
                "{locale}: {active} fell back to the stopped word"
            );
        }
    }
}
