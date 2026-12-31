// SPDX-License-Identifier: GPL-3.0-or-later
//! Waiting for what AppKit shows some time after a key press.

use std::rc::Rc;
use std::time::Duration;

/// How long [`when`] looks, and how long it waits between two looks.
pub const LIMIT: Duration = Duration::from_secs(5);
const TURN: Duration = Duration::from_millis(100);

/// Runs a step after a delay: a timer of the run loop, so the menu goes on tracking.
pub type Later = fn(Duration, Box<dyn Fn()>);

/// Runs `then` as soon as `ready` holds, or with `false` when it does not within [`LIMIT`].
pub fn when(later: Later, ready: impl Fn() -> bool + 'static, then: impl Fn(bool) + 'static) {
    look(later, Rc::new(ready), Rc::new(then), LIMIT);
}

fn look(later: Later, ready: Rc<dyn Fn() -> bool>, then: Rc<dyn Fn(bool)>, left: Duration) {
    if ready() {
        return then(true);
    }
    let Some(left) = left.checked_sub(TURN) else {
        return then(false);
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

    /// What `when` answers about a submenu that opens at the look number `opens`.
    fn answers(opens: u32) -> Vec<bool> {
        let (looks, told) = (Cell::new(0), Rc::new(RefCell::new(Vec::new())));
        let heard = Rc::clone(&told);
        when(
            |_, step| step(),
            move || {
                looks.set(looks.get() + 1);
                looks.get() >= opens
            },
            move |open| heard.borrow_mut().push(open),
        );
        told.take()
    }

    #[test]
    fn a_submenu_that_opens_late_is_seen_once() {
        assert_eq!(answers(1), [true]);
        assert_eq!(answers(20), [true]);
    }

    #[test]
    fn a_submenu_that_never_opens_ends_the_wait() {
        assert_eq!(answers(u32::MAX), [false]);
    }
}
