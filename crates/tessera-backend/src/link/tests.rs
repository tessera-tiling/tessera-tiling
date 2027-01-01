// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::operation::TestClock;
use crate::timing::LINK_STEADY;
use crate::{ObservationStage, WindowId};
use std::cell::Cell;
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;

fn empty_snapshot() -> Snapshot {
    Snapshot {
        screen: Rect::new(0, 0, 1920, 1080).expect("screen"),
        active_window: None,
        windows: Vec::new(),
        workspace: WorkspaceId::new(0),
        workspaces: vec![WorkspaceId::new(0)],
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: vec![String::new()],
        workspace_keys: Vec::new(),
        outputs: Vec::new(),
    }
}

#[test]
fn a_changed_identity_is_a_restart_and_the_first_one_is_not() {
    let mut watch = IdentityWatch::new();
    assert_eq!(watch.observe(0x40_u64), None);
    assert_eq!(watch.observe(0x40), None);
    assert_eq!(
        watch.observe(0x52),
        Some(SessionInvalidation::SessionRestarted)
    );
    assert_eq!(watch.observe(0x52), None);
}

#[test]
fn one_loss_is_announced_and_stands_for_the_next_restart() {
    let watch = SessionWatch::default();
    assert_eq!(watch.drained(1), None);
    assert_eq!(
        watch.drained(2),
        Some(SessionInvalidation::SessionRestarted)
    );
    assert_eq!(watch.lose(), Some(SessionInvalidation::IntegrationLost));
    assert_eq!(watch.lose(), None);
    watch.restore();
    assert_eq!(watch.drained(3), None);
    assert_eq!(
        watch.drained(4),
        Some(SessionInvalidation::SessionRestarted)
    );
    assert_eq!(watch.lose(), Some(SessionInvalidation::IntegrationLost));
}

#[test]
fn only_a_refusal_cools_down_at_once() {
    let now = Instant::now();
    let after = |failure: DialFailure| {
        let mut backoff = Backoff::default();
        failure.record(&mut backoff, now);
        backoff.next_at()
    };
    assert_eq!(after(DialFailure::Refused), Some(now + MAX_COOLDOWN));
    for transient in [
        DialFailure::SocketAbsent,
        DialFailure::Disconnected,
        DialFailure::Io,
        DialFailure::Timeout,
        DialFailure::Contended,
    ] {
        assert!(after(transient).is_none_or(|at| at < now + MAX_COOLDOWN));
    }
}

fn down<T>(detail: &str, millis: u64) -> Redial<T> {
    Redial::Down {
        detail: detail.to_owned(),
        retry_in: Duration::from_millis(millis),
    }
}

#[test]
fn a_lost_link_is_dialed_at_the_pace_of_the_backoff_until_it_is_up() {
    let pace = RedialPace::default();
    let clock = TestClock::new();
    let dials = Cell::new(0);
    let dial = |answer: Result<u32, &'static str>| {
        let counted = || {
            dials.set(dials.get() + 1);
            answer
        };
        pace.dial(&clock, counted, |_| DialFailure::Contended)
    };
    assert_eq!(pace.not_before(), None);
    for wait in [0, 0, 100, 200] {
        assert_eq!(pace.due(clock.now()), clock.now());
        assert_eq!(dial(Err("taken")), down("taken", wait));
        clock.advance(Duration::from_millis(wait));
    }
    assert_eq!(pace.not_before(), Some(clock.now()));

    assert_eq!(dial(Err("taken")), down("taken", 400));
    clock.advance(Duration::from_millis(350));
    assert_eq!(dial(Ok(7)), down("taken", 50));
    assert_eq!(dials.get(), 5, "no dial runs before the backoff allows");

    clock.advance(Duration::from_millis(50));
    assert_eq!(dial(Ok(7)), Redial::Connected(7));
    assert_eq!(pace.not_before(), None);
    clock.advance(LINK_STEADY);
    assert_eq!(
        dial(Err("taken")),
        down("taken", 0),
        "the loss of a link that lasted starts afresh"
    );
}

#[test]
fn the_pause_is_counted_from_the_end_of_a_dial_that_took_long() {
    let pace = RedialPace::default();
    let clock = TestClock::new();
    let dials = Cell::new(0);
    let dial = || {
        let silent = || {
            dials.set(dials.get() + 1);
            clock.advance(MAX_COOLDOWN);
            Err::<(), _>("silent")
        };
        pace.dial(&clock, silent, |_| DialFailure::Timeout)
    };
    assert_eq!(dial(), down("silent", 0));
    assert_eq!(dial(), down("silent", 0));
    assert_eq!(dial(), down("silent", 100));
    assert_eq!(dial(), down("silent", 100));
    assert_eq!(dials.get(), 3, "the loop runs between two dials");
}

#[test]
fn a_link_that_ends_right_after_each_dial_is_paced_like_a_failed_dial() {
    let pace = RedialPace::default();
    let clock = TestClock::new();
    let dial = || pace.dial(&clock, || Ok::<_, &str>(7), |_| DialFailure::Io);
    for _ in 0..3 {
        assert_eq!(dial(), Redial::Connected(7));
        assert_eq!(
            pace.not_before(),
            None,
            "a link that is up has no next dial"
        );
    }
    for wait in [100, 200, 400, 800, 1600, 3200, 5000, 5000] {
        let gone = crate::IpcFault::Disconnected.to_string();
        assert_eq!(dial(), down(&gone, wait));
        clock.advance(Duration::from_millis(wait));
        assert_eq!(dial(), Redial::Connected(7));
    }
    clock.advance(LINK_STEADY);
    assert_eq!(dial(), Redial::Connected(7), "a link that lasted is free");
}

/// The first command on each new link runs into its deadline: the loop would do nothing but wait.
#[test]
fn a_peer_that_greets_and_then_answers_nothing_is_paced_like_a_failed_dial() {
    let pace = RedialPace::default();
    let clock = TestClock::new();
    let dial = || pace.dial(&clock, || Ok::<_, &str>(7), |_| DialFailure::Io);
    for _ in 0..3 {
        assert_eq!(dial(), Redial::Connected(7));
        clock.advance(crate::timing::IPC_COMMAND_DEADLINE);
    }
    let gone = crate::IpcFault::Disconnected.to_string();
    assert_eq!(dial(), down(&gone, 100));
}

#[test]
fn a_named_accepted_version_is_dialed_once_more() {
    let mut dials = Vec::new();
    let mut dial = |first: Result<u32, u32>| {
        redial_at_accepted_version(
            first,
            &[8, 9],
            |named| Some(*named),
            |version| {
                dials.push(version);
                Err(version)
            },
        )
    };
    assert_eq!(dial(Ok(1)), Ok(1));
    assert_eq!(dial(Err(7)), Err(7));
    // The second answer stands, even when it names an accepted version again.
    assert_eq!(dial(Err(8)), Err(8));
    assert_eq!(dials, [8]);
}

#[test]
fn the_first_loss_of_an_outage_drops_the_held_drags_once() {
    let suspended = AtomicBool::new(false);
    let cache = SnapshotCache::new();
    let mut held = HeldDrags::default();
    held.hold(WindowId::new(1), ());
    cache
        .tick_with(|| Ok(Vec::new()), || Ok(empty_snapshot()))
        .expect("the inventory is read");
    assert!(!cache.is_empty());
    assert!(suspend_for_loss(&suspended, &mut held, &cache));
    assert!(held.windows().is_empty());
    assert!(cache.is_empty(), "the lost peer's inventory is dropped");
    held.hold(WindowId::new(2), ());
    assert!(!suspend_for_loss(&suspended, &mut held, &cache));
    assert_eq!(held.windows().len(), 1);
}

/// One tick over a link that is up or down as `up` says at each relink, and whose reads
/// answer as `reads` says, each failed read finding the link gone.
fn run_tick(up: &[bool], reads: &[bool]) -> (BackendTick, usize, usize) {
    let connected = Cell::new(true);
    let (mut relinks, mut read) = (0, 0);
    let tick = tick_across_loss(
        &SnapshotCache::new(),
        vec![BackendEvent::WindowAppeared(WindowId::new(7))],
        |events| {
            connected.set(up[relinks]);
            relinks += 1;
            if connected.get() {
                return Ok(());
            }
            events.push(BackendEvent::WindowDisappeared(WindowId::new(7)));
            Err(ObservationFailure {
                stage: ObservationStage::Integration,
                detail: "gone".to_owned(),
            })
        },
        || {
            let answered = reads[read];
            read += 1;
            if answered {
                return Ok(empty_snapshot());
            }
            connected.set(false);
            Err(BackendError::malformed("snapshot", "closed"))
        },
        || connected.get(),
    )
    .expect("a tick");
    (tick, relinks, read)
}

fn stages(tick: &BackendTick) -> Vec<ObservationStage> {
    tick.failures.iter().map(|failure| failure.stage).collect()
}

#[test]
fn a_link_lost_during_the_read_is_that_ticks_outage_not_an_inventory_failure() {
    let (tick, relinks, reads) = run_tick(&[true, false], &[false]);
    assert_eq!((relinks, reads), (2, 1));
    assert_eq!(stages(&tick), [ObservationStage::Integration]);
    assert!(tick.snapshot.is_none());
    assert_eq!(
        tick.events,
        [
            BackendEvent::WindowAppeared(WindowId::new(7)),
            BackendEvent::WindowDisappeared(WindowId::new(7))
        ],
        "the drained events survive the second pass"
    );
}

#[test]
fn a_second_loss_in_the_same_tick_is_not_retried() {
    let (tick, relinks, reads) = run_tick(&[true, true], &[false, false]);
    assert_eq!((relinks, reads), (2, 2));
    assert_eq!(stages(&tick), [ObservationStage::Snapshot]);
    assert_eq!(tick.events.len(), 1);
}
