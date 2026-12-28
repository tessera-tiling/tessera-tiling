// SPDX-License-Identifier: GPL-3.0-or-later
//! The delivery strategy contract and the HUD strategy.

use super::NotificationError;
use crate::hud::{Hud, HudNotice, HudPlacement, NativeWindow};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tessera_core::geometry::Rect;

/// Strategy interface for displaying user-facing notifications.
pub trait NotificationStrategy {
    /// Delivers a notification and reports whether it reached the user.
    ///
    /// A strategy that cannot deliver returns an explicit typed error so the notifier can hand
    /// the message to the other strategy instead of dropping it. A strategy without a richer
    /// surface shows `notice.text`, the whole line. There is no default: a default would report
    /// success without evidence.
    fn try_deliver(&self, title: &str, notice: &HudNotice) -> Result<(), NotificationError>;

    /// Reports the current desktop notification permission state when known.
    fn access(&self) -> crate::notification::NotificationAccess {
        crate::notification::NotificationAccess::NotApplicable
    }

    /// Opens the OS notification settings pane for Tessera when supported.
    fn open_settings(&self) -> bool {
        false
    }
}

/// A delivered button is live only until its own deadline and while its generation is current.
pub fn notice_delivery_current(
    issued: u64,
    current: u64,
    deadline: std::time::Instant,
    now: std::time::Instant,
) -> bool {
    issued == current && now < deadline
}
/// The action a press on a native notification's body invokes.
pub const BODY_ACTION_INDEX: usize = 0;

/// A notice without any action has no body press target.
pub fn body_action_index(action_count: usize) -> Option<usize> {
    (action_count > 0).then_some(BODY_ACTION_INDEX)
}

/// Xfce turns the default action into an unlabeled button. No capability reports this.
pub fn freedesktop_body_action(server: &str, action_count: usize) -> Option<usize> {
    if server == "Xfce Notify Daemon" {
        None
    } else {
        body_action_index(action_count)
    }
}

/// A known lack of support permits a plain notice. Unknown support cannot deliver its actions.
pub fn notice_has_interactive_actions(
    action_count: usize,
    supported: Option<bool>,
) -> Result<bool, NotificationError> {
    if action_count == 0 {
        return Ok(false);
    }
    supported.ok_or_else(|| {
        NotificationError::DeliveryFailed("the server does not say what it can do".to_owned())
    })
}

/// A missing completion is not a refusal: the native center can still deliver the queued notice.
pub fn complete_queued_notice(failure: Option<String>) -> Result<(), NotificationError> {
    failure.map_or(Ok(()), |reason| {
        Err(NotificationError::DeliveryFailed(reason))
    })
}

/// HUD overlay notification strategy rendering inside a translucent, rounded toolkit overlay.
#[derive(Clone)]
pub struct HudNotificationStrategy {
    hud: Rc<RefCell<Option<Hud>>>,
    callback: Option<crate::tray::TrayActionCallback>,
    announcement: Rc<Cell<u64>>,
    placer: Option<Rc<dyn Fn(NativeWindow)>>,
    area: Rc<dyn Fn() -> Option<Rect>>,
    unplaced: Option<Rc<dyn Fn()>>,
}

impl HudNotificationStrategy {
    /// `area` names the work area of the screen the core picked
    /// ([`crate::hud::hud_screen`]) for the next announcement; it is handed to
    /// the HUD before every show, whoever places the HUD. `None` means there is
    /// no screen: the HUD is not shown and the delivery fails with
    /// [`NotificationError::HudUnavailable`], so the notifier hands the message
    /// to the other strategy.
    pub fn new(hud: Rc<RefCell<Option<Hud>>>, area: impl Fn() -> Option<Rect> + 'static) -> Self {
        Self {
            hud,
            callback: None,
            announcement: Rc::default(),
            placer: None,
            area: Rc::new(area),
            unplaced: None,
        }
    }

    pub fn with_callback(mut self, callback: crate::tray::TrayActionCallback) -> Self {
        self.callback = Some(callback);
        self
    }

    /// Calls `placer` with the HUD's platform window after each announcement,
    /// so the composition root can move it (the toolkit cannot centre it).
    pub fn with_placer(mut self, placer: impl Fn(NativeWindow) + 'static) -> Self {
        self.placer = Some(Rc::new(placer));
        self
    }

    /// Calls `unplaced` after an announcement nobody could place, so the composition
    /// root can say so.
    pub fn with_unplaced(mut self, unplaced: impl Fn() + 'static) -> Self {
        self.unplaced = Some(Rc::new(unplaced));
        self
    }
}

impl HudNotificationStrategy {
    /// Places the HUD, lets `show` draw into it, then hands its window to the
    /// placer or reports it unplaceable. `false` while there is no HUD yet or
    /// no screen to show it on.
    fn show_with(&self, show: impl FnOnce(&Hud)) -> bool {
        let window = self.hud.borrow();
        let Some(hud) = window.as_ref() else {
            return false;
        };
        let Some(area) = (self.area)() else {
            return false;
        };
        hud.place_within(area);
        let current = self.announcement.get().wrapping_add(1);
        self.announcement.set(current);
        show(hud);
        match hud.placement() {
            HudPlacement::WindowManager(window) => {
                if let Some(placer) = &self.placer {
                    let latest = Rc::clone(&self.announcement);
                    let placer = Rc::clone(placer);
                    hud.after_map(Box::new(move || {
                        if latest.get() == current {
                            placer(window);
                        }
                    }));
                }
            }
            HudPlacement::Surface => {}
            HudPlacement::Unsupported => {
                if let Some(unplaced) = &self.unplaced {
                    unplaced();
                }
            }
        }
        true
    }
}

impl NotificationStrategy for HudNotificationStrategy {
    /// Shows the message in the HUD window.
    ///
    /// The content alone is shown: the HUD carries the application icon, so the
    /// app name would be a repeat of what the icon already says.
    ///
    /// It fails with [`NotificationError::HudUnavailable`] while the HUD has no
    /// window yet or the core finds no screen to show it on, so the notifier
    /// knows that the message was not delivered.
    fn try_deliver(&self, _title: &str, notice: &HudNotice) -> Result<(), NotificationError> {
        if self.show_with(|hud| {
            if let (Some(input), Some(callback)) = (hud.input(), &self.callback) {
                input.bind(callback.clone());
                hud.show_for(&Hud::tree(notice), notice.hold_longer);
            } else if notice.actions.is_some() {
                let mut plain = notice.clone();
                plain.actions = None;
                hud.show_for(&Hud::tree(&plain), notice.hold_longer);
            } else {
                hud.show_for(&Hud::tree(notice), notice.hold_longer);
            }
        }) {
            Ok(())
        } else {
            Err(NotificationError::HudUnavailable)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::hud::HudNotice;

    #[test]
    fn swap_native_lifetime_keeps_ordinary_default() {
        assert_eq!(
            crate::notification::native_notice_lifetime(false),
            std::time::Duration::from_secs(6)
        );
        assert_eq!(
            crate::notification::native_notice_lifetime(true),
            std::time::Duration::from_secs(8)
        );
    }
    #[test]
    fn swap_delivery_callback_expires_and_replacement_invalidates_it() {
        let start = std::time::Instant::now();
        let deadline = start + std::time::Duration::from_secs(8);
        assert!(super::notice_delivery_current(7, 7, deadline, start));
        assert!(!super::notice_delivery_current(7, 8, deadline, start));
        assert!(!super::notice_delivery_current(7, 7, deadline, deadline));
    }
    #[test]
    fn offered_actions_require_a_server_answer_but_unsupported_actions_can_downgrade() {
        use super::notice_has_interactive_actions;
        assert_eq!(notice_has_interactive_actions(0, None), Ok(false));
        assert_eq!(notice_has_interactive_actions(2, Some(false)), Ok(false));
        assert_eq!(notice_has_interactive_actions(2, Some(true)), Ok(true));
        assert!(matches!(
            notice_has_interactive_actions(2, None),
            Err(super::NotificationError::DeliveryFailed(_))
        ));
    }

    #[test]
    fn a_body_press_selects_the_first_action_except_on_the_xfce_server() {
        use super::{body_action_index, freedesktop_body_action};
        assert_eq!(body_action_index(0), None);
        assert_eq!(body_action_index(2), Some(0));
        assert_eq!(freedesktop_body_action("Xfce Notify Daemon", 2), None);
        assert_eq!(freedesktop_body_action("another daemon", 2), Some(0));
    }

    #[test]
    fn only_an_explicit_failure_rejects_a_queued_notice() {
        use super::{NotificationError, complete_queued_notice};
        assert_eq!(complete_queued_notice(None), Ok(()));
        assert!(
            matches!(complete_queued_notice(Some("refused".into())), Err(NotificationError::DeliveryFailed(reason)) if reason == "refused")
        );
    }

    /// The HUD shows the body alone: the app icon names the application, so the
    /// title would repeat it.
    #[test]
    fn the_hud_shows_the_body_without_the_title() {
        use std::{cell::RefCell, rc::Rc, time::Duration};

        use crate::hud::{Hud, HudSurface};

        struct Recorder(Rc<RefCell<Vec<String>>>);
        impl HudSurface for Recorder {
            fn show(&self, tree: &crate::toolkit::component::Tree) {
                let en = tessera_i18n::Localizer::with_locale("en");
                let line = crate::hud::texts(tree, &en).next().map(|(_, text)| text);
                self.0.borrow_mut().extend(line);
            }
            fn destroy(&self) {}
            fn set_timeout(&self, _timeout: Duration) {}
            fn placement(&self) -> crate::hud::HudPlacement {
                crate::hud::HudPlacement::Surface
            }
            fn place_within(&self, _area: tessera_core::geometry::Rect) {}
        }

        let shown = Rc::new(RefCell::new(Vec::new()));
        let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(Recorder(
            Rc::clone(&shown),
        ))))));
        let strategy = super::HudNotificationStrategy::new(hud, || {
            tessera_core::geometry::Rect::new(0, 0, 1000, 800)
        });

        assert!(
            super::NotificationStrategy::try_deliver(
                &strategy,
                "Tessera",
                &HudNotice::told(crate::toolkit::component::Level::Info, "Tall")
            )
            .is_ok()
        );
        assert!(
            super::NotificationStrategy::try_deliver(
                &strategy,
                "",
                &HudNotice::told(crate::toolkit::component::Level::Info, "Wide")
            )
            .is_ok()
        );

        assert_eq!(&*shown.borrow(), &["Tall".to_owned(), "Wide".to_owned()]);
    }
}
