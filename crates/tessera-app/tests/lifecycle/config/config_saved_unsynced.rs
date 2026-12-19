// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::config::common;
use common::{fixture, fixture_in};

use std::fs;
use tessera_app::wiring::Input;
use tessera_ui::PreferencesChange;

const CONFIG: &str = "window-max-count: 4\n";

#[test]
fn preference_change_with_failing_directory_flush_is_applied_and_not_rejected() {
    let mut fx = fixture(CONFIG);
    fx.session
        .set_directory_flush(tessera_app_test_support::failing_directory_flush);

    let result = fx.handle(Input::Preferences(PreferencesChange::SetWindowMaxCount(7)));

    // 1. Must succeed (not Err, not Rejected):
    assert!(
        result.is_ok(),
        "change must be accepted even if durability is unconfirmed: {result:?}"
    );

    // Runtime state must be updated even if the save is unsynced.
    assert_eq!(
        fx.session.state().policy.window_max_count,
        7,
        "runtime window limit must be projected"
    );

    // 3. In-memory config MUST be updated:
    assert_eq!(
        fx.session.config().window_max_count,
        7,
        "in-memory config must keep the new value"
    );

    // 4. On-disk file MUST have been replaced:
    let file_text = fs::read_to_string(&fx.config).unwrap();
    assert!(
        file_text.contains("window-max-count: 7"),
        "file must hold the written text: {file_text}"
    );

    // 5. The durability warning must be present in feedback (HUD/notifier):
    let feedback = fx.take_feedback();
    let expected = tessera_i18n::Localizer::with_locale("en").text("error-config-saved-unsynced");
    assert!(
        feedback.iter().any(|msg| msg.contains(&expected)),
        "HUD feedback must carry the unsynced warning: {feedback:?}"
    );
}

#[test]
fn preference_change_with_external_edit_and_failing_directory_flush_adopts_both() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("tessera.yml");
    fs::write(&config_path, "window-max-count: 4\n").unwrap();
    let mut fx = fixture_in(dir, "window-max-count: 4\n", None);
    fx.session
        .set_directory_flush(tessera_app_test_support::failing_directory_flush);

    // Inject an external edit before the save happens (adopted == Some branch)
    fs::write(
        &config_path,
        "window-max-count: 4\nmy-external-key: retained\n",
    )
    .unwrap();

    let result = fx.handle(Input::Preferences(PreferencesChange::SetWindowMaxCount(9)));

    assert!(result.is_ok());
    assert_eq!(fx.session.state().policy.window_max_count, 9);
    assert_eq!(fx.session.config().window_max_count, 9);

    let saved = fs::read_to_string(&config_path).unwrap();
    assert!(
        saved.contains("window-max-count: 9"),
        "must hold new preference: {saved}"
    );
    assert!(
        saved.contains("my-external-key: retained"),
        "must hold adopted external edit: {saved}"
    );
}
