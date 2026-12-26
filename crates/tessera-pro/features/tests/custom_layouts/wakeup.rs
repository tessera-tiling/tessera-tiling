// SPDX-License-Identifier: Elastic-2.0
//! What the controller loop sleeps on while a custom-layout evaluation runs.

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use tessera_app::ActiveCustomLayout;
use tessera_app::wiring::Clock;
use tessera_app_test_support::harness::{CONFIG, Fixture, Input, ManualClock, fixture};
use tessera_core::timing::POLL_INTERVAL;

use super::dispatch::{FakeEvaluator, GATE_BACKSTOP, hold_commands};
use super::install_sidecar;

/// A session whose custom layout has a command the sidecar has not answered:
/// the gate holds it until the test drops the returned sender.
fn session_with_a_pending_job(
    waker: Option<tessera_app::LayoutWaker>,
) -> (Fixture, ManualClock, std::sync::mpsc::Sender<()>) {
    let (release, sidecar) = hold_commands(FakeEvaluator {
        seen: Arc::new(Mutex::new(Vec::new())),
        problem: None,
    });
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    install_sidecar(&mut fx.session, sidecar, waker);
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    assert_eq!(
        fx.session.pending_custom_layouts(),
        1,
        "the evaluation is in flight"
    );
    (fx, clock, release)
}

/// Without a waker the answer arrives on a thread nothing announces: the
/// session asks for the fixed poll.
#[test]
fn a_pending_job_without_a_waker_asks_for_the_fixed_poll() {
    let (fx, clock, release) = session_with_a_pending_job(None);
    let deadline = fx.session.next_deadline().expect("a poll deadline");
    assert!(deadline <= clock.now() + POLL_INTERVAL);
    drop(release);
}

/// With a waker, the pending job asks for no poll and the finished
/// evaluation wakes the loop.
#[test]
fn a_pending_job_with_a_waker_needs_no_poll_and_wakes_the_loop() {
    let (woken, wake) = channel();
    let (fx, _clock, release) = session_with_a_pending_job(Some(Arc::new(move || {
        let _ = woken.send(());
    })));
    assert_eq!(fx.session.next_deadline(), None);
    drop(release);
    wake.recv_timeout(GATE_BACKSTOP)
        .expect("the finished evaluation woke the loop");
}
