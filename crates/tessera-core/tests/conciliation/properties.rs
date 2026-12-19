// SPDX-License-Identifier: GPL-3.0-or-later
//! Properties of the conciliator against a simulated window manager.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};
use tessera_core::conciliation::*;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use super::common::*;
use super::sim_wm::{Behaviour, SimWm};
use crate::conciliation::rects::rect;

const TICK_MS: u64 = 100;
const TICKS: u64 = 80;
const WINDOW_SIZE: u32 = 100;

fn config(seed: u64) -> ProptestConfig {
    ProptestConfig {
        cases: 256,
        failure_persistence: None,
        rng_seed: RngSeed::Fixed(seed),
        ..ProptestConfig::default()
    }
}

fn behaviour() -> impl Strategy<Value = Behaviour> {
    prop_oneof![
        Just(Behaviour::Obey),
        (WINDOW_SIZE..=2 * WINDOW_SIZE).prop_map(|min_height| Behaviour::Clamp { min_height }),
        Just(Behaviour::Reject),
        Just(Behaviour::Ignore),
    ]
}

/// One window per entry: its behaviour and where it starts.
fn fleet() -> impl Strategy<Value = Vec<(Behaviour, i32, i32)>> {
    prop::collection::vec((behaviour(), -50i32..=600, -50i32..=300), 1..=5)
}

fn id(index: usize) -> WindowId {
    wid(index as u64 + 1)
}

fn target(index: usize) -> Rect {
    let x = i32::try_from(index).expect("small index") * 150;
    rect(x, 0, WINDOW_SIZE, WINDOW_SIZE)
}

fn setup(fleet: &[(Behaviour, i32, i32)], latency_ms: u64) -> (SimWm, LayoutConciliator) {
    let mut wm = SimWm::new(Duration::from_millis(latency_ms));
    let mut c = conciliator();
    let mut plan = Vec::new();
    for (index, &(behaviour, x, y)) in fleet.iter().enumerate() {
        wm.add(id(index), rect(x, y, 80, 80), behaviour);
        plan.push(place(id(index), target(index)));
    }
    c.plan_frames(&plan);
    (wm, c)
}

/// One full round: the WM answers what is due, then the conciliator judges.
fn tick(wm: &mut SimWm, c: &mut LayoutConciliator, now: Instant) -> Reconciliation {
    for answer in wm.answers(now) {
        c.settle(answer);
    }
    let result = c.reconcile(&wm.observe(), &wm.held(), now);
    wm.receive(&result.corrections, now);
    result
}

fn correction_window(correction: &Correction) -> WindowId {
    match *correction {
        Correction::RequestFrame { window, .. }
        | Correction::Iconify { window }
        | Correction::MoveToWorkspace { window, .. } => window,
    }
}

/// Budgets a never-satisfied order can spend within `horizon`, and how many
/// re-arms it is certain to get. A round spends its attempts (the last one
/// judged `settle_timeout` after it is sent), then the order rests for a
/// cooldown that doubles from `REARM_FLOOR` (the horizon ends before the ceiling matters). Returns
/// (rounds that may start before `horizon`, rounds certain to start after the
/// first, allowing one tick of lateness per start).
fn rounds_within(policy: RetryPolicy, horizon: Duration) -> (u32, u32) {
    let exhausted_after = policy.settle_timeout * u32::from(policy.max_attempts);
    let tick = Duration::from_millis(TICK_MS);
    let (mut earliest, mut latest) = (Duration::ZERO, Duration::ZERO);
    let (mut rounds, mut certain) = (1, 0);
    let mut cooldown = REARM_FLOOR;
    loop {
        earliest += exhausted_after + cooldown;
        latest += exhausted_after + cooldown + 2 * tick;
        if latest <= horizon {
            certain += 1;
        }
        if earliest >= horizon {
            return (rounds, certain);
        }
        rounds += 1;
        cooldown *= 2;
    }
}

proptest! {
    #![proptest_config(config(0xC0C1_1AA7_0001))]
    /// A window that never reaches its frame costs at most `max_attempts` requests.
    #[test]
    fn prop_never_exceeds_budget(fleet in fleet(), latency_ms in 0u64..=1500) {
        let t0 = Instant::now();
        let (mut wm, mut c) = setup(&fleet, latency_ms);
        let mut sent: BTreeMap<WindowId, u8> = BTreeMap::new();
        let mut ever_satisfied = BTreeMap::new();
        for step in 0..TICKS {
            let r = tick(&mut wm, &mut c, at(t0, step * TICK_MS));
            for correction in &r.corrections {
                *sent.entry(correction_window(correction)).or_default() += 1;
            }
            for index in 0..fleet.len() {
                if wm.frame(id(index)) == target(index) {
                    ever_satisfied.insert(id(index), true);
                }
            }
        }
        let policy = RetryPolicy::default();
        let (rounds, rearms) = rounds_within(policy, Duration::from_millis(TICKS * TICK_MS));
        let budget = u32::from(policy.max_attempts) * rounds;
        for index in 0..fleet.len() {
            let count = u32::from(sent.get(&id(index)).copied().unwrap_or(0));
            // Satisfied orders refill their budget; only the others are bounded per round.
            if !ever_satisfied.contains_key(&id(index)) {
                prop_assert!(count <= budget, "{count} requests, bound {budget}");
            }
            // Alone (the gate spaces neighbours' requests out), a window that
            // ignores every request is given up on, then re-armed.
            if fleet.len() == 1 && matches!(fleet[index].0, Behaviour::Ignore) && rearms > 0 {
                prop_assert!(count > u32::from(policy.max_attempts), "never re-armed: {count} requests");
            }
        }
    }

    /// A window under the user's hand gets no request, divergence or wait.
    #[test]
    fn prop_held_window_is_never_corrected(
        fleet in fleet(),
        latency_ms in 0u64..=600,
        drag_from in 0u64..TICKS,
        drag_len in 1u64..TICKS,
    ) {
        let t0 = Instant::now();
        let (mut wm, mut c) = setup(&fleet, latency_ms);
        let dragged = id(0);
        for step in 0..TICKS {
            wm.drag(dragged, (drag_from..drag_from + drag_len).contains(&step));
            let r = tick(&mut wm, &mut c, at(t0, step * TICK_MS));
            if wm.held().contains(&dragged) {
                prop_assert!(!r.corrections.iter().any(|c| correction_window(c) == dragged));
                prop_assert!(!r.divergences.iter().any(|d| d.window == dragged));
                prop_assert!(!r.explained.iter().any(|o| o.window == dragged));
                prop_assert!(!r.pending.contains(&dragged));
            }
        }
    }

    /// Judging again at the same instant, with nothing new observed, sends nothing more.
    #[test]
    fn prop_reconcile_is_idempotent_per_instant(
        fleet in fleet(),
        latency_ms in 0u64..=600,
        steps in 1u64..TICKS,
    ) {
        let t0 = Instant::now();
        let (mut wm, mut c) = setup(&fleet, latency_ms);
        for step in 0..steps {
            tick(&mut wm, &mut c, at(t0, step * TICK_MS));
        }
        let now = at(t0, steps * TICK_MS);
        for answer in wm.answers(now) {
            c.settle(answer);
        }
        let observed = wm.observe();
        let first = c.reconcile(&observed, &none(), now);
        let second = c.reconcile(&observed, &none(), now);
        prop_assert!(second.corrections.is_empty(), "first {first:?}, second {second:?}");
        prop_assert_eq!(first.explained, second.explained);
    }

    /// Obeying and clamping windows end where the plan puts them and stop asking;
    /// the others are re-armed after a cooldown, so they may ask again.
    #[test]
    fn prop_converges_against_simulated_wm(fleet in fleet(), latency_ms in 0u64..=1200) {
        let t0 = Instant::now();
        let (mut wm, mut c) = setup(&fleet, latency_ms);
        let mut last = Reconciliation::default();
        for step in 0..TICKS {
            last = tick(&mut wm, &mut c, at(t0, step * TICK_MS));
        }
        let settles = |window: WindowId| {
            (0..fleet.len()).any(|i| {
                id(i) == window && matches!(fleet[i].0, Behaviour::Obey | Behaviour::Clamp { .. })
            })
        };
        prop_assert!(
            !last.corrections.iter().any(|c| settles(correction_window(c))),
            "still asking: {last:?}"
        );
        prop_assert!(!last.pending.iter().any(|w| settles(*w)), "still waiting: {last:?}");
        for (index, &(behaviour, _, _)) in fleet.iter().enumerate() {
            let frame = wm.frame(id(index));
            let goal = target(index);
            match behaviour {
                Behaviour::Obey => prop_assert_eq!(frame, goal),
                Behaviour::Clamp { min_height } => {
                    prop_assert_eq!(
                        (frame.x(), frame.y(), frame.width(), frame.height()),
                        (goal.x(), goal.y(), goal.width(), WINDOW_SIZE.max(min_height))
                    );
                }
                Behaviour::Reject | Behaviour::Ignore => {}
            }
        }
    }
}
