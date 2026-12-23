// SPDX-License-Identifier: GPL-3.0-or-later
//! Pro features refuse every entry point unless the session's access says
//! `Available`; free commands never ask.

use super::*;
use tessera_i18n::{Message, ids as message_ids};
use tessera_ui::tray::TrayAction;

/// A session over a `layouts/spiral.js` script, with `access` in force.
fn gated(access: tessera_app::LicenseState) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir(&layouts).unwrap();
    std::fs::write(layouts.join("spiral.js"), "function layout() {}").unwrap();
    let mut fx = fixture_in(dir, CONFIG, Some(snapshot()));
    fx.session.with_feature_access(access);
    fx
}

fn select_custom_action() -> Input {
    Input::Action(format!(
        "{}spiral",
        tessera_core::actions::CUSTOM_LAYOUT_ACTION_PREFIX
    ))
}

fn refused_with(result: Result<Reply, tessera_app::AppError>) -> Message {
    result
        .expect_err("a Pro feature without access is refused")
        .message_id()
}

#[test]
fn a_free_session_refuses_a_custom_layout_from_the_tray_and_by_action_id() {
    let mut fx = gated(free());

    let tray = fx.handle(Input::Tray(TrayAction::SelectCustomLayout("spiral".into())));
    assert_eq!(refused_with(tray), message_ids::ERROR_PRO_REQUIRED);
    // The Preferences layout row and `tessera do` both send the action id.
    assert_eq!(
        refused_with(fx.handle(select_custom_action())),
        message_ids::ERROR_PRO_REQUIRED
    );
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
    assert!(
        fx.shared
            .take()
            .iter()
            .all(|entry| !entry.starts_with("geometry:"))
    );
}

/// A session that loads the saved preset `desk` from its configuration.
const CONFIG_WITH_PRESET: &str = "layouts:\n  - tall\n  - wide\npresets:\n  desk:\n    layout: wide\n    main_pane_ratio: 0.6\n    main_pane_count: 1\n";

#[test]
fn the_core_build_refuses_saving_and_applying_presets_but_deletes_them() {
    let mut fx = fixture_with(CONFIG_WITH_PRESET, Some(snapshot()));
    assert!(fx.session.state().presets.get("desk").is_some());
    for id in ["save-preset-other", "apply-preset-desk"] {
        assert_eq!(
            refused_with(fx.handle(Input::Action(id.into()))),
            message_ids::ERROR_COMMAND_UNAVAILABLE,
            "{id}"
        );
    }
    assert!(fx.session.state().presets.get("other").is_none());
    fx.handle(Input::Action("delete-preset-desk".into()))
        .unwrap();
    assert!(fx.session.state().presets.is_empty());
}

#[test]
fn an_unknown_platform_refuses_a_custom_layout_as_unavailable() {
    let mut fx = gated(tessera_app::uniform_state(
        tessera_ui::extension::FeatureGate::Unsupported,
    ));

    assert_eq!(
        fx.session
            .handle(Input::Action("select-custom-spiral".into()))
            .result
            .expect_err("custom layouts are unavailable")
            .message_id(),
        message_ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE
    );
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
}
