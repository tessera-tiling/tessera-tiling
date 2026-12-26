// SPDX-License-Identifier: GPL-3.0-or-later
//! Unit tests for the notification dispatcher (`tessera_ui::notification`).
//!
//! The dispatcher picks the strategy that the `notification-style` preference
//! selects. The tests drive it through injected strategies, so they run
//! without a session bus and without a GTK window.

use std::cell::RefCell;
use std::rc::Rc;
use tessera_ui::toolkit::component::Level;

use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::hud::HudNotice;
use tessera_ui::notification::{NotificationError, NotificationStrategy, Notifier};

#[test]
fn the_default_style_is_the_system_notification() {
    assert_eq!(NotificationStyle::default(), NotificationStyle::System);
}

/// Records (title, detail, summary) of what a strategy was asked to show.
struct DetailRecorder(RefCell<Vec<(String, Option<String>, String)>>);

impl NotificationStrategy for DetailRecorder {
    fn try_deliver(&self, title: &str, content: &HudNotice) -> Result<(), NotificationError> {
        self.0.borrow_mut().push((
            title.to_owned(),
            content.detail.clone(),
            content.text.clone(),
        ));
        Ok(())
    }
}

struct RefusingSystem;

impl NotificationStrategy for RefusingSystem {
    fn try_deliver(&self, _: &str, _: &HudNotice) -> Result<(), NotificationError> {
        Err(NotificationError::NoAppBundle)
    }
}

/// How long a notice stays is a core value with its default: the stay every backend
/// keeps, so the delivered notice expires after it and is withdrawn. A newer notice
/// replaces the current one earlier.
#[test]
fn a_delivered_notice_stays_for_the_core_lifetime() {
    use std::time::Duration;
    use tessera_ui::notification::NOTICE_LIFETIME;

    assert_eq!(
        NOTICE_LIFETIME,
        Duration::from_secs(6),
        "the notice lifetime is declared by the core"
    );
}

#[test]
fn notifier_fallback_is_identical_for_text_and_content() {
    let record = |notify: &dyn Fn(&Notifier)| {
        let hud = Rc::new(DetailRecorder(RefCell::new(Vec::new())));
        let notifier = Notifier::with_strategies(
            NotificationStyle::System,
            Rc::new(RefusingSystem),
            Rc::clone(&hud) as Rc<dyn NotificationStrategy>,
        );
        notify(&notifier);
        hud.0.take()
    };
    let text = record(&|n| {
        let _ = n.try_notify(Level::Info, "T", "Body", &Localizer::with_locale("en"));
    });
    let content = record(&|n| {
        let _ = n.try_notify_content(
            "T",
            &HudNotice::told(Level::Info, String::from("Body")),
            &Localizer::with_locale("en"),
        );
    });
    assert_eq!(text.len(), 1);
    assert_eq!(text, content);
}
