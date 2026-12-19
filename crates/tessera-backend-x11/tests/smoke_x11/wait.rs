// SPDX-License-Identifier: GPL-3.0-or-later
use std::fmt::Debug;
use std::thread::sleep;
use std::time::Duration;
use tessera_backend::operation::{Clock, SystemClock};

static CLOCK: SystemClock = SystemClock;
pub const POLL: Duration = Duration::from_millis(10);

/// Observes until `satisfied` accepts the observed value, and returns that
/// value. Panics once `timeout` has passed, naming `condition` and the last
/// value `observe` returned.
pub fn wait_until<T: Debug>(
    condition: &str,
    timeout: Duration,
    mut observe: impl FnMut() -> T,
    mut satisfied: impl FnMut(&T) -> bool,
) -> T {
    let deadline = CLOCK.now() + timeout;
    loop {
        let observed = observe();
        if satisfied(&observed) {
            return observed;
        }
        assert!(
            CLOCK.now() < deadline,
            "gave up after {timeout:?} waiting for {condition}; last observed: {observed:?}"
        );
        sleep(POLL);
    }
}

/// Polls `predicate` every `POLL` until it holds or `timeout` has passed, and
/// reports whether it held; the last check runs after the deadline.
pub fn wait_for(timeout: Duration, mut predicate: impl FnMut() -> bool) -> bool {
    let deadline = CLOCK.now() + timeout;
    while CLOCK.now() < deadline {
        if predicate() {
            return true;
        }
        sleep(POLL);
    }
    predicate()
}

/// Drives the session until an asynchronous hotkey registration completes.
#[allow(dead_code)]
pub fn await_registered(
    mut tick: impl FnMut(),
    shortcuts: &dyn tessera_backend::GlobalHotkeyRegister,
) -> tessera_backend::OperationResult<tessera_backend::HotkeyRegisterOutcome> {
    let deadline = CLOCK.now() + crate::common::DEADLINE;
    loop {
        tick();
        if let Some(result) = shortcuts.poll_reregister_keymap().expect("poll succeeds") {
            return result;
        }
        assert!(
            CLOCK.now() < deadline,
            "the registration was never confirmed"
        );
        sleep(POLL);
    }
}
