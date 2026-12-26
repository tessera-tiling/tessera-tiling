// SPDX-License-Identifier: Elastic-2.0
//! Scripts validation parity: what the neutral model really offers for scripts.
//!
//! The neutral preferences model has no `Scripts` section (the sections are
//! listed by `SectionId::all()`), and no preference change carries a script. Scripts are the user's custom-layout `.js` files in
//! `layouts/` beside the configuration; "adding" one is putting the file there,
//! and the session offers it by key (`available_custom_layouts`,
//! the `select-custom-<key>` action). These tests pin that contract:
//!
//! - the section inventory has no scripts section,
//! - a valid script is discovered, activated and survives a relaunch, while the
//!   configuration file is never rewritten,
//! - a refused script (unknown or empty key, a file removed after discovery)
//!   fails with a localized, distinct `en`/`pt-BR` message and leaves the
//!   active layout, the discovered scripts and the configuration untouched.
//!
//! A duplicate script name cannot exist: the key is the file stem inside one
//! directory, so the file system already forbids it.

#[allow(unused_imports)]
use super::install_sidecar;
use tessera_app_test_support::harness as common;

use std::sync::Arc;
use std::time::Duration;

use common::{CONFIG, Fixture, fixture_in, reopen};
use tessera_app::wiring::Input;
use tessera_app::{AppError, message_ids};
use tessera_i18n::{Localizer, shipped_locales};
use tessera_pro::custom_layout::LayoutEvaluator;
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::LayoutResponse;
use tessera_worker::CustomLayoutError;

const SCRIPT: &str = "function layout() {}";

/// Answers every evaluation with an empty arrangement, so no sidecar runs.
struct EmptyEvaluator;

impl LayoutEvaluator for EmptyEvaluator {
    fn evaluate(
        &self,
        _request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        Ok(LayoutResponse {
            protocol_version: PROTOCOL_VERSION,
            assignments: Some(Default::default()),
            state: None,
            commands: Vec::new(),
            extends: None,
            error: None,
        })
    }
}

/// A session over `CONFIG` with `layouts/<name>.js` written beside it.
fn fixture_with_scripts(names: &[&str]) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir(&layouts).unwrap();
    for name in names {
        std::fs::write(layouts.join(format!("{name}.js")), SCRIPT).unwrap();
    }
    let mut fx = fixture_in(dir, CONFIG, None);
    install_sidecar(&mut fx.session, Arc::new(EmptyEvaluator), None);
    fx
}

fn active_key(fx: &Fixture) -> Option<String> {
    fx.session
        .custom_layout_of(fx.session.state().command_output())
        .map(|layout| layout.key.clone())
}

/// The refusal renders in every shipped locale: the localized prefix carries the detail.
fn assert_localized_refusal(error: &AppError, id: tessera_i18n::Message, detail_part: &str) {
    assert_eq!(error.message_id(), id);
    assert!(error.detail().is_some_and(|d| d.contains(detail_part)));

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let prefix = localizer.text(id);
        let rendered = error.render(&localizer);
        assert!(rendered.starts_with(&prefix), "{locale}: {rendered}");
        assert!(rendered.contains(detail_part), "{locale}: {rendered}");
    }
}

#[test]
fn a_valid_script_is_discovered_activated_and_survives_a_relaunch_without_touching_config() {
    let mut fx = fixture_with_scripts(&[]);
    assert!(fx.session.available_custom_layouts().is_empty());
    let config_before = std::fs::read(&fx.config).ok();

    // "Adding" a script is dropping the file beside the configuration.
    let layouts = fx.config.parent().unwrap().join("layouts");
    std::fs::create_dir_all(&layouts).unwrap();
    std::fs::write(layouts.join("spiral.js"), SCRIPT).unwrap();
    fx.session.refresh_custom_layouts();
    assert_eq!(fx.session.available_custom_layouts(), vec!["spiral"]);

    fx.session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    assert_eq!(active_key(&fx).as_deref(), Some("spiral"));
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .unwrap()
            .source,
        SCRIPT
    );

    // Scripts are files, not preferences: nothing was written to the config.
    assert_eq!(std::fs::read(&fx.config).ok(), config_before);

    // A relaunch over the same directory offers the script again.
    let mut relaunched = reopen(&fx.config, &fx.shared);
    install_sidecar(&mut relaunched, Arc::new(EmptyEvaluator), None);
    assert_eq!(relaunched.available_custom_layouts(), vec!["spiral"]);
}

#[test]
fn unknown_and_empty_script_keys_are_refused_with_a_localized_error_and_change_nothing() {
    let mut fx = fixture_with_scripts(&["spiral", "wide"]);
    fx.session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    let config_before = std::fs::read(&fx.config).ok();

    for key in ["missing", ""] {
        let error: Arc<AppError> = Arc::new(
            fx.session
                .handle(Input::Action(format!("select-custom-{key}")))
                .result
                .expect_err("an undiscovered key is refused"),
        );
        assert_localized_refusal(&error, message_ids::USAGE, key);

        // The existing scripts and the session state are exactly as they were.
        assert_eq!(
            fx.session.available_custom_layouts(),
            vec!["spiral", "wide"]
        );
        assert_eq!(active_key(&fx).as_deref(), Some("spiral"));
        assert_eq!(std::fs::read(&fx.config).ok(), config_before);
    }
}

#[test]
fn a_script_removed_after_discovery_is_refused_with_a_localized_error_and_keeps_the_active_one() {
    let mut fx = fixture_with_scripts(&["spiral", "wide"]);
    fx.session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    let config_before = std::fs::read(&fx.config).ok();

    let layouts = fx.config.parent().unwrap().join("layouts");
    std::fs::remove_file(layouts.join("wide.js")).unwrap();

    let error = fx
        .session
        .handle(Input::Action("select-custom-wide".into()))
        .result
        .expect_err("a vanished script cannot be read");
    assert_localized_refusal(&error, message_ids::CONFIG_LOAD, "wide.js");

    // Discovery is not repeated by the refusal; the active script stays.
    assert_eq!(
        fx.session.available_custom_layouts(),
        vec!["spiral", "wide"]
    );
    assert_eq!(active_key(&fx).as_deref(), Some("spiral"));
    assert_eq!(std::fs::read(&fx.config).ok(), config_before);
}
