// SPDX-License-Identifier: GPL-3.0-or-later
//! The polling budget of one backend tick: how often the session reads the
//! inventory per reconcile.

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

use tessera_backend::{BackendEvent, WindowId};

#[test]
fn one_reconcile_reads_the_inventory_once() {
    let (mut fx, calls) = counting_fixture(CONFIG);
    let ticks = [
        ("idle", Vec::new()),
        (
            "frame change",
            vec![BackendEvent::WindowFrameChanged {
                window: WindowId::new(1),
                frame: off_plan_frame(),
            }],
        ),
        (
            "focus change",
            vec![BackendEvent::ActiveWindowChanged(Some(WindowId::new(2)))],
        ),
    ];

    for (name, events) in ticks {
        fx.shared.events.lock().unwrap().extend(events);
        fx.session.handle(Input::Tick).result.unwrap();

        let counted = std::mem::take(&mut *calls.lock().unwrap());
        assert_eq!(
            counted.inventory_reads(),
            1,
            "{name} tick read the inventory {} times: {counted:?}",
            counted.inventory_reads()
        );
    }
}
