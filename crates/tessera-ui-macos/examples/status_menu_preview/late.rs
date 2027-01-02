// SPDX-License-Identifier: GPL-3.0-or-later
//! Waiting for what AppKit shows some time after a key press.

use std::rc::Rc;
use std::time::Duration;

/// How long [`when`] looks, and how long it waits between two looks.
pub const LIMIT: Duration = Duration::from_secs(5);
const TURN: Duration = Duration::from_millis(100);

/// Runs a step after a delay: a timer of the run loop, so the menu goes on tracking.
pub type Later = fn(Duration, Box<dyn Fn()>);

/// Runs `then` as soon as `ready` holds, and after [`LIMIT`] when it never does.
pub fn when(later: Later, ready: impl Fn() -> bool + 'static, then: impl Fn() + 'static) {
    look(later, Rc::new(ready), Rc::new(then), LIMIT);
}

fn look(later: Later, ready: Rc<dyn Fn() -> bool>, then: Rc<dyn Fn()>, left: Duration) {
    if ready() {
        return then();
    }
    let Some(left) = left.checked_sub(TURN) else {
        return then();
    };
    later(
        TURN,
        Box::new(move || look(later, Rc::clone(&ready), Rc::clone(&then), left)),
    );
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use tessera_ui_test_support::assert_eq;

    use super::when;

    /// The looks that `when` took before each run of its step, for a submenu that opens at the
    /// look number `opens`.
    fn runs(opens: u32) -> Vec<u32> {
        let (looks, told) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(Vec::new())));
        let (seen, heard) = (Rc::clone(&looks), Rc::clone(&told));
        when(
            |_, step| step(),
            move || {
                looks.set(looks.get() + 1);
                looks.get() >= opens
            },
            move || heard.borrow_mut().push(seen.get()),
        );
        told.take()
    }

    #[test]
    fn a_submenu_that_opens_late_is_seen_once() {
        assert_eq!(runs(1), [1]);
        assert_eq!(runs(20), [20]);
    }

    #[test]
    fn a_submenu_that_never_opens_ends_the_wait() {
        assert_eq!(runs(u32::MAX), [51]);
    }
}
