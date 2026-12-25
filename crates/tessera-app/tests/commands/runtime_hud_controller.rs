// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;
use std::rc::Rc;
use tessera_app::message_ids;
use tessera_app::runtime::hud_controller::*;
use tessera_app::wiring::Announcement;
use tessera_app_test_support::harness::session::session_with_config;
use tessera_core::layout::LayoutId;
use tessera_i18n::{LocaleChoice, Localizer};
use tessera_settings::NotificationStyle;
use tessera_ui::hud::HudNotice;
use tessera_ui::notification::{NotificationError, NotificationStrategy};
use tessera_ui::preferences::scope_output_label;
use tessera_ui::{APP_NAME, Notifier};

type LogEntries = Rc<RefCell<Vec<(String, String)>>>;

struct TestStrategy {
    shown: LogEntries,
    fails: bool,
}

impl TestStrategy {
    fn new() -> (Rc<Self>, LogEntries) {
        let shown = Rc::new(RefCell::new(Vec::new()));
        (
            Rc::new(Self {
                shown: Rc::clone(&shown),
                fails: false,
            }),
            shown,
        )
    }

    fn failing() -> (Rc<Self>, LogEntries) {
        let shown = Rc::new(RefCell::new(Vec::new()));
        (
            Rc::new(Self {
                shown: Rc::clone(&shown),
                fails: true,
            }),
            shown,
        )
    }
}

impl NotificationStrategy for TestStrategy {
    fn try_deliver(&self, title: &str, content: &HudNotice) -> Result<(), NotificationError> {
        if self.fails {
            return Err(NotificationError::DeliveryFailed("down".to_owned()));
        }
        self.shown
            .borrow_mut()
            .push((title.to_string(), content.text.clone()));
        Ok(())
    }
}

#[derive(Clone, Default)]
struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn logged(
    localizer: &Localizer,
    result: Result<Option<NotificationError>, NotificationError>,
) -> String {
    let buffer = Captured::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, || report_delivery(localizer, result));
    String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap()
}

fn language_override_log(choice: &LocaleChoice) -> String {
    let buffer = Captured::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        report_language_override(&Localizer::with_locale("en"), choice);
    });
    String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap()
}

#[test]
fn a_rejected_language_override_is_logged_as_an_error_and_nothing_else_is() {
    let accepted = LocaleChoice {
        locale: "en",
        rejected_override: None,
    };
    assert_eq!(language_override_log(&accepted), "");

    let rejected = LocaleChoice {
        locale: "en",
        rejected_override: Some("xx-YY".to_owned()),
    };
    let log = language_override_log(&rejected);
    assert!(log.contains(" ERROR "), "{log}");
    assert!(
        log.contains(message_ids::LANGUAGE_OVERRIDE.as_str()),
        "{log}"
    );
    assert!(log.contains("xx-YY"), "{log}");
}

#[test]
fn report_delivery_is_silent_on_direct_success() {
    assert_eq!(logged(&Localizer::with_locale("en"), Ok(None)), "");
}

/// The failure is worded by the localizer the caller holds, not by a
/// process language: a pt-BR reader gets the pt-BR sentence in the log.
#[test]
fn report_delivery_warns_on_fallback_and_errors_on_failure_in_the_callers_language() {
    let pt = Localizer::with_locale("pt-BR");
    let english = Localizer::with_locale("en");

    let system_err = NotificationError::DeliveryFailed("d-bus unavailable".into());
    assert_ne!(system_err.text(&pt), system_err.text(&english));
    let warn = logged(&pt, Ok(Some(system_err.clone())));
    assert!(warn.contains(" WARN "), "{warn}");
    assert!(warn.contains(system_err.message_id().as_str()), "{warn}");
    assert!(warn.contains(&system_err.text(&pt)), "{warn}");

    let fatal_err = NotificationError::HudUnavailable;
    assert_ne!(fatal_err.text(&pt), fatal_err.text(&english));
    let error = logged(&pt, Err(fatal_err.clone()));
    assert!(error.contains(" ERROR "), "{error}");
    assert!(error.contains(fatal_err.message_id().as_str()), "{error}");
    assert!(error.contains(&fatal_err.text(&pt)), "{error}");
}

#[test]
fn show_feedback_dispatches_messages_and_falls_back_cleanly() {
    let (system, system_shown) = TestStrategy::failing();
    let (hud, hud_shown) = TestStrategy::new();

    let notifier = Notifier::with_strategies(NotificationStyle::System, system, hud);
    show_feedback(
        &notifier,
        &Localizer::with_locale("en"),
        ["hello", "world"]
            .map(|text| {
                tessera_ui::hud::HudNotice::told(tessera_ui::toolkit::component::Level::Info, text)
            })
            .to_vec(),
    );

    assert!(system_shown.borrow().is_empty());
    assert_eq!(
        *hud_shown.borrow(),
        [
            (APP_NAME.to_string(), "hello".to_string()),
            (APP_NAME.to_string(), "world".to_string()),
        ]
    );
}

/// Scope and arrangement announcements are rendered from localized catalog
/// entries before reaching the notifier.
#[test]
fn announce_names_the_scope_and_the_arrangement_that_were_chosen() {
    use tessera_ui::preferences::ArrangementChoice;

    let (_dir, session) = session_with_config("");
    let announced = |localizer: &Localizer, announcement: Announcement| {
        let (system, system_shown) = TestStrategy::new();
        let (hud, _hud_shown) = TestStrategy::new();
        let notifier = Notifier::with_strategies(NotificationStyle::System, system, hud);
        announce(&notifier, localizer, &session, announcement);
        let shown = system_shown.borrow();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].0, APP_NAME);
        shown[0].1.clone()
    };

    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let all_outputs = localizer.text("ui-action-scope-all-outputs");
        let all = announced(&localizer, Announcement::Scope(None));
        assert_eq!(
            all,
            localizer.text_with_pairs(
                tessera_ui::hud::HudMessage::ScopeChanged(&all_outputs)
                    .message()
                    .as_str(),
                &[("name", all_outputs.clone())]
            ),
            "{locale}"
        );

        let output = "DP-1".to_owned();
        let one = announced(&localizer, Announcement::Scope(Some(output.clone())));
        let output_label = scope_output_label(&localizer, &output);
        assert_eq!(
            one,
            localizer.text_with_pairs(
                tessera_ui::hud::HudMessage::ScopeChanged(&output_label)
                    .message()
                    .as_str(),
                &[("name", output_label)]
            ),
            "{locale}"
        );

        for (choice, catalog_id) in [
            (ArrangementChoice::Shared, "ui-action-arrangement-shared"),
            (
                ArrangementChoice::IndependentPerOutput,
                "ui-action-arrangement-independent",
            ),
        ] {
            let name = localizer.text(catalog_id);
            assert_eq!(
                announced(&localizer, Announcement::Arrangement(choice)),
                localizer.text_with_pairs(
                    tessera_ui::hud::HudMessage::ArrangementChanged(&name)
                        .message()
                        .as_str(),
                    &[("name", name)]
                ),
                "{locale}"
            );
        }
    }
}

#[test]
fn announce_routes_through_notifier() {
    let (system, system_shown) = TestStrategy::new();
    let (hud, hud_shown) = TestStrategy::new();

    let notifier = Notifier::with_strategies(NotificationStyle::System, system, hud);
    let localizer = Localizer::with_locale("en");
    let (_dir, session) = session_with_config("");

    announce(
        &notifier,
        &localizer,
        &session,
        Announcement::Layout(LayoutId::Tall),
    );
    assert_eq!(system_shown.borrow().len(), 1);
    assert!(hud_shown.borrow().is_empty());
}

#[test]
fn a_test_notice_reaches_the_notifier_in_the_reader_language() {
    let (_dir, session) = session_with_config("");
    for locale in tessera_i18n::shipped_locales() {
        let (system, system_shown) = TestStrategy::new();
        let (hud, _hud_shown) = TestStrategy::new();
        let notifier = Notifier::with_strategies(NotificationStyle::System, system, hud);
        let localizer = Localizer::with_locale(locale);

        announce(&notifier, &localizer, &session, Announcement::TestNotice);

        let shown = system_shown.borrow();
        assert_eq!(shown.len(), 1, "{locale}");
        assert_eq!(shown[0].0, APP_NAME, "{locale}");
        assert_eq!(
            shown[0].1,
            localizer.text("ui-test-notification-message"),
            "{locale}"
        );
        assert_ne!(shown[0].1, "ui-test-notification-message", "{locale}");
    }
}
