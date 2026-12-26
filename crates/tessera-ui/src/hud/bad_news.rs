// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices of bad news whose words are no [`HudMessage`](super::HudMessage): how bad each is,
//! which gives its card a sign.

use super::HudNotice;
use crate::UiRuntimeFailure;
use crate::toolkit::component::Level;
use tessera_i18n::{Localizer, ids};

impl HudNotice {
    /// A part of the user interface failed: a window did not open, a text was not copied.
    pub fn runtime_failed(failure: &UiRuntimeFailure, localizer: &Localizer) -> Self {
        Self::told(Level::Failure, failure.text(localizer))
    }

    /// The listener for AI agents did not start; `reason` is localized.
    pub fn listener_failed(reason: String) -> Self {
        Self::told(Level::Failure, reason)
    }

    /// The system withholds a permission that tiling needs; `reason` is localized.
    pub fn permission_missing(reason: String) -> Self {
        Self::told(Level::Failure, reason)
    }

    /// Tessera ends because of `reason`, which is localized.
    pub fn stopped(reason: &str) -> Self {
        Self::told(Level::Failure, reason)
    }

    /// There is a configuration in the `former` folder and in the `current` one, which is used.
    pub fn two_configurations(former: String, current: String, localizer: &Localizer) -> Self {
        let text = localizer.text_with_pairs(
            ids::LOG_WARNING_APP_CONFIG_DUPLICATE,
            &[("former", former), ("current", current)],
        );
        Self::told(Level::Warning, text)
    }

    /// The commands `names` (localized, listed) have their default shortcut again, because another
    /// action uses the keys of the user.
    pub fn default_shortcuts_again(names: String, localizer: &Localizer) -> Self {
        let text = localizer.text_with_pairs("ui-shortcut-default-again", &[("names", names)]);
        Self::told(Level::Warning, text)
    }

    /// A shortcut asked for a saved session, which needs Tessera Pro.
    pub fn session_needs_pro(localizer: &Localizer) -> Self {
        Self::told(Level::Warning, localizer.text(ids::UI_WORKING_LICENSE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::Hud;
    use crate::notification::{NotificationError, NotificationStrategy, Notifier};
    use crate::toolkit::component::Tree;
    use crate::toolkit::hud::HudParts;
    use crate::working_set::Card;
    use std::cell::RefCell;
    use std::rc::Rc;
    use tessera_core::saved_session::{RestoreOutcome, RestoreReport};

    fn sign(tree: &Tree) -> Option<Level> {
        HudParts::of(tree).expect("a card").sign()
    }

    #[test]
    fn each_notice_of_bad_news_has_its_sign() {
        let en = Localizer::with_locale("en");
        let failure = UiRuntimeFailure {
            message_id: ids::ERROR_WINDOW_STOPPED,
            reason: "lost".into(),
        };
        for (notice, level) in [
            (HudNotice::runtime_failed(&failure, &en), Level::Failure),
            (HudNotice::listener_failed("busy".into()), Level::Failure),
            (HudNotice::permission_missing("no".into()), Level::Failure),
            (HudNotice::stopped("lost"), Level::Failure),
            (
                HudNotice::two_configurations("a".into(), "b".into(), &en),
                Level::Warning,
            ),
            (
                HudNotice::default_shortcuts_again("Float".into(), &en),
                Level::Warning,
            ),
            (HudNotice::session_needs_pro(&en), Level::Warning),
        ] {
            assert_eq!(sign(&Hud::tree(&notice)), Some(level), "{}", notice.text);
        }
    }

    #[test]
    fn a_session_shows_a_sign_only_when_a_window_has_not_its_place() {
        let en = Localizer::with_locale("en");
        let card = |outcomes: Vec<RestoreOutcome>| {
            let apps = vec!["Mail".to_owned(); outcomes.len()];
            Card::finished(&en, "Desk", &apps, &RestoreReport { outcomes })
        };
        let whole = card(vec![RestoreOutcome::Placed]);
        assert_eq!(sign(&whole.tree()), None);
        let part = card(vec![RestoreOutcome::Placed, RestoreOutcome::TimedOut]);
        assert_eq!(sign(&part.tree()), Some(Level::Warning));
        // A run that still goes on has no bad news yet.
        let running = Card {
            close: None,
            ..part
        };
        assert_eq!(sign(&running.tree()), None);
    }

    #[test]
    fn the_last_notice_before_the_end_is_a_failure() {
        #[derive(Default)]
        struct Channel(RefCell<Vec<HudNotice>>);
        impl NotificationStrategy for Channel {
            fn try_deliver(&self, _: &str, notice: &HudNotice) -> Result<(), NotificationError> {
                self.0.borrow_mut().push(notice.clone());
                Ok(())
            }
        }
        let system = Rc::new(Channel::default());
        let style = tessera_settings::NotificationStyle::System;
        let notifier = Notifier::with_strategies(style, system.clone(), system.clone());
        notifier.notify_before_exit("lost").expect("delivered");
        assert_eq!(
            sign(&Hud::tree(&system.0.borrow()[0])),
            Some(Level::Failure)
        );
    }
}
