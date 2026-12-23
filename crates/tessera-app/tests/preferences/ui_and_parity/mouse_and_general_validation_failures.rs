// SPDX-License-Identifier: GPL-3.0-or-later
use super::mouse_and_general_validation_parity::{
    CONFIG, LOCALES, assert_localized, assert_speaks_both_languages, break_saving, open,
};
use crate::ui_and_parity::common::{InterfaceLanguage, apply_change};
use std::cell::RefCell;
use std::rc::Rc;
use tessera_app::message_ids;
use tessera_app::wiring::{Input, Reply, apply_language, preferences_model};
use tessera_i18n::Localizer;
use tessera_settings::{NotificationStyle, WindowDecorations};
use tessera_ui::preferences::DecorationsSupport;
use tessera_ui::{Margins, PreferencesChange};

#[test]
fn a_failed_save_is_localized_and_keeps_the_model_for_every_persisted_control() {
    let changes = [
        PreferencesChange::SetNotifyNewVersion(true),
        PreferencesChange::SetMouseFollowsFocus(false),
        PreferencesChange::SetFocusFollowsMouse(true),
        PreferencesChange::SetMouseSwapsWindows(true),
        PreferencesChange::SetMouseResizesWindows(true),
        PreferencesChange::SetNotificationStyle(NotificationStyle::Hud),
        PreferencesChange::SetWindowDecorations(WindowDecorations::HideTiled),
        PreferencesChange::SetLanguage(Some("pt-BR")),
    ];
    for locale in LOCALES {
        for change in &changes {
            let mut open = open(locale, CONFIG);
            let confirmed = open.session.config().clone();
            let model = preferences_model(&open.session);
            let runtime = open.session.state().policy.focus_follows_mouse;
            break_saving(&open.path);
            let error = apply_change(&mut open.session, change.clone())
                .expect_err("a save over a directory must fail");
            assert_eq!(error.message_id(), message_ids::CONFIG_SAVE, "{change:?}");
            assert_speaks_both_languages(&error);
            assert_localized(&error, locale);
            assert_eq!(open.session.config(), &confirmed, "{locale} {change:?}");
            let after = preferences_model(&open.session);
            assert_eq!(
                after.general, model.general,
                "{locale} {change:?}: General pane"
            );
            assert_eq!(after.mouse, model.mouse, "{locale} {change:?}: Mouse pane");
            assert_eq!(
                open.session.state().policy.focus_follows_mouse,
                runtime,
                "{locale} {change:?}: running state"
            );
        }
    }
}

#[test]
fn a_failed_language_save_does_not_switch_the_interface() {
    let interface = InterfaceLanguage::watched();
    for locale in LOCALES {
        let _ = tessera_app::switch_language("en");
        let open = open(locale, CONFIG);
        let confirmed = open.session.config().clone();
        break_saving(&open.path);
        let session = Rc::new(RefCell::new(open.session));
        let handled = apply_language(&session, Some("pt-BR"), &tessera_i18n::LocaleEnv::default());
        let error = handled.result.expect_err("the save fails");
        assert_eq!(error.message_id(), message_ids::CONFIG_SAVE);
        assert_speaks_both_languages(&error);
        assert_eq!(interface.get(), Some("en"), "{locale}: interface kept");
        assert_eq!(session.borrow().config(), &confirmed);
        assert_eq!(preferences_model(&session.borrow()).general.language, None);
    }
}

#[test]
fn a_failed_tiling_save_is_reported_localized_and_keeps_the_toggle() {
    let mut texts = Vec::new();
    for locale in LOCALES {
        let mut open = open(locale, CONFIG);
        break_saving(&open.path);
        let handled = open.session.handle(Input::Action(
            tessera_core::actions::ids::TOGGLE_TILING.to_owned(),
        ));
        assert!(
            matches!(handled.result, Ok(Reply::Applied)),
            "{:?}",
            handled.result
        );
        assert!(
            !open.session.state().policy.tiling_enabled,
            "the toggle is kept"
        );
        let prefix = Localizer::with_locale(locale).text(message_ids::CONFIG_SAVE);
        assert!(
            handled
                .feedback
                .iter()
                .any(|line| line.text.starts_with(&prefix)),
            "{locale}: no localized save failure in {:?}",
            handled.feedback
        );
        texts.push(prefix);
    }
    assert_ne!(texts[0], texts[1], "the save failure is not translated");
}

#[test]
fn an_unavailable_decorations_capability_is_declared_not_hidden() {
    for locale in LOCALES {
        let open = open(locale, CONFIG);
        assert_eq!(
            preferences_model(&open.session).general.decorations_support,
            DecorationsSupport::Unsupported,
            "{locale}"
        );
    }
}

#[test]
fn a_refused_change_is_localized_and_preserves_config_and_file() {
    for locale in LOCALES {
        let mut open = open(locale, CONFIG);
        let confirmed = open.session.config().clone();
        let saved = std::fs::read_to_string(&open.path).expect("read configuration");
        let refused = apply_change(
            &mut open.session,
            PreferencesChange::SetMargins(Margins {
                top: 10,
                right: 20,
                bottom: 10,
                left: 10,
            }),
        )
        .expect_err("non-uniform margins are refused");
        assert_localized(&refused, locale);
        assert_eq!(
            open.session.config(),
            &confirmed,
            "{locale}: config untouched"
        );
        assert_eq!(
            std::fs::read_to_string(&open.path).expect("read configuration"),
            saved,
            "{locale}: file untouched"
        );
    }
}
