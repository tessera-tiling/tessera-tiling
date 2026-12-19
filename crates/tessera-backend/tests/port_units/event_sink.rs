// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::events::{queue::EVENT_QUEUE_LIMIT, sink::*};
use tessera_core::rules::Eligibility;

use tessera_core::rules::IneligibleReason;

type Window = u64;
const A: Window = 0xA;
const B: Window = 0xB;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Ev {
    Created(Window),
    Destroyed(Window),
    Moved(Window),
    StateChanged(Window),
    Cloaked(Window),
    Uncloaked(Window),
    Renamed(Window),
    DisplayChanged,
    Hotkey(i32),
    PickEnded(Option<Window>),
    Lost,
}

impl SinkEvent for Ev {
    type Key = Window;

    fn lifecycle(&self) -> Lifecycle<Window> {
        match *self {
            Self::Created(w) => Lifecycle::Shown(w),
            Self::Uncloaked(w) => Lifecycle::Uncloaked(w),
            Self::Renamed(w) => Lifecycle::Renamed(w),
            Self::Destroyed(w) | Self::Cloaked(w) => Lifecycle::Left(w),
            _ => Lifecycle::Other,
        }
    }

    fn shown(window: Window) -> Self {
        Self::Created(window)
    }

    fn coalesces(&self) -> bool {
        matches!(self, Self::Moved(_) | Self::Renamed(_))
    }

    fn survives_flood(&self) -> bool {
        matches!(self, Self::PickEnded(_) | Self::Hotkey(_))
    }

    fn lost() -> Self {
        Self::Lost
    }
}

type Sink = EventSink<Ev>;

#[test]
fn a_destroy_is_reported_only_for_a_window_seen_as_top_level() {
    let sink = Sink::default();
    sink.push(Ev::Destroyed(A));
    assert_eq!(sink.take(), []);
    sink.push(Ev::Created(A));
    sink.push(Ev::Destroyed(A));
    sink.push(Ev::Destroyed(A));
    assert_eq!(sink.take(), [Ev::Created(A), Ev::Destroyed(A)]);
}

#[test]
fn a_deferred_show_is_reported_once_the_title_answers() {
    let sink = Sink::default();
    sink.defer(A, Ev::Created(A));
    sink.settle(|_| Eligibility::Undecided);
    assert_eq!(
        sink.take(),
        [],
        "still unanswered: nothing announced, nothing lost"
    );
    sink.settle(|_| Eligibility::Manageable);
    assert_eq!(sink.take(), [Ev::Created(A)]);
    sink.settle(|_| panic!("settled windows are not asked again"));
    assert_eq!(sink.take(), []);
}

#[test]
fn a_deferred_window_found_untitled_or_gone_is_forgotten() {
    let sink = Sink::default();
    sink.defer(A, Ev::Created(A));
    sink.settle(|_| Eligibility::Ineligible(IneligibleReason::NoTitle));
    sink.settle(|_| panic!("a rejected window is not asked again"));
    assert_eq!(sink.take(), []);
}

#[test]
fn a_deferred_window_destroyed_meanwhile_is_not_announced() {
    let sink = Sink::default();
    sink.defer(A, Ev::Created(A));
    sink.push(Ev::Destroyed(A));
    sink.settle(|_| panic!("a destroyed window is not asked again"));
    assert_eq!(sink.take(), []);
}

#[test]
fn a_window_is_deferred_once_and_by_its_first_event() {
    let sink = Sink::default();
    sink.defer(A, Ev::Created(A));
    sink.defer(A, Ev::Renamed(A));
    sink.defer(B, Ev::Created(B));
    sink.settle(|_| Eligibility::Manageable);
    assert_eq!(sink.take(), [Ev::Created(A), Ev::Created(B)]);
}

#[test]
fn a_deferred_window_announced_by_another_path_is_not_announced_again() {
    // The rename or uncloak that arrives while the show waits is the appearance.
    for (other, announced) in [
        (Ev::Created(A), Ev::Created(A)),
        (Ev::Renamed(A), Ev::Created(A)),
        (Ev::Uncloaked(A), Ev::Uncloaked(A)),
    ] {
        let sink = Sink::default();
        sink.defer(A, Ev::Created(A));
        sink.push(other);
        sink.settle(|_| Eligibility::Manageable);
        assert_eq!(sink.take(), [announced], "{other:?}");
    }
}

#[test]
fn an_announcement_during_the_recheck_is_not_repeated() {
    let sink = Sink::default();
    sink.defer(A, Ev::Created(A));
    // The producer thread announces the window while `settle` waits on the window's answer.
    sink.settle(|window| {
        sink.push(Ev::Renamed(window));
        Eligibility::Manageable
    });
    assert_eq!(sink.take(), [Ev::Created(A)]);
}

#[test]
fn a_full_deferral_list_asks_for_a_resync() {
    let sink = Sink::default();
    for id in 0..=EVENT_QUEUE_LIMIT {
        let window = id as Window + 1;
        sink.defer(window, Ev::Created(window));
    }
    assert_eq!(sink.take(), [Ev::Lost]);
}

#[test]
fn a_cloaked_window_leaves_once_and_its_later_hide_is_dropped() {
    let sink = Sink::default();
    sink.push(Ev::Created(A));
    sink.push(Ev::Cloaked(A));
    sink.push(Ev::Destroyed(A));
    assert_eq!(sink.take(), [Ev::Created(A), Ev::Cloaked(A)]);
}

#[test]
fn an_uncloak_of_an_already_announced_window_is_dropped() {
    let sink = Sink::default();
    // A shown-while-cloaked window: the producer dropped its Show, the uncloak announces it.
    sink.push(Ev::Uncloaked(A));
    // A window already announced by its Show.
    sink.push(Ev::Created(B));
    sink.push(Ev::Uncloaked(B));
    assert_eq!(sink.take(), [Ev::Uncloaked(A), Ev::Created(B)]);
    // Cloaked then uncloaked again is a fresh appearance.
    sink.push(Ev::Cloaked(A));
    sink.push(Ev::Uncloaked(A));
    assert_eq!(sink.take(), [Ev::Cloaked(A), Ev::Uncloaked(A)]);
}

#[test]
fn a_cloak_of_a_window_never_known_is_dropped() {
    let sink = Sink::default();
    sink.push(Ev::Cloaked(A));
    assert_eq!(sink.take(), []);
}

#[test]
fn the_first_rename_of_an_unknown_window_is_its_appearance() {
    let sink = Sink::default();
    sink.push(Ev::Renamed(A));
    sink.push(Ev::Renamed(A));
    sink.push(Ev::Renamed(A));
    assert_eq!(sink.take(), [Ev::Created(A), Ev::Renamed(A)]);
    sink.push(Ev::Destroyed(A));
    assert_eq!(sink.take(), [Ev::Destroyed(A)], "the window is known");
}

#[test]
fn a_rename_of_a_known_window_is_metadata_and_collapses_while_pending() {
    let sink = Sink::default();
    sink.push(Ev::Created(A));
    sink.push(Ev::Renamed(A));
    sink.push(Ev::Renamed(A));
    assert_eq!(sink.take(), [Ev::Created(A), Ev::Renamed(A)]);
}

#[test]
fn the_waker_runs_once_per_queued_event_and_never_for_dropped_noise() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let sink = Sink::default();
    let calls = std::sync::Arc::new(AtomicUsize::new(0));
    sink.set_waker({
        let calls = std::sync::Arc::clone(&calls);
        move || {
            calls.fetch_add(1, Ordering::SeqCst);
        }
    });
    // Dropped as unknown: a destroy without a top-level sighting queues nothing.
    sink.push(Ev::Destroyed(A));
    // Queued: the appearance and the first move each wake once ...
    sink.push(Ev::Created(A));
    sink.push(Ev::Moved(A));
    // ... while the repeat of the pending move collapses and stays silent.
    sink.push(Ev::Moved(A));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn a_hotkey_survives_a_full_queue() {
    let sink = Sink::default();
    for _ in 0..EVENT_QUEUE_LIMIT {
        sink.push(Ev::DisplayChanged);
    }
    sink.push(Ev::Hotkey(7));
    let taken = sink.take();
    assert_eq!(taken.last(), Some(&Ev::Hotkey(7)));
    assert_eq!(taken[0], Ev::Lost, "the evicted event is reported");
}

#[test]
fn the_end_of_a_pick_is_kept_even_when_the_queue_is_full() {
    let sink = Sink::default();
    for _ in 0..EVENT_QUEUE_LIMIT {
        sink.push(Ev::DisplayChanged);
    }
    sink.push(Ev::PickEnded(Some(A)));
    let taken = sink.take();
    assert_eq!(taken.last(), Some(&Ev::PickEnded(Some(A))));
    assert_eq!(taken[0], Ev::Lost, "the evicted event is reported");
}

#[test]
fn consecutive_moves_of_one_window_collapse_to_one() {
    let sink = Sink::default();
    for _ in 0..5 {
        sink.push(Ev::Moved(A));
    }
    assert_eq!(sink.take(), [Ev::Moved(A)]);
}

#[test]
fn a_move_is_kept_when_something_else_happened_since_the_last_one() {
    let sink = Sink::default();
    sink.push(Ev::Moved(A));
    sink.push(Ev::Moved(B));
    sink.push(Ev::Moved(A));
    sink.push(Ev::StateChanged(A));
    sink.push(Ev::Moved(A));
    assert_eq!(
        sink.take(),
        [
            Ev::Moved(A),
            Ev::Moved(B),
            Ev::Moved(A),
            Ev::StateChanged(A),
            Ev::Moved(A)
        ]
    );
}

#[test]
fn other_repeated_events_are_not_collapsed() {
    let sink = Sink::default();
    sink.push(Ev::StateChanged(A));
    sink.push(Ev::StateChanged(A));
    sink.push(Ev::DisplayChanged);
    sink.push(Ev::DisplayChanged);
    assert_eq!(sink.take().len(), 4);
}

#[test]
fn take_empties_the_queue() {
    let sink = Sink::default();
    sink.push(Ev::DisplayChanged);
    assert_eq!(sink.take(), [Ev::DisplayChanged]);
    assert_eq!(sink.take(), []);
}

#[test]
fn past_the_limit_events_are_dropped_and_the_next_drain_leads_with_lost() {
    let sink = Sink::default();
    for _ in 0..EVENT_QUEUE_LIMIT + 10 {
        sink.push(Ev::DisplayChanged);
    }
    let taken = sink.take();
    assert_eq!(taken.len(), EVENT_QUEUE_LIMIT + 1);
    assert_eq!(taken[0], Ev::Lost);
    assert!(taken[1..].iter().all(|e| *e == Ev::DisplayChanged));
    assert_eq!(sink.take(), [], "the loss is reported once");
}

#[test]
fn exactly_the_limit_loses_nothing() {
    let sink = Sink::default();
    for _ in 0..EVENT_QUEUE_LIMIT {
        sink.push(Ev::DisplayChanged);
    }
    assert_eq!(sink.take().len(), EVENT_QUEUE_LIMIT);
}

#[test]
fn enumeration_seeds_the_live_windows_so_their_destroy_is_reported() {
    let sink = Sink::default();
    let listed = sink
        .enumerate(
            || Ok::<_, ()>(vec![A, B]),
            |window| window,
            |window| window == A,
        )
        .unwrap();
    assert_eq!(listed, [A, B], "the listing is returned whole");
    sink.push(Ev::Destroyed(A));
    sink.push(Ev::Destroyed(B));
    assert_eq!(sink.take(), [Ev::Destroyed(A)]);
}

#[test]
fn a_failed_listing_returns_its_error_and_seeds_nothing() {
    let sink = Sink::default();
    let result = sink.enumerate(
        || Err::<Vec<Window>, _>("denied"),
        |window| window,
        |_| true,
    );
    assert_eq!(result, Err("denied"));
    sink.push(Ev::Destroyed(A));
    assert_eq!(sink.take(), []);
}
