// SPDX-License-Identifier: GPL-3.0-or-later
//! The language of the controller once its configuration is read,
//! through the one function `run_mode_with_ui_config` calls: the session localizer
//! must follow `TESSERA_LANG`, then the `language` preference, then the POSIX
//! variables.

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::env;
use common::*;

use tessera_app::wiring::apply_configured_language;
use tessera_app::{AppError, ProcessLanguage, fatal_message, message_ids};
use tessera_i18n::Localizer;

/// A session over a configuration that stores `language`.
fn session_speaking(language: &str) -> Fixture {
    fixture(&format!("layouts:\n  - tall\nlanguage: {language}\n"))
}

#[test]
fn the_preference_sets_the_session_language_below_tessera_lang() {
    let mut fx = session_speaking("pt-BR");
    assert_eq!(fx.session.localizer().locale(), "en");

    let (applied, _) = apply_configured_language(&mut fx.session, &env(&[("LANG", "en_US.UTF-8")]));

    assert_eq!(applied.locale(), "pt-BR");
    assert_eq!(fx.session.localizer().locale(), "pt-BR");
}

#[test]
fn tessera_lang_overrides_the_preference() {
    let mut fx = session_speaking("pt-BR");
    // Start from the other language, so only the call can bring it to `en`.
    fx.session
        .handle(Input::Language("pt-BR".into()))
        .result
        .unwrap();

    let (applied, _) = apply_configured_language(
        &mut fx.session,
        &env(&[("TESSERA_LANG", "en"), ("LANG", "pt_BR.UTF-8")]),
    );

    assert_eq!(applied.locale(), "en");
    assert_eq!(fx.session.localizer().locale(), "en");
}

/// `TESSERA_LANG=auto` is not an override: the preference answers.
#[test]
fn tessera_lang_auto_leaves_the_preference_in_charge() {
    let mut fx = session_speaking("pt-BR");

    let (applied, _) = apply_configured_language(
        &mut fx.session,
        &env(&[("TESSERA_LANG", "auto"), ("LANG", "en_US.UTF-8")]),
    );

    assert_eq!(applied.locale(), "pt-BR");
    assert_eq!(fx.session.localizer().locale(), "pt-BR");
}

#[test]
fn an_unknown_preference_falls_through_to_the_environment() {
    let mut fx = session_speaking("xx");

    let (applied, _) =
        apply_configured_language(&mut fx.session, &env(&[("LC_ALL", "pt_BR.UTF-8")]));

    assert_eq!(applied.locale(), "pt-BR");
    assert_eq!(fx.session.localizer().locale(), "pt-BR");
}

#[test]
fn the_ui_localizer_is_pinned_to_the_same_answer() {
    let interface = InterfaceLanguage::watched();
    let mut fx = session_speaking("pt-BR");

    let _ = apply_configured_language(&mut fx.session, &env(&[("LANG", "en_US.UTF-8")]));

    assert_eq!(interface.get(), Some("pt-BR"));
}

#[test]
fn a_fatal_error_after_the_configuration_speaks_the_configured_language() {
    let mut fx = session_speaking("pt-BR");
    let error = AppError::with_detail(message_ids::GTK, "1");
    let language = ProcessLanguage::default();
    language.follow_switches();

    let _ = apply_configured_language(&mut fx.session, &env(&[("LANG", "en_US.UTF-8")]));

    assert_eq!(
        fatal_message(&error, &language),
        error.render(&Localizer::with_locale("pt-BR"))
    );
}
