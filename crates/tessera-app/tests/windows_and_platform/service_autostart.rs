// SPDX-License-Identifier: GPL-3.0-or-later
//! The command line words an autostart failure: opt-in refused by the filesystem or by an
//! unreachable session bus is localized in every shipped language and leaves the session
//! operable. The mechanism itself is tested in `tessera-ui-platform-freedesktop`.

use std::path::Path;

use tessera_app::AppError;
use tessera_app::cli::service_cli::shipped;
use tessera_ui_linux_test_support::freedesktop::FakeServiceManager;
use tessera_ui_platform_freedesktop::autostart::{ServiceError, set_autostart_enabled};

#[allow(unused_imports)]
use crate::service_manager_fake;

use service_manager_fake::paths;

/// Renders `error` through the catalog of `locale`.
fn render_in(error: &AppError, locale: &str) -> String {
    error.render(&tessera_i18n::Localizer::with_locale(locale))
}

#[test]
fn n0_autostart_failures_are_localized_in_en_and_pt_br_and_leave_the_session_operable() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let desktop = temp
        .path()
        .join("autostart")
        .join(tessera_app::AUTOSTART_ENTRY);
    let exe = Path::new("/usr/bin/tessera");
    let manager = FakeServiceManager::default();

    // An entry slot that is not a regular file makes opt-in fail without a permission prompt.
    std::fs::create_dir_all(&desktop).unwrap();
    let blocked = AppError::from(
        set_autostart_enabled(true, &paths(&unit, exe), &shipped(), &manager).unwrap_err(),
    );
    // A session bus that cannot be reached is the other unavailable case.
    let unreachable = FakeServiceManager::with_query(Err(ServiceError::Detail(
        "Failed to connect to bus".into(),
    )));
    let other = tempfile::tempdir().unwrap();
    let other_unit = other.path().join("systemd/user/tessera.service");
    let unavailable = AppError::from(
        set_autostart_enabled(true, &paths(&other_unit, exe), &shipped(), &unreachable)
            .unwrap_err(),
    );

    for error in [&blocked, &unavailable] {
        let english = render_in(error, "en");
        let portuguese = render_in(error, "pt-BR");
        for text in [&english, &portuguese] {
            assert!(!text.is_empty());
            assert!(
                !text.contains(error.message_id().as_str()),
                "no raw catalog key in {text:?}"
            );
        }
        assert_ne!(english, portuguese, "en and pt-BR prose must differ");
    }
    assert!(!other_unit.exists() && unreachable.executed.borrow().is_empty());
    assert!(
        manager.executed.borrow().is_empty(),
        "nothing ran after the blocked opt-in"
    );

    // The session keeps working: once the slot is clear, opt-in and opt-out succeed.
    std::fs::remove_dir_all(&desktop).unwrap();
    set_autostart_enabled(true, &paths(&unit, exe), &shipped(), &manager).unwrap();
    assert!(desktop.is_file());
    set_autostart_enabled(false, &paths(&unit, exe), &shipped(), &manager).unwrap();
    assert!(!desktop.exists());
}
