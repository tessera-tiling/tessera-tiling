// SPDX-License-Identifier: Elastic-2.0
//! A custom layout chosen with Pro is suspended, not forgotten, when Pro goes
//! away, and resumes when it comes back.

use std::path::Path;

#[cfg(any(target_os = "linux", target_os = "macos"))]
use crate::wiring_license::{TEST_TRUST, VALID};
use tessera_app::wiring::{App, Input};
#[cfg(any(target_os = "linux", target_os = "macos"))]
use tessera_app::wiring::{StartupEnv, SystemClock};
use tessera_app_test_support::{ISOLATED_FACTORY, assert_eq};
#[cfg(any(target_os = "linux", target_os = "macos"))]
use tessera_backend::BackendRegistry;
use tessera_i18n::ids;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use tessera_pro::LicenseSource;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::custom_layout::{CustomLayoutHost, default_evaluator};

fn pro() -> FeatureAccess {
    FeatureAccess::offered(ProStatus::Licensed { holder: None })
}

fn free() -> FeatureAccess {
    FeatureAccess::offered(ProStatus::Free(FreeReason::Absent))
}

/// A Pro session over `layouts/spiral.js` with that layout chosen.
fn spiral_session(dir: &Path) -> App {
    let config = dir.join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n  - wide\n").unwrap();
    std::fs::create_dir(dir.join("layouts")).unwrap();
    std::fs::write(dir.join("layouts/spiral.js"), "function layout() {}").unwrap();
    let mut app =
        tessera_app_test_support::harness::session::scripted_session(config, &ISOLATED_FACTORY);
    app.install_custom_layouts(Box::new(CustomLayoutHost::new(default_evaluator(), None)));
    app.with_feature_access(crate::session::uniform(&pro()));
    app.handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    app.drain_feedback();
    app
}

fn active_key(app: &App) -> Option<String> {
    app.custom_layout_of(app.state().command_output())
        .map(|layout| layout.key.clone())
}

fn feedback(app: &mut App) -> Vec<String> {
    app.drain_feedback()
        .into_iter()
        .map(|notice| notice.text)
        .collect()
}

#[test]
fn losing_pro_suspends_the_custom_layout_and_says_so_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = spiral_session(dir.path());

    app.with_feature_access(crate::session::uniform(&free()));
    assert_eq!(active_key(&app), None);
    assert_eq!(
        app.stored_custom_key(app.state().command_output()),
        Some("spiral".to_owned())
    );
    let suspended = app.localizer().text(ids::UI_PRO_ENDED);
    assert_eq!(feedback(&mut app), vec![suspended]);

    // Another re-resolution without Pro is no new transition.
    app.with_feature_access(crate::session::uniform(&free()));
    assert_eq!(feedback(&mut app), Vec::<String>::new());
}

#[test]
fn losing_pro_without_a_custom_layout_also_says_it_ended() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = spiral_session(dir.path());
    app.handle(Input::Action("select-tall-layout".into()))
        .result
        .unwrap();
    app.drain_feedback();

    app.with_feature_access(crate::session::uniform(&free()));
    let notice = app.localizer().text(ids::UI_PRO_ENDED);
    assert_eq!(feedback(&mut app), vec![notice]);
}

#[test]
fn regaining_pro_resumes_the_suspended_custom_layout() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = spiral_session(dir.path());
    app.with_feature_access(crate::session::uniform(&free()));

    app.with_feature_access(crate::session::uniform(&pro()));
    assert_eq!(active_key(&app), Some("spiral".to_owned()));
}

#[test]
fn an_unknown_platform_hides_the_custom_layout_and_refuses_selecting_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = spiral_session(dir.path());

    app.with_feature_access(crate::session::uniform(&FeatureAccess::unknown_platform()));
    assert_eq!(active_key(&app), None);
    assert_eq!(
        app.handle(Input::Action("select-custom-spiral".into()))
            .result
            .unwrap_err()
            .message_id(),
        ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE
    );
    assert_eq!(
        app.stored_custom_key(app.state().command_output()),
        Some("spiral".to_owned())
    );
}

#[test]
fn a_reload_while_suspended_keeps_the_choice_for_a_later_activation() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = spiral_session(dir.path());
    app.with_feature_access(crate::session::uniform(&free()));

    app.handle(Input::Reload).result.unwrap();
    assert_eq!(active_key(&app), None);
    assert_eq!(
        app.stored_custom_key(app.state().command_output()),
        Some("spiral".to_owned())
    );

    app.with_feature_access(crate::session::uniform(&pro()));
    assert_eq!(active_key(&app), Some("spiral".to_owned()));
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_reload_with_pro_selects_the_custom_layout_again() {
    let dir = tempfile::tempdir().unwrap();
    let license = dir.path().join("license.key");
    std::fs::write(&license, VALID).unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n").unwrap();
    std::fs::create_dir(dir.path().join("layouts")).unwrap();
    std::fs::write(dir.path().join("layouts/spiral.js"), "function layout() {}").unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (mut app, _) = App::load_with_registry_and_env(
        config,
        "en",
        &registry,
        Box::new(SystemClock),
        StartupEnv {
            extensions: tessera_pro::extensions().with_license(tessera_pro::ProLicense::new(
                LicenseSource {
                    path: Some(license),
                    trusted: &TEST_TRUST,
                    seats: Some(crate::seat_fakes::seated()),
                },
            )),
            ..StartupEnv::hermetic()
        },
    )
    .unwrap();
    app.handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();

    app.handle(Input::Reload).result.unwrap();
    assert_eq!(active_key(&app), Some("spiral".to_owned()));
}

#[test]
fn regaining_pro_after_the_script_was_deleted_clears_to_native() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = spiral_session(dir.path());
    app.with_feature_access(crate::session::uniform(&free()));
    std::fs::remove_file(dir.path().join("layouts/spiral.js")).unwrap();
    app.refresh_custom_layouts();

    app.with_feature_access(crate::session::uniform(&pro()));
    assert_eq!(active_key(&app), None);
    assert_eq!(app.stored_custom_key(app.state().command_output()), None);
}

#[test]
fn selecting_a_native_layout_replaces_the_suspended_choice() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = spiral_session(dir.path());
    app.with_feature_access(crate::session::uniform(&free()));

    app.handle(Input::Action("select-wide-layout".into()))
        .result
        .unwrap();
    assert_eq!(app.stored_custom_key(app.state().command_output()), None);
    app.with_feature_access(crate::session::uniform(&pro()));
    assert_eq!(active_key(&app), None);
}
