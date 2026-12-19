// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Instant;

use tessera_core::geometry::Rect;

use super::common::*;

#[test]
fn two_outputs_planned_together_converge_independently() {
    let t0 = Instant::now();
    let left = Rect::new(0, 0, 1920, 1080).unwrap();
    let right = Rect::new(1920, 0, 1280, 1024).unwrap();
    let off = Rect::new(2000, 50, 800, 600).unwrap();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), left), place(wid(2), right)]);
    let observed = [seen(wid(1), left), seen(wid(2), off)];

    let r = c.reconcile(&observed, &none(), t0);
    assert_eq!(r.corrections, vec![request(wid(2), right)]);
    assert_eq!(r.divergences, vec![mismatch(wid(2), right, off, 1)]);
    assert_eq!(r.pending, vec![]);

    let r = c.reconcile(&observed, &none(), at(t0, 100));
    assert_eq!(r.corrections, vec![]);
    assert_eq!(r.divergences, vec![]);
    assert_eq!(r.pending, vec![wid(2)]);

    let r = c.reconcile(&observed, &none(), at(t0, 500));
    assert_eq!(r.corrections, vec![request(wid(2), right)]);
    assert_eq!(r.divergences, vec![mismatch(wid(2), right, off, 2)]);

    let given_up = exhausted(mismatch(wid(2), right, off, 2));
    let r = c.reconcile(&observed, &none(), at(t0, 1000));
    assert_eq!(r.corrections, vec![]);
    assert_eq!(r.divergences, vec![given_up]);

    // The left output's window keeps its own budget: displaced now, it gets
    // its first request while the right one stays given up.
    let displaced = Rect::new(10, 10, 1900, 1060).unwrap();
    let r = c.reconcile(
        &[seen(wid(1), displaced), seen(wid(2), off)],
        &none(),
        at(t0, 1100),
    );
    assert_eq!(r.corrections, vec![request(wid(1), left)]);
    assert_eq!(
        r.divergences,
        vec![mismatch(wid(1), left, displaced, 1), given_up]
    );
}
