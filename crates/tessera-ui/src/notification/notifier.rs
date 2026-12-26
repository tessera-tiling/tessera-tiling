// SPDX-License-Identifier: GPL-3.0-or-later
//! The notifier that routes a notice to the system strategy or the HUD.

use super::{NotificationError, NotificationStrategy};
use crate::hud::HudNotice;
use crate::toolkit::component::Level;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;

/// Unified notifier that dispatches to the selected [`NotificationStrategy`].
pub struct Notifier {
    style: NotificationStyle,
    system: Rc<dyn NotificationStrategy>,
    hud: Rc<dyn NotificationStrategy>,
}

impl Notifier {
    /// Deliver through the system alone. A HUD would close with the process.
    pub fn notify_before_exit(&self, text: &str) -> Result<(), NotificationError> {
        self.system
            .try_deliver("Tessera", &HudNotice::stopped(text))
    }

    /// Creates a notifier over explicit strategies.
    ///
    /// The composition root supplies the strategies here. Tests drive dispatch
    /// without native notification services or UI surfaces.
    pub fn with_strategies(
        style: NotificationStyle,
        system: Rc<dyn NotificationStrategy>,
        hud: Rc<dyn NotificationStrategy>,
    ) -> Self {
        Self { style, system, hud }
    }

    pub fn set_style(&mut self, style: NotificationStyle) {
        self.style = style;
    }

    pub fn style(&self) -> NotificationStyle {
        self.style
    }

    /// Shows a notification through the active strategy; `localizer` words the
    /// refusal the HUD shows when a system notification is refused.
    ///
    /// A system notification that cannot reach the session bus is handed to the
    /// HUD, so the user still gets the feedback: the HUD is the channel Tessera
    /// always had, and the desktop notification is the addition on top of it.
    ///
    /// The HUD never falls back to the system notification: the user asked for
    /// the HUD explicitly, and a desktop notification would contradict that
    /// choice.
    pub fn notify(&self, level: Level, title: &str, body: &str, localizer: &Localizer) {
        let _ = self.try_notify(level, title, body, localizer);
    }

    /// Attempts delivery through the active strategy and reports it with typed errors.
    ///
    /// When style is [`NotificationStyle::System`], it tries the system strategy; on
    /// success the HUD gets nothing (no duplicate notice), on failure it falls back to
    /// the HUD. When style is [`NotificationStyle::Hud`], it delivers to the HUD and
    /// never attempts system delivery.
    ///
    /// Returns `Ok(None)` when the active strategy delivered directly.
    /// Returns `Ok(Some(system_error))` when the system path failed but the HUD
    /// caught the message: the notification still reached the user, and the
    /// system failure is carried out so the caller can make it visible instead
    /// of swallowing it. Returns `Err(error)` when nothing reached the user.
    pub fn try_notify(
        &self,
        level: Level,
        title: &str,
        body: &str,
        localizer: &Localizer,
    ) -> Result<Option<NotificationError>, NotificationError> {
        self.try_notify_content(title, &HudNotice::told(level, body), localizer)
    }

    /// [`try_notify`](Self::try_notify) for content a HUD may draw richer than
    /// text (a layout thumbnail); a system notification gets the whole line.
    /// A refusal, worded by `localizer`, goes under the card's second line and
    /// the whole line alike.
    pub fn try_notify_content(
        &self,
        title: &str,
        content: &HudNotice,
        localizer: &Localizer,
    ) -> Result<Option<NotificationError>, NotificationError> {
        if content.always {
            return match self.hud.try_deliver(title, content) {
                Ok(()) => Ok(None),
                Err(card) => self.system.try_deliver(title, content).map(|()| Some(card)),
            };
        }
        if content.unasked
            && self.style == NotificationStyle::System
            && self.system.access() == super::NotificationAccess::NotDetermined
        {
            return self.hud.try_deliver(title, content).map(|()| None);
        }
        self.route(localizer, |strategy, refusal| match refusal {
            Some(refusal) => strategy.try_deliver(title, &content.with_line(refusal)),
            None => strategy.try_deliver(title, content),
        })
    }

    /// `send` gets the strategy and, for the HUD fallback of a refused system
    /// notice, the refusal text in `localizer`'s language: the user must see why
    /// the notice is here, not only the log.
    fn route(
        &self,
        localizer: &Localizer,
        send: impl Fn(&dyn NotificationStrategy, Option<&str>) -> Result<(), NotificationError>,
    ) -> Result<Option<NotificationError>, NotificationError> {
        match self.style {
            NotificationStyle::System => match send(&*self.system, None) {
                Ok(()) => Ok(None),
                Err(system_error) => {
                    let refusal = system_error
                        .is_refusal()
                        .then(|| system_error.text(localizer));
                    match send(&*self.hud, refusal.as_deref()) {
                        Ok(()) => Ok(Some(system_error)),
                        // The system path's failure is the root cause worth surfacing,
                        // so it survives even when the fallback is also down.
                        Err(_) => Err(system_error),
                    }
                }
            },
            NotificationStyle::Hud => send(&*self.hud, None).map(|_| None),
        }
    }
}
