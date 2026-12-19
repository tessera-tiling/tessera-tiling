// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! A window-manager restart on a live Xfce session is `SessionRestarted` with a new epoch.
//!
//! ```text
//! scripts/vm.sh test xfce misc -p tessera-backend-x11 --test smoke_x11_wm_restart
//! ```
//!
//! The test replaces the running `xfwm4` (`xfwm4 --replace`), which publishes a new
//! `_NET_SUPPORTING_WM_CHECK` window. It is `UNRUN` outside the live harness.

mod common;

use common::wm_restart::WmRestart;
use common::{select_xfwm4, wait_for};
use tessera_backend::{BackendEvent, SessionInvalidation};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn replacing_xfwm4_restarts_the_session_with_a_new_epoch() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let session = select_xfwm4();
    // The session is up: nothing says restarted yet.
    let before = session.tick().expect("first tick").events;
    assert!(
        !before.iter().any(|event| matches!(
            event,
            BackendEvent::SessionInvalidated {
                reason: SessionInvalidation::SessionRestarted,
                ..
            }
        )),
        "{before:?}"
    );

    let _replacement = WmRestart::start();

    let mut restarted = None;
    let seen = wait_for(common::DEADLINE, || {
        let tick = session.tick().expect("tick after the replacement");
        restarted = tick.events.into_iter().find_map(|event| match event {
            BackendEvent::SessionInvalidated {
                epoch,
                reason: SessionInvalidation::SessionRestarted,
            } => Some(epoch),
            _ => None,
        });
        restarted.is_some()
    });
    assert!(seen, "no SessionRestarted after xfwm4 --replace");
    assert!(
        restarted.expect("epoch") > tessera_core::handle::SessionEpoch::initial(),
        "the epoch did not advance"
    );
}
