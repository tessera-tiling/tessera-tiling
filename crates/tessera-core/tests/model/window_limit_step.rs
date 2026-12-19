// SPDX-License-Identifier: GPL-3.0-or-later
//! The window limit orders an iconify once per stay over the limit.

use tessera_core::layout::WindowId;
use tessera_core::window_limit::{LimitIconified, limit_step};

fn id(raw: u64) -> WindowId {
    WindowId::new(raw)
}

#[test]
fn an_excess_window_is_ordered_iconified_once_per_stay() {
    let (state, orders) = limit_step(LimitIconified::default(), &[], &[id(1), id(2)]);
    assert_eq!(orders.iconify, vec![id(1), id(2)]);
    assert!(orders.withdraw.is_empty());

    let (state, orders) = limit_step(state, &[], &[id(1), id(2), id(3)]);
    assert_eq!(
        orders.iconify,
        vec![id(3)],
        "asked again for a known window"
    );
    assert!(orders.withdraw.is_empty());
    drop(state);
}

#[test]
fn a_placed_window_withdraws_its_order_and_rearms_the_limit() {
    let (state, _) = limit_step(LimitIconified::default(), &[], &[id(1)]);

    let (state, orders) = limit_step(state, &[id(1), id(9)], &[]);
    assert_eq!(
        orders.withdraw,
        vec![id(1)],
        "only ordered windows withdraw"
    );
    assert!(orders.iconify.is_empty());

    let (_, orders) = limit_step(state, &[], &[id(1)]);
    assert_eq!(orders.iconify, vec![id(1)], "a new stay orders anew");
}

#[test]
fn a_window_that_is_gone_rearms_the_limit() {
    let (mut state, _) = limit_step(LimitIconified::default(), &[], &[id(1), id(2)]);
    state.retain(|window| *window != id(1));

    let (_, orders) = limit_step(state, &[], &[id(1), id(2)]);
    assert_eq!(orders.iconify, vec![id(1)]);
}
