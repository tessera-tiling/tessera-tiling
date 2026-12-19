// SPDX-License-Identifier: GPL-3.0-or-later
//! The core build refuses `tessera layout new|check|watch`, which need the custom-layout
//! engine; `layout suggest` is free.

use rstest::rstest;
use tessera_app::Feature;
use tessera_app::cli::LayoutAction;
use tessera_app::cli::layout_cli;
use tessera_app::{CliMode, LicensePort, NoLicense, parse_args};
use tessera_app_test_support::assert_eq;
use tessera_i18n::ids;

#[rstest]
#[case::new(&["layout", "new", "grid"], LayoutAction::New { slug: "grid".into() })]
#[case::check(&["layout", "check", "a.js"], LayoutAction::Check { file: "a.js".into() })]
#[case::watch(&["layout", "watch", "a.js"], LayoutAction::Watch { file: "a.js".into() })]
fn the_core_build_refuses_every_custom_layout_command(
    #[case] words: &[&str],
    #[case] action: LayoutAction,
) {
    assert_eq!(
        parse_args(words.iter().copied()).expect("parses").mode,
        CliMode::Layout(action.clone())
    );
    let mut out = Vec::new();
    let error = layout_cli::run(&action, true, &mut out).expect_err("unavailable");
    assert_eq!(error.message_id(), ids::ERROR_COMMAND_UNAVAILABLE);
    assert_eq!(error.exit_code(), 1);
    assert!(out.is_empty());
}

#[rstest]
#[case::locked(tessera_app::uniform_state(tessera_ui::extension::FeatureGate::Locked))]
#[case::unknown_platform(tessera_app::uniform_state(
    tessera_ui::extension::FeatureGate::Unsupported
))]
fn without_a_licence_a_feature_is_unavailable(#[case] access: tessera_app::LicenseState) {
    let error = NoLicense
        .require(&access, Feature::CUSTOM_LAYOUTS)
        .expect_err("unavailable");
    assert_eq!(error.message_id(), ids::ERROR_COMMAND_UNAVAILABLE);
    assert_eq!(error.exit_code(), 1);
}
