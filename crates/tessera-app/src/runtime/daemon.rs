// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional service-manager notifications and nonblocking signal delivery.
//!
//! Signals come from [`crate::platform`]. Readiness and watchdog
//! notifications exist only under systemd (Linux, `sd-notify`); macOS and
//! Windows have no equivalent for a user process, so there they are no-ops.

use std::cell::Cell;
use std::time::{Duration, Instant};

use crate::{AppError, message_ids};

/// Signal intent handled on the GTK main context, never in a signal handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalIntent {
    Reload,
    Shutdown,
}

/// Sends notifications only on real application progress; no independent timer
/// can conceal a blocked main context from the systemd watchdog.
pub struct DaemonNotifier {
    interval: Option<Duration>,
    last_watchdog: Instant,
    notify: Box<dyn Fn(Notification) -> Result<(), std::io::Error>>,
}

/// One systemd lifecycle notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notification {
    Ready,
    Reloading,
    Watchdog,
    Stopping,
}

impl Default for DaemonNotifier {
    fn default() -> Self {
        Self {
            interval: crate::platform::service_watchdog_interval(),
            last_watchdog: Instant::now(),
            notify: Box::new(crate::platform::notify_service_manager),
        }
    }
}

impl DaemonNotifier {
    /// A notifier that sends through `notify` instead of the service manager.
    ///
    /// The seam lets the lifecycle be exercised without a real notification
    /// socket: a test can record what was sent and decide whether the send
    /// succeeds.
    pub fn with_notify(
        notify: impl Fn(Notification) -> Result<(), std::io::Error> + 'static,
    ) -> Self {
        Self {
            interval: None,
            last_watchdog: Instant::now(),
            notify: Box::new(notify),
        }
    }

    pub fn ready(&self) -> Result<(), AppError> {
        (self.notify)(Notification::Ready).map_err(lifecycle_error)
    }

    pub fn reloading(&self) -> Result<(), AppError> {
        (self.notify)(Notification::Reloading).map_err(lifecycle_error)
    }

    pub fn stopping(&self) -> Result<(), AppError> {
        (self.notify)(Notification::Stopping).map_err(lifecycle_error)
    }

    pub fn progress(&mut self) -> Result<(), AppError> {
        if self
            .interval
            .is_some_and(|interval| self.last_watchdog.elapsed() >= interval)
        {
            (self.notify)(Notification::Watchdog).map_err(lifecycle_error)?;
            self.last_watchdog = Instant::now();
        }
        Ok(())
    }
}

/// Reports a lifecycle failure under the lifecycle category.
///
/// Signal delivery and the systemd notification protocol are the daemon's own
/// lifecycle, not the window-management backend: a failure here says nothing
/// about the backend, so it must not borrow the backend's message id.
pub(crate) fn lifecycle_error(error: std::io::Error) -> AppError {
    // io::Error has no Tessera variant to map; its text is the technical detail.
    AppError::with_detail(message_ids::LIFECYCLE, error.to_string())
}

/// What happened to the readiness declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadinessEvent {
    /// A layout pass succeeded.
    Layout,
    /// The notification reached the service manager.
    Sent,
    /// The notification did not reach the service manager.
    SendFailed,
}

/// Whether the service already declared readiness.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReadinessState {
    #[default]
    Pending,
    Declared,
}

/// Applies `event` to the readiness state and tells whether to notify now.
pub fn readiness_step(state: ReadinessState, event: ReadinessEvent) -> (ReadinessState, bool) {
    match (state, event) {
        (ReadinessState::Pending, ReadinessEvent::Layout) => (state, true),
        (_, ReadinessEvent::Sent) => (ReadinessState::Declared, false),
        _ => (state, false),
    }
}

/// Declares the service ready once, after the first layout pass.
///
/// systemd reads `READY=1` as the end of the startup sequence: the service
/// manager only considers the unit started once the notification arrives, and
/// a controller that never tiled anything must not claim that it did. The
/// gate therefore stays closed until a layout pass succeeded, and the startup
/// declares once: every later tick finds the gate open and sends nothing.
///
/// A reload sends `READY=1` itself when it ended, because a service that sent
/// `RELOADING=1` must (sd_notify(3)); the gate only tells it whether the
/// startup already declared (`is_declared`), so a reload that arrives while
/// the service is still starting leaves the first `READY=1` to the startup.
#[derive(Default)]
pub struct ReadinessGate {
    state: Cell<ReadinessState>,
}

impl ReadinessGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Emits the readiness notification the first time it is called.
    ///
    /// The notification is only counted as sent when it reached the service
    /// manager, so a failed send can still be retried on a later tick.
    pub fn declare_ready(&self, notifier: &DaemonNotifier) -> Result<(), AppError> {
        let (state, notify) = readiness_step(self.state.get(), ReadinessEvent::Layout);
        self.state.set(state);
        if !notify {
            return Ok(());
        }
        let sent = notifier.ready();
        let event = if sent.is_ok() {
            ReadinessEvent::Sent
        } else {
            ReadinessEvent::SendFailed
        };
        self.state.set(readiness_step(state, event).0);
        sent
    }

    /// Whether the service already declared readiness.
    pub fn is_declared(&self) -> bool {
        self.state.get() == ReadinessState::Declared
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn notifier_failures_carry_the_lifecycle_category() {
        let notifier = DaemonNotifier {
            interval: Some(Duration::ZERO),
            last_watchdog: Instant::now(),
            notify: Box::new(|_| Err(std::io::Error::other("no notification socket"))),
        };

        let error = notifier
            .ready()
            .expect_err("a failing notification must be reported");

        assert_eq!(error.message_id(), message_ids::LIFECYCLE);
        // A lifecycle failure says nothing about the window-management
        // backend, so it must not borrow the backend category.
        assert_ne!(error.message_id(), message_ids::BACKEND);
        assert_ne!(error.message_id(), message_ids::BACKEND_RUNTIME);
        assert_eq!(error.detail(), Some("no notification socket"));
    }

    #[test]
    fn daemon_notifier_emits_ready_watchdog_and_stopping() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let recorded = Rc::clone(&sent);
        let mut notifier = DaemonNotifier {
            interval: Some(Duration::ZERO),
            last_watchdog: Instant::now(),
            notify: Box::new(move |notification| {
                recorded.borrow_mut().push(notification);
                Ok(())
            }),
        };

        notifier.ready().unwrap();
        notifier.reloading().unwrap();
        notifier.progress().unwrap();
        notifier.stopping().unwrap();

        assert_eq!(
            *sent.borrow(),
            [
                Notification::Ready,
                Notification::Reloading,
                Notification::Watchdog,
                Notification::Stopping
            ]
        );
    }
}

#[cfg(test)]
mod readiness_tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// A notifier that records the notifications it was asked to send.
    fn recording_notifier(sent: Rc<RefCell<Vec<Notification>>>) -> DaemonNotifier {
        DaemonNotifier::with_notify(move |notification| {
            sent.borrow_mut().push(notification);
            Ok(())
        })
    }

    #[test]
    fn readiness_is_declared_once_and_only_after_a_layout_pass() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let notifier = recording_notifier(Rc::clone(&sent));
        let gate = ReadinessGate::new();

        assert!(!gate.is_declared());

        gate.declare_ready(&notifier).unwrap();

        assert!(gate.is_declared());
        assert_eq!(*sent.borrow(), [Notification::Ready]);
    }

    /// The startup declares readiness once: every later tick finds the gate
    /// open, so the gate never sends the notification twice.
    #[test]
    fn a_second_declaration_sends_nothing_more() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let notifier = recording_notifier(Rc::clone(&sent));
        let gate = ReadinessGate::new();

        gate.declare_ready(&notifier).unwrap();
        gate.declare_ready(&notifier).unwrap();
        gate.declare_ready(&notifier).unwrap();

        assert_eq!(
            *sent.borrow(),
            [Notification::Ready],
            "the readiness notification is sent exactly once"
        );
    }

    /// A failed send reached nobody, so the gate stays open and the next
    /// attempt may still declare the service ready.
    #[test]
    fn a_failed_notification_leaves_the_gate_open() {
        let gate = ReadinessGate::new();
        let notifier = DaemonNotifier::with_notify(|_| Err(std::io::Error::other("no socket")));

        assert!(gate.declare_ready(&notifier).is_err());
        assert!(
            !gate.is_declared(),
            "a notification that never reached the service manager is not a declaration"
        );
    }
}
