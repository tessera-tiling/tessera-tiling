// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::{sync::mpsc, time::Duration};
use tessera_ui_test_support::{assert_eq, assert_ne};

fn preparing() -> (PicturePlayer, u64) {
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    let still = player.event(
        0,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    let ticket = past_the_still(&mut player, 0, still).prepare.unwrap().0;
    (player, ticket)
}

#[test]
fn repeated_empty_input_does_not_redraw_or_change_the_next_ticket() {
    let mut player = PicturePlayer::default();
    let empty = playback_spec(true);
    player.event(0, PictureEvent::Input(Box::new(empty.clone())));
    let cancellation = player.cancellation();
    assert_eq!(
        player.event(1, PictureEvent::Input(Box::new(empty))),
        PictureAction::default()
    );
    assert!(cancellation.shares_with(&player.cancellation()));
    assert!(!cancellation.is_cancelled());
    player.event(2, PictureEvent::Input(Box::new(playback_test_spec())));
    let first = player.event(
        3,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    assert_eq!(first.prepare.unwrap().0, 1);
}

#[test]
fn clearing_a_shown_frame_redraws_once() {
    let (mut player, ticket) = preparing();
    assert!(
        player
            .event(
                0,
                PictureEvent::Prepared {
                    ticket,
                    duration_ms: 0,
                    loop_ms: 0,
                    frame_ms: 1,
                    letters_pending: false,
                }
            )
            .show
            .is_some()
    );
    let empty = playback_spec(true);
    assert!(
        player
            .event(1, PictureEvent::Input(Box::new(empty.clone())))
            .clear
    );
    assert_eq!(
        player.event(2, PictureEvent::Input(Box::new(empty))),
        PictureAction::default()
    );
}

#[test]
fn repeated_input_is_inert_in_each_playback_state() {
    for state in 0..5 {
        let spec = playback_test_spec();
        let (mut player, ticket) = preparing();
        match state {
            0 => {}
            1 => {
                player.event(0, PictureEvent::Busy { ticket });
            }
            2 => {
                player.event(
                    0,
                    PictureEvent::Prepared {
                        ticket,
                        duration_ms: 0,
                        loop_ms: 0,
                        frame_ms: 20,
                        letters_pending: false,
                    },
                );
            }
            3 => {
                player.event(
                    0,
                    PictureEvent::Prepared {
                        ticket,
                        duration_ms: 100,
                        loop_ms: 100,
                        frame_ms: 20,
                        letters_pending: false,
                    },
                );
            }
            _ => {
                player.event(0, PictureEvent::Failed { ticket });
            }
        }
        let cancellation = player.cancellation();
        assert_eq!(
            player.event(1, PictureEvent::Input(Box::new(spec))),
            PictureAction::default()
        );
        assert!(cancellation.shares_with(&player.cancellation()));
        assert!(!cancellation.is_cancelled());
        if state == 1 {
            assert_ne!(
                player.event(20, PictureEvent::Wake).prepare.unwrap().0,
                ticket
            );
        }
    }
}

#[test]
fn empty_events_do_not_clear_a_picture_that_is_already_empty() {
    let mut player = PicturePlayer::default();
    assert_eq!(
        player.event(0, PictureEvent::Empty),
        PictureAction::default()
    );
    let cancellation = player.cancellation();
    assert_eq!(
        player.event(1, PictureEvent::Empty),
        PictureAction::default()
    );
    assert!(cancellation.shares_with(&player.cancellation()));
}

#[test]
fn empty_visibility_and_invalidation_do_not_reset_the_player() {
    let mut player = PicturePlayer::default();
    let token = player.cancellation();
    assert_eq!(
        player.event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true
            }
        ),
        PictureAction::default()
    );
    for event in [
        PictureEvent::SourceChanged,
        PictureEvent::ScaleChanged,
        PictureEvent::ThemeChanged,
    ] {
        assert_eq!(player.event(1, event), PictureAction::default());
    }
    assert!(token.shares_with(&player.cancellation()));
    assert!(!token.is_cancelled());
}

#[test]
fn failure_and_oversize_do_not_clear_a_frame_that_was_never_shown() {
    let (mut player, ticket) = preparing();
    assert!(!player.event(1, PictureEvent::Failed { ticket }).clear);
    let mut player = PicturePlayer::default();
    let mut input = playback_test_spec();
    input.still_bytes = None;
    assert!(!player.event(0, PictureEvent::Input(Box::new(input))).clear);
}

#[test]
fn changing_picture_size_scale_theme_motion_or_visibility_still_invalidates() {
    for field in 0..6 {
        let spec = playback_test_spec();
        let (mut player, ticket) = preparing();
        let mut changed = spec;
        match field {
            0 => {
                changed.source = playback_spec(true).source;
            }
            1 => {
                changed.context.size.0 += 1.0;
            }
            2 => {
                changed.pixels.0 += 1;
            }
            3 => {
                changed.context.dark = true;
            }
            4 => {
                changed.context.high_contrast = true;
            }
            _ => {
                changed.reduced_motion = true;
            }
        }
        let cancellation = player.cancellation();
        let action = player.event(1, PictureEvent::Input(Box::new(changed)));
        assert!(action.drop);
        assert!(cancellation.is_cancelled());
        if field != 0 {
            assert_ne!(action.prepare.unwrap().0, ticket);
        }
    }
    let (mut player, _) = preparing();
    assert!(
        player
            .event(
                1,
                PictureEvent::Visibility {
                    visible: false,
                    attached: true
                }
            )
            .drop
    );
}

#[test]
fn changed_accent_invalidates_the_picture() {
    use crate::toolkit::{
        component::{NodeKind, TreeNode},
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("playback"),
        NodeKind::Diagram,
    )
    .with_diagram(RowDiagram::SwapOnDrag.geometry());
    let mut drawn = DrawnValues::DEFAULT;
    drawn.dark.preview.accent.fill = crate::preview::PreviewColor(1, 2, 3);
    let node = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 72,
            height: 48,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        std::rc::Rc::new(drawn),
    );
    let (mut player, ticket) = preparing();
    let mut changed = playback_test_spec();
    changed.source = PictureSource::of(&node);
    let action = player.event(1, PictureEvent::Input(Box::new(changed)));
    assert!(action.drop);
    assert_ne!(action.prepare.unwrap().0, ticket);
}

#[test]
fn worker_panic_delivers_a_terminal_result() {
    let queue = PictureQueue::new(1);
    let (tx, rx) = mpsc::channel();
    assert!(
        queue
            .submit(
                PictureCancellation::default(),
                || -> () { panic!("worker panic") },
                move |result| {
                    tx.send(result).unwrap();
                }
            )
            .is_ok()
    );
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), None);
}

#[test]
fn refused_work_does_not_deliver_failure() {
    let queue = PictureQueue::new(1);
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    assert!(
        queue
            .submit(
                PictureCancellation::default(),
                move || {
                    started_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                },
                |_| {}
            )
            .is_ok()
    );
    started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let (drained_tx, drained_rx) = mpsc::channel();
    assert!(
        queue
            .submit(
                PictureCancellation::default(),
                || (),
                move |_| {
                    drained_tx.send(()).unwrap();
                }
            )
            .is_ok()
    );
    let (tx, rx) = mpsc::channel();
    let keep_sender = tx.clone();
    let callback = match queue.submit(
        PictureCancellation::default(),
        || (),
        move |result| {
            tx.send(result).unwrap();
        },
    ) {
        Err(callback) => callback,
        Ok(()) => panic!("queue should refuse"),
    };
    assert!(rx.try_recv().is_err());
    release_tx.send(()).unwrap();
    drained_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(
        queue
            .submit(PictureCancellation::default(), || (), callback)
            .is_ok()
    );
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Some(()));
    assert!(rx.try_recv().is_err());
    drop(keep_sender);
}

#[test]
fn busy_retry_uses_a_new_ticket_and_ignores_old_failure() {
    let (mut player, old) = preparing();
    assert_eq!(
        player.event(0, PictureEvent::Busy { ticket: old }).wake_ms,
        Some(20)
    );
    let next = player.event(20, PictureEvent::Wake).prepare.unwrap().0;
    assert_ne!(old, next);
    assert!(!player.event(21, PictureEvent::Failed { ticket: old }).clear);
    assert!(
        player
            .event(
                22,
                PictureEvent::Prepared {
                    ticket: next,
                    duration_ms: 0,
                    loop_ms: 0,
                    frame_ms: 1,
                    letters_pending: false,
                }
            )
            .show
            .is_some()
    );
}

#[test]
fn early_budget_wake_is_not_lost() {
    let (mut player, ticket) = preparing();
    assert!(
        player
            .event(1, PictureEvent::BudgetAvailable { ticket })
            .prepare
            .is_none()
    );
    assert_eq!(
        player
            .event(2, PictureEvent::BudgetBlocked { ticket })
            .prepare
            .unwrap()
            .0,
        ticket
    );
}

#[test]
fn cancelling_wait_drops_captured_reservation_outside_lock() {
    let (done_tx, done_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let budget = PictureBudget::new(100);
        let held = budget.reserve(80).unwrap();
        let wait = budget.reserve_or_wait(30, move || drop(held));
        assert!(matches!(wait, Some(PictureBudgetRequest::Waiting(_))));
        drop(wait);
        done_tx.send(()).unwrap();
    });
    assert!(done_rx.recv_timeout(Duration::from_secs(2)).is_ok());
}

#[test]
fn a_panicking_waiter_does_not_strand_later_waiters() {
    let budget = PictureBudget::new(1);
    let held = budget.reserve(1).unwrap();
    let first = budget.reserve_or_wait(1, || panic!("failed wake"));
    let (tx, rx) = mpsc::channel();
    let second = budget.reserve_or_wait(1, move || {
        tx.send(()).unwrap();
    });
    drop(held);
    assert_eq!(rx.try_recv(), Ok(()));
    drop((first, second));
}

#[test]
fn oversized_winui_still_is_unavailable_before_preparing() {
    let mut spec = playback_test_spec();
    spec.pixels = (3500, 3500);
    spec.still_bytes = picture_preparation_bytes(3500, 3500, true);
    spec.frame_bytes = spec.still_bytes;
    let mut player = PicturePlayer::default();
    let input = player.event(0, PictureEvent::Input(Box::new(spec)));
    assert!(!input.clear);
    let visibility = player.event(
        1,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    assert!(visibility.prepare.is_none());
}

#[test]
fn late_preparation_settles_instead_of_showing_obsolete_frame() {
    let (mut player, first) = preparing();
    let initial = player.event(
        0,
        PictureEvent::Prepared {
            ticket: first,
            duration_ms: 1000,
            loop_ms: 0,
            frame_ms: 100,
            letters_pending: false,
        },
    );
    assert_eq!(initial.show, Some(Playback::At(0)));
    let (ticket, frame) = player.event(100, PictureEvent::Wake).prepare.unwrap();
    assert_eq!(frame, Playback::At(100));
    let late = player.event(
        1200,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 1000,
            loop_ms: 0,
            frame_ms: 100,
            letters_pending: false,
        },
    );
    assert!(late.show.is_none());
    assert_eq!(late.prepare.unwrap().1, Playback::Still);
    assert!(!late.clear);
}

#[test]
fn late_frame_skips_intermediate_frames() {
    let (mut player, first) = preparing();
    player.event(
        0,
        PictureEvent::Prepared {
            ticket: first,
            duration_ms: 1000,
            loop_ms: 0,
            frame_ms: 100,
            letters_pending: false,
        },
    );
    let (ticket, _) = player.event(100, PictureEvent::Wake).prepare.unwrap();
    let late = player.event(
        350,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 1000,
            loop_ms: 0,
            frame_ms: 100,
            letters_pending: false,
        },
    );
    assert_eq!(late.show, Some(Playback::At(100)));
    assert_eq!(late.wake_ms, Some(0));
    assert_eq!(
        player.event(350, PictureEvent::Wake).prepare.unwrap().1,
        Playback::At(300)
    );
}

#[test]
fn stale_budget_wake_cannot_release_a_new_wait() {
    let (mut player, old) = preparing();
    let mut changed = playback_test_spec();
    changed.context.dark = true;
    let current = player
        .event(1, PictureEvent::Input(Box::new(changed)))
        .prepare
        .unwrap()
        .0;
    player.event(2, PictureEvent::BudgetAvailable { ticket: old });
    assert!(
        player
            .event(3, PictureEvent::BudgetBlocked { ticket: current })
            .prepare
            .is_none()
    );
    assert_eq!(
        player
            .event(4, PictureEvent::BudgetAvailable { ticket: current })
            .prepare
            .unwrap()
            .0,
        current
    );
}
