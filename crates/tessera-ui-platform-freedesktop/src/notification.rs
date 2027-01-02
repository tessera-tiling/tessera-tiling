// SPDX-License-Identifier: GPL-3.0-or-later
//! The FreeDesktop desktop-notification service (`notify-rust` over D-Bus; `answer` asks the server
//! what it can do, sends a notice with buttons and waits for the press).

use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use tessera_i18n::Localizer;
use tessera_ui::notification::{
    DeliveryBreaker, NativeNotificationBackend, NativeNotificationProvider,
    NotificationAvailability, NotificationError, NotificationStrategy, freedesktop_body_action,
    notice_has_interactive_actions, notification_body,
};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::{DrawnValues, NoticeValues};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui::toolkit::tray::{notification_text, notification_text_without_buttons};

use crate::translation::notification_icon_of;

mod answer;

/// The session bus's notification service, as `tessera-ui` drives it: it is the
/// notification node's peer and the backend of a [`NativeNotificationProvider`].
#[derive(Debug)]
pub struct SystemNotificationBackend {
    /// How long a notice stays on screen: the realization's drawn value.
    drawn: DrawnValues,
    times: NoticeValues,
    /// Whether the server parses markup in the body, once it answered.
    body_markup: OnceLock<bool>,
    actions: OnceLock<bool>,
    /// Closes the bus after a stalled delivery.
    breaker: Mutex<DeliveryBreaker>,
    generation: Arc<AtomicU64>,
}

impl SystemNotificationBackend {
    /// A backend whose notices stay for the display time of `drawn`, until a realization hands
    /// it its own.
    pub fn new(drawn: &DrawnValues) -> Self {
        Self {
            drawn: *drawn,
            times: drawn.notice,
            body_markup: OnceLock::new(),
            actions: OnceLock::new(),
            breaker: Mutex::new(DeliveryBreaker::default()),
            generation: Arc::new(AtomicU64::new(0)),
        }
    }
}

#[cfg(test)]
impl Default for SystemNotificationBackend {
    fn default() -> Self {
        Self::new(&DrawnValues::DEFAULT)
    }
}

impl SystemNotificationBackend {
    fn breaker(&self) -> std::sync::MutexGuard<'_, DeliveryBreaker> {
        self.breaker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Closes the bus as a stalled delivery would: a failed send that a fake clock
    /// shows blocking for the stall threshold. For tests.
    #[cfg(test)]
    fn close_bus(&self) {
        let start = Instant::now();
        let reads = std::cell::Cell::new(0);
        let clock = || {
            reads.set(reads.get() + 1);
            if reads.get() == 1 {
                start
            } else {
                start + std::time::Duration::from_secs(3600)
            }
        };
        let _ = self.breaker().guard(clock, || {
            Err(NotificationError::DeliveryFailed("stalled".to_owned()))
        });
    }

    /// Builds the notification [`NativeNotificationBackend::post`] sends from the card `tree`
    /// declares: its root text names the application and is the summary, its body child is the
    /// body, its symbol picks the icon. `None` for a tree that is no notification card.
    ///
    /// The Desktop Notifications Specification (1.3) reads the summary as
    /// plain text and lets the body carry markup. The body names text Tessera
    /// did not write, such as a window's class, so it is escaped for a server
    /// that parses markup (`body_markup`). A server without the `body-markup`
    /// capability shows markup "as regular text", so it gets the body as
    /// written.
    fn notification(
        &self,
        tree: &Tree,
        localizer: &Localizer,
        body_markup: Option<bool>,
    ) -> Option<notify_rust::Notification> {
        let (title, body) = notification_text(tree, localizer)?;
        let body = notification_body(&body, body_markup);
        let mut card = notify_rust::Notification::new();
        card.appname(&title)
            .summary(&title)
            .body(&body)
            .timeout(notify_rust::Timeout::Milliseconds(self.times.timeout_ms));
        if let Some(icon) = notification_icon_of(tree.root().symbol) {
            card.icon(icon);
        }
        Some(card.finalize())
    }

    /// Whether the notification server parses markup in the body.
    ///
    /// The server is asked once, when it first answers. `None` is a server that
    /// cannot be asked yet; [`notification_body`] decides what that means.
    fn body_markup(&self) -> Option<bool> {
        self.body_markup_with(|| {
            let capabilities = answer::capabilities().ok()?;
            let _ = self
                .actions
                .set(capabilities.iter().any(|c| c == "actions"));
            Some(supports_body_markup(&capabilities))
        })
    }

    /// [`Self::body_markup`] with the way the server is asked made explicit.
    fn body_markup_with(&self, ask: impl FnOnce() -> Option<bool>) -> Option<bool> {
        if let Some(body_markup) = self.body_markup.get() {
            return Some(*body_markup);
        }
        ask().map(|parses| *self.body_markup.get_or_init(|| parses))
    }
}

impl NativeNotificationBackend for SystemNotificationBackend {
    /// A missing server shows when a notice is posted, as a delivery failure the
    /// notifier hands to the HUD.
    fn availability(&self) -> NotificationAvailability {
        NotificationAvailability::Available
    }

    /// Sends the notification to the session bus.
    ///
    /// It fails when the bus is unreachable, so the notifier can fall back to the
    /// HUD instead of dropping the message. A closed breaker answers
    /// [`NotificationError::ServerSilent`] without touching D-Bus.
    fn post(
        &self,
        tree: &Tree,
        localizer: &Localizer,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        self.breaker().guard(Instant::now, || {
            let mut card = self
                .notification(tree, localizer, self.body_markup())
                .ok_or(NotificationError::UnsupportedPlatform)?;
            let picture = tree.root().notice_picture.as_ref().and_then(|picture| {
                picture.raster(
                    tessera_ui::notification::PicturePlatform::Freedesktop,
                    &self.drawn,
                    false,
                    false,
                )
            });
            let buttons = tessera_ui::toolkit::tray::notification_actions(tree, localizer);
            if tree.root().notice_hold_longer {
                card.timeout(notify_rust::Timeout::Milliseconds(
                    self.times.action_timeout_ms,
                ));
            }
            if !notice_has_interactive_actions(buttons.len(), self.actions.get().copied())? {
                if let Some((_, body)) = notification_text_without_buttons(tree, localizer) {
                    card.body(&notification_body(&body, self.body_markup()));
                }
                if let Some(picture) = &picture {
                    answer::Shown::send(&card, Some(&picture.pixels)).map_err(delivery_failed)?;
                } else {
                    card.show().map_err(delivery_failed)?;
                }
                self.generation.fetch_add(1, Ordering::SeqCst);
                return Ok(());
            }
            card.timeout(notify_rust::Timeout::Milliseconds(
                self.times.action_timeout_ms,
            ));
            let body_action = if tree.root().action.is_some() {
                freedesktop_body_action(
                    &answer::server_name().map_err(delivery_failed)?,
                    buttons.len(),
                )
            } else {
                None
            };
            if body_action.is_some() {
                card.action("default", "");
            }
            for (i, (label, _)) in buttons.iter().enumerate() {
                card.action(&i.to_string(), label);
            }
            let shown = answer::Shown::send(&card, picture.as_ref().map(|picture| &picture.pixels))
                .map_err(delivery_failed)?;
            let issued = self
                .generation
                .fetch_add(1, Ordering::SeqCst)
                .wrapping_add(1);
            let generation = Arc::clone(&self.generation);
            let guarded = tree.root().notice_hold_longer;
            let deadline = Instant::now()
                + std::time::Duration::from_millis(u64::from(self.times.action_timeout_ms));
            std::thread::Builder::new()
                .spawn(move || {
                    let index = loop {
                        match shown.answer(guarded.then_some(deadline)).as_deref() {
                            Some("default") if body_action.is_some() => break body_action,
                            Some("0") if !buttons.is_empty() => break Some(0),
                            Some("1") if buttons.len() > 1 => break Some(1),
                            Some(_) => continue,
                            None => break None,
                        }
                    };
                    let current = tessera_ui::notification::notice_delivery_current(
                        issued,
                        generation.load(Ordering::SeqCst),
                        deadline,
                        Instant::now(),
                    );
                    if (!guarded || current)
                        && let Some((_, action)) = index.and_then(|index| buttons.get(index))
                    {
                        callback(action.clone());
                    }
                })
                .map(drop)
                .map_err(delivery_failed)
        })
    }
}

impl Peer for SystemNotificationBackend {
    /// Each post carries its own text; only the display time follows the realization.
    fn update(&mut self, node: &ResolvedNode) {
        self.times = node.drawn.notice;
        self.drawn = *node.drawn;
    }

    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {}
}

/// The notification provider over the session bus's notification service, showing a notice for
/// the display time of `drawn`.
pub fn system_notification_provider(drawn: &DrawnValues) -> NativeNotificationProvider {
    NativeNotificationProvider::with_backend(Arc::new(SystemNotificationBackend::new(drawn)))
}

/// The notifier of this session: the strategy [`crate::FreedesktopTrayHost`] hands `tessera-ui`
/// for the system notification, so no library names the provider behind it.
pub(crate) fn spawn_notifier(
    drawn: &DrawnValues,
    callback: tessera_ui::tray::TrayActionCallback,
) -> Rc<dyn NotificationStrategy> {
    Rc::new(system_notification_provider(drawn).with_callback(callback))
}

fn delivery_failed(error: impl std::fmt::Display) -> NotificationError {
    NotificationError::DeliveryFailed(error.to_string())
}

/// Whether a server advertising `capabilities` parses markup in the body.
fn supports_body_markup(capabilities: &[String]) -> bool {
    capabilities
        .iter()
        .any(|capability| capability == "body-markup")
}

#[cfg(test)]
mod tests;
