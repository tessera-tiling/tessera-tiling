// SPDX-License-Identifier: GPL-3.0-or-later
//! Policy of the login autostart that every platform shares: the generic
//! toggle and how a notification body is escaped.

use std::sync::Mutex;

use tessera_ui::autostart::{AutostartError, AutostartProvider, AutostartState};
use tessera_ui::notification::notification_body;

#[test]
fn the_body_is_escaped_unless_the_server_reads_it_as_plain_text() {
    let body = r#"a&b<c>"d" 'e' &amp; é"#;
    let escaped = "a&amp;b&lt;c&gt;&quot;d&quot; &#39;e&#39; &amp;amp; é";
    assert_eq!(notification_body(body, Some(true)), escaped);
    assert_eq!(notification_body(body, Some(false)), body);
    assert_eq!(
        notification_body(body, None),
        escaped,
        "an unknown server is taken to parse markup"
    );
}

/// A provider that only records what the generic toggle asked of it.
struct FakeAutostart {
    enabled: Result<bool, AutostartError>,
    calls: Mutex<Vec<&'static str>>,
}

impl FakeAutostart {
    fn new(enabled: Result<bool, AutostartError>) -> Self {
        Self {
            enabled,
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl AutostartProvider for FakeAutostart {
    fn state(&self) -> AutostartState {
        self.calls.lock().unwrap().push("state");
        match self.enabled.clone() {
            Ok(true) => AutostartState::Enabled,
            Ok(false) => AutostartState::Disabled,
            Err(reason) => AutostartState::Unavailable { reason },
        }
    }

    fn try_enable(&self) -> Result<AutostartState, AutostartError> {
        self.calls.lock().unwrap().push("enable");
        Ok(AutostartState::Enabled)
    }

    fn try_disable(&self) -> Result<AutostartState, AutostartError> {
        self.calls.lock().unwrap().push("disable");
        Ok(AutostartState::Disabled)
    }
}

#[test]
fn toggle_flips_the_state_the_provider_reports() {
    let fake = FakeAutostart::new(Ok(false));
    assert_eq!(fake.try_toggle(), Ok(AutostartState::Enabled));
    assert_eq!(*fake.calls.lock().unwrap(), ["state", "enable"]);

    let fake = FakeAutostart::new(Ok(true));
    assert_eq!(fake.try_toggle(), Ok(AutostartState::Disabled));
    assert_eq!(*fake.calls.lock().unwrap(), ["state", "disable"]);
}

#[test]
fn toggle_propagates_an_unsupported_provider_without_switching() {
    let fake = FakeAutostart::new(Err(AutostartError::Unsupported("autostart")));
    assert_eq!(
        fake.try_toggle(),
        Err(AutostartError::Unsupported("autostart"))
    );
    assert_eq!(*fake.calls.lock().unwrap(), ["state"]);
}

mod service_state_contract {
    use tessera_ui::autostart::{AutostartError, AutostartState, ServiceUnitStatus};

    #[test]
    fn matching_readback_confirms_and_mismatching_readback_keeps_detail() {
        let unit = "unit.service";
        assert_eq!(
            AutostartState::verify_requested(unit, true, true),
            Ok(AutostartState::Enabled)
        );
        assert_eq!(
            AutostartState::verify_requested(unit, false, false),
            Ok(AutostartState::Disabled)
        );
        assert_eq!(
            AutostartState::verify_requested(unit, true, false),
            Err(AutostartError::VerificationFailed(
                "unit.service: requested=enabled, is-enabled=disabled".into()
            ))
        );
    }

    #[test]
    fn enabled_readback_accepts_only_login_starting_states() {
        for word in ["enabled", "enabled-runtime"] {
            assert_eq!(
                AutostartState::from_enabled_status(word),
                Some(AutostartState::Enabled)
            );
        }
        for word in [
            "disabled",
            "masked",
            "masked-runtime",
            "static",
            "not-found",
            "alias",
            "indirect",
            "generated",
            "transient",
            "linked",
            "linked-runtime",
        ] {
            assert_eq!(
                AutostartState::from_enabled_status(word),
                Some(AutostartState::Disabled),
                "{word}"
            );
        }
        assert_eq!(AutostartState::from_enabled_status("bad"), None);
    }

    #[test]
    fn service_words_resolve_with_typed_lifecycle_states() {
        use ServiceUnitStatus::{Activating, Active, Deactivating, Failed, Inactive};
        for (word, expected) in [
            ("active", Some(Active)),
            ("reloading", Some(Active)),
            ("refreshing", Some(Active)),
            ("failed", Some(Failed("failed".into()))),
            ("inactive", Some(Inactive)),
            ("activating", Some(Activating)),
            ("deactivating", Some(Deactivating)),
            ("maintenance", Some(Deactivating)),
            ("unknown", None),
        ] {
            assert_eq!(ServiceUnitStatus::from_state_word(word), expected, "{word}");
        }
    }

    #[test]
    fn nonempty_query_output_answers_even_when_the_command_fails() {
        assert!(ServiceUnitStatus::query_has_answer("disabled", false));
        assert!(ServiceUnitStatus::query_has_answer("", true));
        assert!(!ServiceUnitStatus::query_has_answer(" \n", false));
    }

    #[test]
    fn systemd_reap_grace_is_two_seconds() {
        assert_eq!(
            tessera_ui::autostart::SERVICE_MANAGER_REAP_GRACE,
            std::time::Duration::from_secs(2)
        );
    }
}

mod entry_policy {
    use tessera_ui::autostart::{
        AUTOSTART_ARG, AutostartState, CONTROLLER_PROGRAM, Plan, controller_program,
        effective_state, is_controller_command, plan_autostart,
    };

    #[test]
    fn ownership_is_the_program_before_the_autostart_argument() {
        let command = format!("/opt/x/{CONTROLLER_PROGRAM} {AUTOSTART_ARG}");
        assert_eq!(controller_program(&command), Some("tessera"));
        assert!(is_controller_command(&command));
        assert_eq!(
            controller_program(&format!("\"/opt/a b/tessera\" {AUTOSTART_ARG}")),
            Some("tessera")
        );
        assert_eq!(controller_program("tessera --preferences"), None);
        assert_eq!(controller_program(AUTOSTART_ARG), None);
        assert!(!is_controller_command(&format!(
            "/usr/bin/other {AUTOSTART_ARG}"
        )));
    }

    #[test]
    fn hidden_wins_over_an_enabled_unit() {
        assert_eq!(effective_state(true, false), AutostartState::Enabled);
        assert_eq!(effective_state(true, true), AutostartState::Disabled);
        assert_eq!(effective_state(false, false), AutostartState::Disabled);
    }

    #[test]
    fn enabling_installs_migrates_or_leaves_the_entry() {
        assert_eq!(plan_autostart(true, None, false, "new"), Plan::Install);
        assert_eq!(plan_autostart(true, Some("new"), false, "new"), Plan::Leave);
        assert_eq!(
            plan_autostart(true, Some("old"), false, "new"),
            Plan::Migrate
        );
        assert_eq!(
            plan_autostart(true, Some("old"), true, "new"),
            Plan::Migrate
        );
    }

    #[test]
    fn disabling_hides_under_a_system_entry_else_removes() {
        assert_eq!(plan_autostart(false, Some("new"), true, "new"), Plan::Hide);
        assert_eq!(plan_autostart(false, None, true, "new"), Plan::Hide);
        assert_eq!(
            plan_autostart(false, Some("old"), false, "new"),
            Plan::Remove
        );
        assert_eq!(plan_autostart(false, None, false, "new"), Plan::Leave);
    }
}
