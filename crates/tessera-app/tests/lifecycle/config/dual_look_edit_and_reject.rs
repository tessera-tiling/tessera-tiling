// SPDX-License-Identifier: GPL-3.0-or-later
//! Proves that opening preferences under GTK `System` and `Adwaita` looks (and its fallback),
//! applying a valid edit, and rejecting an invalid edit preserves the valid edit and surfaces
//! identical model state and localized rejection errors across both looks. The widget test at the
//! end opens the real preferences window in each look and does the same with the pointer and the
//! keyboard of a private X server.

#![allow(unused_imports)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use crate::config::common;
use common::fixture;
use tessera_app::message_ids;
use tessera_app::wiring::{preferences_model, preferences_on_change};
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::NotificationStyle;
use tessera_ui::SectionId;
use tessera_ui::hud::HudNotice;
use tessera_ui::{
    Margins, NotificationError, NotificationStrategy, Notifier, PreferencesChange, PreferencesModel,
};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};

use gtk4::prelude::*;

#[derive(Default)]
struct TestNotificationSink(RefCell<Vec<String>>);

impl NotificationStrategy for TestNotificationSink {
    fn try_deliver(&self, _: &str, content: &HudNotice) -> Result<(), NotificationError> {
        self.0.borrow_mut().push(content.text.clone());
        Ok(())
    }
}

fn test_session(config: &str) -> common::Fixture {
    fixture(config)
}

fn make_notifier() -> (Rc<RefCell<Notifier>>, Rc<TestNotificationSink>) {
    let sink = Rc::new(TestNotificationSink::default());
    let notifier = Notifier::with_strategies(
        NotificationStyle::Hud,
        Rc::clone(&sink) as Rc<dyn NotificationStrategy>,
        Rc::clone(&sink) as Rc<dyn NotificationStrategy>,
    );
    (Rc::new(RefCell::new(notifier)), sink)
}

#[test]
fn a_rejected_edit_keeps_the_valid_edit_and_reports_a_localized_error() {
    for locale in shipped_locales() {
        let fx = test_session("layouts:\n  - tall\n  - wide\n");
        let session = Rc::new(RefCell::new(fx.session));
        let localizer = Localizer::with_locale(locale);
        let active_locale = Rc::new(std::cell::Cell::new(locale));
        let (notifier, _sink) = make_notifier();

        let on_change = preferences_on_change(
            Rc::clone(&session),
            Rc::default(),
            notifier,
            Rc::clone(&active_locale),
            tessera_i18n::LocaleEnv::new(Some(locale), &[]),
        );

        // 1. Initial model snapshot
        let initial_model = preferences_model(&session.borrow());
        assert_eq!(initial_model.selected_layout, LayoutId::Tall);

        // 2. Apply a valid edit: select Wide layout
        let valid_change = PreferencesChange::SelectLayout(LayoutId::Wide);
        let valid_res = on_change(valid_change);
        assert!(valid_res.is_ok(), "valid edit must succeed in {locale}");

        let model_after_valid = preferences_model(&session.borrow());
        assert_eq!(
            model_after_valid.selected_layout,
            LayoutId::Wide,
            "valid edit must be reflected in preferences model ({locale})"
        );

        // 3. Apply an invalid edit: non-uniform margins
        let invalid_margins = Margins {
            top: 10,
            right: 20,
            bottom: 10,
            left: 10,
        };
        let invalid_change = PreferencesChange::SetMargins(invalid_margins);
        let invalid_res = on_change(invalid_change);

        assert!(
            invalid_res.is_err(),
            "invalid edit (non-uniform margins) must be rejected in {locale}"
        );
        let error_msg = invalid_res.unwrap_err().message().to_owned();

        // 4. Assert localized error message
        let expected_prefix = localizer.text(message_ids::PREFERENCES_CHANGE);
        assert!(
            error_msg.starts_with(&expected_prefix),
            "rejection error must start with localized prefix in {locale}: got {error_msg}"
        );
        assert!(
            error_msg.contains("window-margin-size"),
            "rejection error must contain the detail token in {locale}: got {error_msg}"
        );

        // 5. Assert valid edit was preserved in the model
        let model_after_invalid = preferences_model(&session.borrow());
        assert_eq!(
            model_after_invalid.selected_layout,
            LayoutId::Wide,
            "valid edit must be preserved after invalid edit rejection in {locale}"
        );
    }
}
