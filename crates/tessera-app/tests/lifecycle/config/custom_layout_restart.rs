// SPDX-License-Identifier: GPL-3.0-or-later
//! A custom layout chosen for a monitor is in force again after a restart. A choice that
//! cannot be restored leaves the saved built-in layout and says so once.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use rstest::rstest;
use tessera_app::LicenseState;
use tessera_app::wiring::{App, StartupEnv, SystemClock};
use tessera_app_test_support::FakeCustomLayouts;
use tessera_app_test_support::extension::FakeLicense;
use tessera_backend::BackendRegistry;

/// Opens a session on the files of `fx`, with the scripts named `scripts`.
fn restart(
    fx: &Fixture,
    scripts: &'static [(&'static str, &'static str)],
    access: LicenseState,
) -> App {
    let factory: &'static Factory = Box::leak(Box::new(Factory(std::sync::Arc::clone(&fx.shared))));
    App::load_with_registry_and_env(
        fx.config.clone(),
        "en",
        &BackendRegistry::new().register(factory),
        Box::new(SystemClock),
        StartupEnv {
            extensions: tessera_app::Extensions::none()
                .with_license(FakeLicense(access))
                .with_custom_layouts(move || Box::new(FakeCustomLayouts::with_scripts(scripts))),
            ..StartupEnv::hermetic()
        },
    )
    .expect("the session opens")
    .0
}

/// A saved session in which the monitor in focus uses the script `spiral`.
fn saved_with_spiral(preferences: &str) -> Fixture {
    let mut fx = fixture(&format!("layouts: [tall, wide]\n{preferences}"));
    fx.session.with_feature_access(pro());
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(SPIRAL)));
    fx.handle(Input::Action("select-custom-spiral".into()))
        .expect("the custom layout applies");
    fx.write_scheduled_save();
    fx
}

const SPIRAL: &[(&str, &str)] = &[("spiral", "x")];

fn key_in_force(session: &App) -> Option<&str> {
    session
        .custom_layout_of(session.state().command_output())
        .map(|layout| layout.key.as_str())
}

fn notices(session: &mut App) -> Vec<String> {
    session
        .drain_feedback()
        .into_iter()
        .map(|notice| notice.text)
        .collect()
}

#[rstest]
#[case::both("true", "true")]
#[case::per_workspace("true", "false")]
#[case::per_monitor("false", "true")]
#[case::one_for_every_area("false", "false")]
fn the_custom_layout_is_in_force_after_a_restart(
    #[case] per_workspace: &str,
    #[case] per_output: &str,
) {
    let fx = saved_with_spiral(&format!(
        "per-workspace-layouts: {per_workspace}\nindependent-layouts-per-output: {per_output}\n"
    ));
    let mut restarted = restart(&fx, SPIRAL, pro());
    assert_eq!(key_in_force(&restarted), Some("spiral"));
    assert_eq!(notices(&mut restarted), Vec::<String>::new());
}

#[test]
fn a_built_in_layout_picked_later_is_the_one_restored() {
    let mut fx = saved_with_spiral("");
    fx.handle(Input::Action("select-wide-layout".into()))
        .unwrap();
    fx.handle(Input::Shutdown).unwrap();
    assert_eq!(key_in_force(&restart(&fx, SPIRAL, pro())), None);
}

#[test]
fn a_script_that_is_gone_leaves_the_built_in_layout_and_is_named_once() {
    let fx = saved_with_spiral("");
    let (mut restarted, log) = capture_logs("info", || restart(&fx, &[], pro()));
    assert_eq!(
        restarted.stored_custom_key(restarted.state().command_output()),
        None
    );
    assert!(log.contains("custom layout not restored"), "{log}");
    assert!(
        !log.contains("spiral"),
        "the name of the file stays out: {log}"
    );
    let notices = notices(&mut restarted);
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(notices[0].contains("spiral"), "{notices:?}");
}

/// The core reads the choice, not the scripts: a name without a script must not stay behind.
#[test]
fn a_script_that_is_gone_at_a_reload_leaves_no_name_behind() {
    let fx = saved_with_spiral("independent-layouts-per-output: true\n");
    let mut session = restart(&fx, SPIRAL, pro());
    assert_eq!(key_in_force(&session), Some("spiral"), "the setup");
    session.install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[])));
    session
        .handle(Input::Reload)
        .result
        .expect("the reload runs");
    assert!(session.state().policy.custom_layouts, "Pro is still on");
    assert_eq!(
        session.stored_custom_key(session.state().command_output()),
        None
    );
    assert!(session.state().custom_layout_keys().is_empty());
}

#[test]
fn a_session_without_pro_says_so_once_and_resumes_the_choice_with_pro() {
    let fx = saved_with_spiral("");
    let mut restarted = restart(&fx, SPIRAL, free());
    assert_eq!(key_in_force(&restarted), None);
    assert_eq!(notices(&mut restarted).len(), 1);

    restarted.with_feature_access(pro());
    assert_eq!(key_in_force(&restarted), Some("spiral"));
}

#[test]
fn restoring_layouts_turned_off_restores_no_custom_layout() {
    let fx = saved_with_spiral(
        "per-workspace-layouts: false\nindependent-layouts-per-output: true\nrestore-layouts-on-launch: false\n",
    );
    assert_eq!(key_in_force(&restart(&fx, SPIRAL, pro())), None);
}

#[rstest]
#[case::command(Input::Command(tessera_core::Command::SelectLayout(
    tessera_core::layout::LayoutId::Tall
)))]
#[case::tray(Input::Tray(tessera_ui::tray::TrayAction::SelectLayout(
    tessera_core::layout::LayoutId::Tall
)))]
#[case::preferences(Input::Preferences(tessera_ui::PreferencesChange::SelectLayout(
    tessera_core::layout::LayoutId::Tall
)))]
fn review_the_built_in_layout_under_the_custom_one_is_restored(#[case] input: Input) {
    let mut fx = saved_with_spiral("");
    fx.handle(input).unwrap();
    assert_eq!(key_in_force(&fx.session), None);
    fx.handle(Input::Shutdown).unwrap();
    assert_eq!(key_in_force(&restart(&fx, SPIRAL, pro())), None);
}

#[test]
fn review_a_custom_layout_of_a_monitor_is_in_force_when_the_arrangement_returns() {
    use tessera_core::{ArrangementMode, Command};
    let mut fx = saved_with_spiral("independent-layouts-per-output: true\n");
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::Shared,
    )))
    .unwrap();
    fx.handle(Input::Shutdown).unwrap();
    let mut restarted = restart(&fx, SPIRAL, pro());
    restarted
        .handle(Input::Command(Command::SelectArrangement(
            ArrangementMode::IndependentPerOutput,
        )))
        .result
        .unwrap();
    assert_eq!(
        restarted
            .stored_custom_key(restarted.state().command_output())
            .as_deref(),
        Some("spiral")
    );
    assert_eq!(key_in_force(&restarted), Some("spiral"));
}
