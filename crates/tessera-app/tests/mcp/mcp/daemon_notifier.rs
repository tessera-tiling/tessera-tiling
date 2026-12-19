// SPDX-License-Identifier: GPL-3.0-or-later
//! The readiness contract of the systemd user service.
//!
//! The unit is `Type=notify`, so systemd only considers the service started
//! after it received `READY=1`. The notification therefore has to mean
//! something: it may only be sent once the controller tiled its windows, and
//! the start-up sends it once. A reload sends `RELOADING=1` and, when it ended,
//! `READY=1` again (sd_notify(3)): a service that sent `RELOADING=1` stays in
//! the reloading state until it does.

#[allow(unused_imports)]
use crate::mcp::common;
use crate::mcp::running;
use common::*;
use running::Running;

use std::cell::RefCell;
use std::rc::Rc;

use tessera_app::runtime::daemon::{DaemonNotifier, Notification};
use tessera_app::runtime::poller::{ReadinessGate, apply_reload};

/// A notifier that records every notification it was asked to send.
fn recording_notifier() -> (DaemonNotifier, Rc<RefCell<Vec<Notification>>>) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&sent);
    let notifier = DaemonNotifier::with_notify(move |notification| {
        recorded.borrow_mut().push(notification);
        Ok(())
    });
    (notifier, sent)
}

fn running() -> Running {
    Running::new(CONFIG)
}

/// The reload of the poll loop (`SIGHUP`) over `running`. The language chain
/// answers nothing, so the reload switches no language.
fn reload(running: &Running, notifier: &DaemonNotifier, gate: &ReadinessGate) {
    let localizer = tessera_i18n::Localizer::with_locale("en");
    apply_reload(
        &running.session,
        None,
        None,
        notifier,
        gate,
        &localizer,
        &tessera_i18n::LocaleEnv::default(),
    );
}

/// A reload that ended brings the unit out of the reloading state, which a
/// service that sent `RELOADING=1` does with `READY=1` (sd_notify(3)). The
/// reload is the production one, over a running session.
#[test]
fn a_reload_declares_readiness_again_when_it_ends() {
    let (notifier, sent) = recording_notifier();
    let gate = ReadinessGate::new();
    let running = running();

    // The startup sequence.
    gate.declare_ready(&notifier).unwrap();
    reload(&running, &notifier, &gate);

    assert_eq!(
        *sent.borrow(),
        [
            Notification::Ready,
            Notification::Reloading,
            Notification::Ready
        ],
        "the reload is announced and, once over, the unit is ready again"
    );
    assert!(gate.is_declared());
}

/// A file that cannot be read keeps the running configuration, and the reload
/// is over all the same: the unit must not stay in the reloading state until
/// the start timeout.
#[test]
fn a_refused_reload_declares_readiness_again_too() {
    let (notifier, sent) = recording_notifier();
    let gate = ReadinessGate::new();
    let running = running();
    let layouts = running.session.borrow().config().layouts.clone();
    gate.declare_ready(&notifier).unwrap();

    std::fs::write(&running.config, "layouts: [\n").unwrap();
    reload(&running, &notifier, &gate);

    assert_eq!(
        running.session.borrow().config().layouts,
        layouts,
        "the file was refused: the running configuration stays in force"
    );
    assert_eq!(
        *sent.borrow(),
        [
            Notification::Ready,
            Notification::Reloading,
            Notification::Ready
        ],
        "a refused reload ends the reloading state as well"
    );
}

/// A reload that arrives before the start-up declared readiness has none to
/// give back: the service is still starting, and its first `READY=1` is the
/// start-up's, sent once a layout pass succeeded.
#[test]
fn a_reload_before_the_first_layout_pass_leaves_readiness_to_the_startup() {
    let (notifier, sent) = recording_notifier();
    let gate = ReadinessGate::new();

    reload(&running(), &notifier, &gate);

    assert_eq!(*sent.borrow(), [Notification::Reloading]);
    assert!(!gate.is_declared());
}

/// A notification that never reached the service manager did not declare
/// anything, so a later attempt may still declare the service ready.
#[test]
fn a_failed_notification_leaves_the_service_unready() {
    let gate = ReadinessGate::new();
    let notifier = DaemonNotifier::with_notify(|_| Err(std::io::Error::other("no socket")));

    assert!(gate.declare_ready(&notifier).is_err());
    assert!(
        !gate.is_declared(),
        "a notification that reached nobody did not declare readiness"
    );
}

/// The notification is reported under the lifecycle category: a failure in the
/// daemon protocol says nothing about the window-management backend.
#[test]
fn a_failed_readiness_carries_the_lifecycle_category() {
    let gate = ReadinessGate::new();
    let notifier = DaemonNotifier::with_notify(|_| Err(std::io::Error::other("no socket")));

    let error = gate
        .declare_ready(&notifier)
        .expect_err("a failing notification must be reported");

    assert_eq!(error.message_id(), tessera_app::message_ids::LIFECYCLE);
}
