// SPDX-License-Identifier: GPL-3.0-or-later
mod approved_pixels;
mod budget_contract;
mod first_frame;
#[cfg(debug_assertions)]
mod font_scan;
mod hud_sign;
mod initials;
mod large_sample;
mod live_paint;
mod review_contract;
mod symbol_context;
mod symbols;

use super::*;
use crate::toolkit::drawn::DrawnValues;
use tessera_core::layout::LayoutOptions;
use tessera_ui_test_support::{assert_eq, assert_ne};

fn playback_test_spec() -> PictureSpec {
    playback_spec(false)
}

fn playback_spec(empty: bool) -> PictureSpec {
    use crate::toolkit::component::{NodeKind, TreeNode};
    use crate::toolkit::factory::{Position, ResolvedNode};
    use crate::toolkit::id::{NodeId, Surface};
    use crate::toolkit::layout::Rect;
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("playback"),
        NodeKind::Diagram,
    );
    let node = if empty {
        node
    } else {
        node.with_diagram(RowDiagram::SwapOnDrag.geometry())
    };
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
        std::rc::Rc::new(DrawnValues::DEFAULT),
    );
    PictureSpec {
        source: PictureSource::of(&node),
        context: PictureContext {
            dark: false,
            high_contrast: false,
            size: (72.0, 48.0),
            playback: Playback::Still,
        },
        pixels: (72, 48),
        reduced_motion: false,
        still_bytes: picture_preparation_bytes(72, 48, false),
        frame_bytes: picture_preparation_bytes(72, 48, false),
    }
}

#[test]
fn absent_input_invalidates_old_work_without_clearing_an_unshown_frame() {
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    let ticket = player
        .event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        )
        .prepare
        .unwrap()
        .0;
    let empty = player.event(1, PictureEvent::Input(Box::new(playback_spec(true))));
    assert!(empty.drop && !empty.clear);
    assert!(empty.prepare.is_none());
    assert_eq!(
        player.event(
            2,
            PictureEvent::Prepared {
                ticket,
                duration_ms: 100,
                loop_ms: 100,
                frame_ms: 20,
                letters_pending: false,
            }
        ),
        PictureAction::default()
    );
}

#[test]
fn a_visible_picture_without_a_source_does_not_prepare() {
    let mut player = PicturePlayer::default();
    let action = player.event(
        0,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    assert!(action.prepare.is_none());
    assert!(action.wake_ms.is_none());
}

#[test]
fn dropping_a_picture_player_cancels_running_work() {
    let player = PicturePlayer::default();
    let token = player.cancellation();
    drop(player);
    assert!(token.is_cancelled());
}

#[test]
fn queued_picture_polls_until_the_result_or_cancellation() {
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
    assert_eq!(
        player.event(0, PictureEvent::Queued { ticket }).wake_ms,
        Some(10)
    );
    assert_eq!(player.event(10, PictureEvent::Wake).wake_ms, Some(10));
    let shown = player.event(
        15,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 100,
            loop_ms: 100,
            frame_ms: 20,
            letters_pending: false,
        },
    );
    assert_eq!(shown.show, Some(Playback::At(0)));
    assert_eq!(shown.wake_ms, Some(20));
    player.event(
        16,
        PictureEvent::Visibility {
            visible: false,
            attached: true,
        },
    );
    assert_eq!(
        player.event(30, PictureEvent::Wake),
        PictureAction::default()
    );
}

/// Shows the still that `request` asked for in an empty place and returns the request for its
/// animation.
fn past_the_still(player: &mut PicturePlayer, now: u128, request: PictureAction) -> PictureAction {
    let (ticket, playback) = request.prepare.expect("a still is asked for");
    assert_eq!(playback, Playback::Still);
    let shown = player.event(
        now,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 0,
            loop_ms: 0,
            frame_ms: 20,
            letters_pending: false,
        },
    );
    assert_eq!(shown.wake_ms, Some(0));
    player.event(now, PictureEvent::Wake)
}

fn animated_picture() -> (PicturePlayer, u64) {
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
fn failed_animation_retains_the_picture_until_the_still_is_ready() {
    let (mut player, first) = animated_picture();
    assert_eq!(
        player
            .event(
                0,
                PictureEvent::Prepared {
                    ticket: first,
                    duration_ms: 100,
                    loop_ms: 100,
                    frame_ms: 20,
                    letters_pending: false,
                }
            )
            .show,
        Some(Playback::At(0))
    );
    let animated = player.event(20, PictureEvent::Wake).prepare.unwrap().0;
    let fallback = player.event(21, PictureEvent::Failed { ticket: animated });
    assert!(!fallback.clear);
    let (still, playback) = fallback.prepare.unwrap();
    assert_eq!(playback, Playback::Still);
    assert_ne!(still, animated);
    let shown = player.event(
        22,
        PictureEvent::Prepared {
            ticket: still,
            duration_ms: 0,
            loop_ms: 0,
            frame_ms: 0,
            letters_pending: false,
        },
    );
    assert_eq!(shown.show, Some(Playback::Still));
    assert!(shown.wake_ms.is_none());
}

#[test]
fn failed_still_is_terminal() {
    let (mut player, animated) = animated_picture();
    let still = player
        .event(1, PictureEvent::Failed { ticket: animated })
        .prepare
        .unwrap()
        .0;
    let failed = player.event(2, PictureEvent::Failed { ticket: still });
    assert!(failed.prepare.is_none());
    assert!(failed.wake_ms.is_none());
    assert_eq!(
        player.event(100, PictureEvent::Wake),
        PictureAction::default()
    );
}

#[test]
fn obsolete_failure_does_not_interrupt_current_picture() {
    let (mut player, old) = animated_picture();
    let mut changed = playback_test_spec();
    changed.context.dark = true;
    let current = player
        .event(1, PictureEvent::Input(Box::new(changed)))
        .prepare
        .unwrap()
        .0;
    assert_eq!(
        player.event(2, PictureEvent::Failed { ticket: old }),
        PictureAction::default()
    );
    assert_eq!(
        player
            .event(
                3,
                PictureEvent::Prepared {
                    ticket: current,
                    duration_ms: 100,
                    loop_ms: 100,
                    frame_ms: 20,
                    letters_pending: false,
                }
            )
            .show,
        Some(Playback::Still)
    );
}

#[test]
fn playback_invalidates_work_only_when_picture_inputs_change() {
    use crate::toolkit::component::{NodeKind, TreeNode};
    use crate::toolkit::factory::{Position, ResolvedNode};
    use crate::toolkit::id::{NodeId, Surface};
    use crate::toolkit::layout::Rect;
    use std::rc::Rc;
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("picture"),
        NodeKind::Diagram,
    )
    .with_diagram(RowDiagram::SwapOnDrag.geometry());
    let resolved = ResolvedNode::of(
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
        Rc::new(DrawnValues::DEFAULT),
    );
    let input = PictureSpec {
        source: PictureSource::of(&resolved),
        context: PictureContext {
            dark: false,
            high_contrast: false,
            size: (72.0, 48.0),
            playback: Playback::Still,
        },
        pixels: (72, 48),
        reduced_motion: false,
        still_bytes: picture_preparation_bytes(72, 48, false),
        frame_bytes: picture_preparation_bytes(72, 48, false),
    };
    let mut player = PicturePlayer::default();
    player.event(
        0,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    assert!(
        player
            .event(1, PictureEvent::Input(Box::new(input.clone())))
            .prepare
            .is_some()
    );
    let running = player.cancellation();
    assert_eq!(
        player.event(2, PictureEvent::Input(Box::new(input.clone()))),
        PictureAction::default()
    );
    assert!(!running.is_cancelled());
    let mut changed = input;
    changed.context.dark = true;
    let action = player.event(3, PictureEvent::Input(Box::new(changed)));
    assert!(action.drop && action.prepare.is_some());
    assert!(action.discard_non_visible);
    assert!(running.is_cancelled());
}
#[test]
fn png_bound_covers_encoded_noise() {
    for (width, height) in [(1, 1), (127, 129), (256, 256), (511, 23)] {
        let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height).unwrap();
        let mut state = 0x1234_5678u32;
        for byte in pixmap.data_mut() {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            *byte = state as u8;
        }
        let encoded = pixmap.encode_png().unwrap();
        assert!(encoded.len() <= png_rgba_bound(width, height).unwrap());
    }
    assert!(png_rgba_bound(0, 1).is_none());
    assert!(png_rgba_bound(u32::MAX, u32::MAX).is_none());
}

#[test]
fn shrinking_a_reservation_wakes_waiters_but_cannot_grow() {
    let budget = PictureBudget::new(100);
    let mut held = budget.reserve(100).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let wait = budget.reserve_or_wait(40, move || {
        tx.send(()).unwrap();
    });
    assert!(matches!(wait, Some(PictureBudgetRequest::Waiting(_))));
    assert!(!held.shrink_to(101));
    assert!(rx.try_recv().is_err());
    assert!(held.shrink_to(60));
    assert_eq!(rx.try_recv(), Ok(()));
    assert!(budget.reserve(40).is_some());
    assert!(!held.shrink_to(61));
}

#[test]
fn showing_a_frame_releases_its_reservation_for_a_full_budget_replacement() {
    const MIB: usize = 1024 * 1024;
    let budget = PictureBudget::new(128 * MIB);
    let visible = budget.reserve(64 * MIB).unwrap();
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    let ticket = player
        .event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        )
        .prepare
        .unwrap()
        .0;
    let show = player.event(
        1,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 0,
            loop_ms: 0,
            frame_ms: 1,
            letters_pending: false,
        },
    );
    if show.show.is_some() {
        drop(visible);
    }
    assert!(budget.reserve(128 * MIB).is_some());
}

#[test]
fn budget_release_wakes_waiters_in_registration_order() {
    let budget = PictureBudget::new(1);
    let held = budget.reserve(1).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let first_tx = tx.clone();
    let first = budget.reserve_or_wait(1, move || {
        first_tx.send(1).unwrap();
    });
    let second = budget.reserve_or_wait(1, move || {
        tx.send(2).unwrap();
    });
    assert!(matches!(first, Some(PictureBudgetRequest::Waiting(_))));
    assert!(matches!(second, Some(PictureBudgetRequest::Waiting(_))));
    drop(held);
    assert_eq!(rx.try_recv(), Ok(1));
    assert_eq!(rx.try_recv(), Ok(2));
}

#[test]
fn cancelled_preparation_releases_budget_on_return_or_panic() {
    use std::sync::mpsc;
    use std::time::Duration;

    for panic in [false, true] {
        let budget = PictureBudget::new(128);
        let reservation = budget.reserve(128).unwrap();
        let queue = PictureQueue::new(1);
        let cancellation = PictureCancellation::default();
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        assert!(
            queue
                .submit(
                    cancellation.clone(),
                    move || {
                        let _reservation = reservation;
                        started_tx.send(()).unwrap();
                        release_rx.recv().unwrap();
                        assert!(!panic, "worker failed");
                    },
                    |_| {}
                )
                .is_ok()
        );
        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();

        let mut player = PicturePlayer::default();
        let spec = playback_test_spec();
        player.event(0, PictureEvent::Input(Box::new(spec.clone())));
        let ticket = player
            .event(
                0,
                PictureEvent::Visibility {
                    visible: true,
                    attached: true,
                },
            )
            .prepare
            .unwrap()
            .0;
        assert!(
            player
                .event(
                    1,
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
        let mut replacement = spec;
        replacement.context.dark = true;
        let action = player.event(2, PictureEvent::Input(Box::new(replacement)));
        assert!(!action.clear);
        let replacement_ticket = action.prepare.unwrap().0;
        let (wake_tx, wake_rx) = mpsc::channel();
        let wait = budget.reserve_or_wait(128, move || {
            wake_tx.send(()).unwrap();
        });
        assert!(matches!(wait, Some(PictureBudgetRequest::Waiting(_))));
        player.event(
            3,
            PictureEvent::BudgetBlocked {
                ticket: replacement_ticket,
            },
        );
        cancellation.cancel();
        assert!(wake_rx.try_recv().is_err());
        release_tx.send(()).unwrap();
        wake_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let retry = player.event(
            4,
            PictureEvent::BudgetAvailable {
                ticket: replacement_ticket,
            },
        );
        assert!(!retry.clear);
        assert_eq!(retry.prepare.unwrap().0, replacement_ticket);
        assert!(budget.reserve(128).is_some());
        let (next_tx, next_rx) = mpsc::channel();
        assert!(
            queue
                .submit(
                    PictureCancellation::default(),
                    || (),
                    move |result| {
                        next_tx.send(result).unwrap();
                    }
                )
                .is_ok()
        );
        assert_eq!(
            next_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            Some(())
        );
    }
}

#[test]
fn picture_budget_counts_encoded_and_raster_copies_across_pictures() {
    let budget = PictureBudget::new(150);
    let first = budget.reserve_picture(4, 2, 2, 10).unwrap();
    assert!(budget.reserve_picture(4, 2, 2, 13).is_none());
    let second = budget.reserve_picture(4, 2, 2, 12).unwrap();
    assert!(budget.reserve(1).is_none());
    drop(first);
    assert!(budget.reserve_picture(4, 2, 2, 10).is_some());
    drop(second);
}

#[test]
fn budget_release_notifies_waiting_pictures_without_polling() {
    let budget = PictureBudget::new(16);
    let held = budget.reserve(16).unwrap();
    let (send, receive) = std::sync::mpsc::channel();
    let wait = budget.reserve_or_wait(8, move || {
        let _ = send.send(());
    });
    assert!(matches!(wait, Some(PictureBudgetRequest::Waiting(_))));
    assert!(receive.try_recv().is_err());
    drop(held);
    assert_eq!(receive.try_recv(), Ok(()));
    assert!(budget.reserve(8).is_some());
}

#[test]
fn cancelling_a_budget_wait_removes_its_notification() {
    let budget = PictureBudget::new(16);
    let held = budget.reserve(16).unwrap();
    let (send, receive) = std::sync::mpsc::channel();
    let wait = budget.reserve_or_wait(8, move || {
        let _ = send.send(());
    });
    drop(wait);
    drop(held);
    assert!(receive.try_recv().is_err());
}

#[test]
fn playback_waits_for_a_budget_notification() {
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    let ticket = player
        .event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        )
        .prepare
        .unwrap()
        .0;
    let blocked = player.event(1, PictureEvent::BudgetBlocked { ticket });
    assert!(blocked.wake_ms.is_none());
    assert!(player.event(2, PictureEvent::Wake).prepare.is_none());
    assert_eq!(
        player
            .event(3, PictureEvent::BudgetAvailable { ticket })
            .prepare
            .unwrap()
            .0,
        ticket
    );
}

/// A picture whose frames are too large to play still shows its settled frame, and rests there.
#[test]
fn animation_whose_frame_exceeds_the_limit_uses_the_final_still() {
    let mut spec = playback_test_spec();
    spec.frame_bytes = Some(PREPARED_BYTES_LIMIT + 1);
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(spec)));
    let (ticket, playback) = player
        .event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        )
        .prepare
        .unwrap();
    assert_eq!(playback, Playback::Still);
    let action = player.event(
        1,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 100,
            loop_ms: 100,
            frame_ms: 20,
            letters_pending: false,
        },
    );
    assert_eq!(action.show, Some(Playback::Still));
    assert!(action.wake_ms.is_none());
}

#[test]
fn still_that_exceeds_budget_is_unavailable_without_retry() {
    let mut spec = playback_test_spec();
    spec.pixels = (4097, 4097);
    spec.still_bytes = picture_preparation_bytes(4097, 4097, false);
    spec.frame_bytes = spec.still_bytes;
    let mut player = PicturePlayer::default();
    let action = player.event(0, PictureEvent::Input(Box::new(spec)));
    assert!(!action.clear);
    let visible = player.event(
        1,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    assert!(visible.prepare.is_none());
    assert!(visible.wake_ms.is_none());
}
#[test]
fn oversized_same_subject_keeps_the_displayed_frame() {
    let mut player = PicturePlayer::default();
    let spec = playback_test_spec();
    player.event(0, PictureEvent::Input(Box::new(spec.clone())));
    let ticket = player
        .event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        )
        .prepare
        .unwrap()
        .0;
    assert!(
        player
            .event(
                1,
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
    let mut oversized = spec;
    oversized.pixels = (4097, 4097);
    oversized.still_bytes = picture_preparation_bytes(4097, 4097, false);
    oversized.frame_bytes = oversized.still_bytes;
    let action = player.event(2, PictureEvent::Input(Box::new(oversized)));
    assert!(action.drop);
    assert!(!action.clear);
    assert!(action.prepare.is_none());
}

#[test]
fn settled_still_reduced_and_closed_pictures_schedule_no_ticks() {
    for reduced in [false, true] {
        let mut spec = playback_test_spec();
        spec.reduced_motion = reduced;
        let mut player = PicturePlayer::default();
        player.event(0, PictureEvent::Input(Box::new(spec)));
        let mut request = player.event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        );
        if !reduced {
            request = past_the_still(&mut player, 0, request);
        }
        let ticket = request.prepare.unwrap().0;
        let settled = player.event(
            1,
            PictureEvent::Prepared {
                ticket,
                duration_ms: if reduced { 100 } else { 0 },
                loop_ms: if reduced { 100 } else { 0 },
                frame_ms: 1,
                letters_pending: false,
            },
        );
        assert!(settled.show.is_some());
        assert!(settled.wake_ms.is_none());
        assert!(player.event(2, PictureEvent::Wake).wake_ms.is_none());
        assert!(
            player
                .event(
                    3,
                    PictureEvent::Visibility {
                        visible: false,
                        attached: false
                    }
                )
                .wake_ms
                .is_none()
        );
        assert!(player.event(4, PictureEvent::Wake).wake_ms.is_none());
    }
}

#[test]
fn an_occluded_picture_shows_a_still_then_plays_when_visible() {
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    player.event(0, PictureEvent::Occlusion { visible: false });
    let (ticket, playback) = player
        .event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        )
        .prepare
        .unwrap();
    assert_eq!(playback, Playback::Still);
    let still = player.event(
        1,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 100,
            loop_ms: 100,
            frame_ms: 20,
            letters_pending: false,
        },
    );
    assert_eq!(still.show, Some(Playback::Still));
    assert_eq!(still.wake_ms, None);
    // The start of the loop is an empty screen: it goes on from the still, 40 ms into its loop.
    let visible = player.event(2, PictureEvent::Occlusion { visible: true });
    let (ticket, playback) = visible.prepare.unwrap();
    assert_eq!(playback, Playback::Still);
    let shown = player.event(
        3,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 40,
            loop_ms: 100,
            frame_ms: 20,
            letters_pending: false,
        },
    );
    assert_eq!(
        (shown.show, shown.wake_ms),
        (Some(Playback::Still), Some(20))
    );
    let moving = player.event(23, PictureEvent::Wake);
    assert_eq!(moving.prepare.unwrap().1, Playback::At(60));
}

#[test]
fn failed_replacement_requires_a_visible_clear_action() {
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    let ticket = player
        .event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        )
        .prepare
        .unwrap()
        .0;
    assert!(
        player
            .event(
                1,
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
    let mut changed = playback_test_spec();
    changed.context.dark = true;
    let replacement = player
        .event(2, PictureEvent::Input(Box::new(changed)))
        .prepare
        .unwrap()
        .0;
    // A place at rest is given a still: when that fails there is nothing else to show.
    let failed = player.event(
        3,
        PictureEvent::Failed {
            ticket: replacement,
        },
    );
    assert!(failed.clear);
    assert!(failed.prepare.is_none());
    assert!(!player.event(4, PictureEvent::Empty).clear);
}

#[test]
fn playback_selects_frames_loops_and_stops_for_reduced_motion() {
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    let still = player.event(
        100,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    let first = past_the_still(&mut player, 100, still);
    let (ticket, frame) = first.prepare.unwrap();
    assert_eq!(frame, Playback::At(0));
    let shown = player.event(
        100,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 1000,
            loop_ms: 1000,
            frame_ms: 100,
            letters_pending: false,
        },
    );
    assert_eq!(shown.show, Some(Playback::At(0)));
    assert_eq!(shown.wake_ms, Some(100));
    let (ticket, frame) = player.event(1350, PictureEvent::Wake).prepare.unwrap();
    assert_eq!(frame, Playback::At(200));
    let shown = player.event(
        1350,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 1000,
            loop_ms: 1000,
            frame_ms: 100,
            letters_pending: false,
        },
    );
    assert_eq!(shown.show, Some(Playback::At(200)));
    assert_eq!(shown.wake_ms, Some(50));
    let (ticket, frame) = player
        .event(1400, PictureEvent::MotionChanged(true))
        .prepare
        .unwrap();
    assert_eq!(frame, Playback::Still);
    let still = player.event(
        1400,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 1000,
            loop_ms: 1000,
            frame_ms: 100,
            letters_pending: false,
        },
    );
    assert_eq!(still.show, Some(Playback::Still));
    assert_eq!(still.wake_ms, None);
}

#[test]
fn finite_playback_prepares_a_still_frame_and_stops() {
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
    let first = player.event(
        0,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 250,
            loop_ms: 0,
            frame_ms: 100,
            letters_pending: false,
        },
    );
    assert_eq!(first.wake_ms, Some(100));
    let (ticket, frame) = player.event(300, PictureEvent::Wake).prepare.unwrap();
    assert_eq!(frame, Playback::Still);
    let final_frame = player.event(
        300,
        PictureEvent::Prepared {
            ticket,
            duration_ms: 250,
            loop_ms: 0,
            frame_ms: 100,
            letters_pending: false,
        },
    );
    assert_eq!(final_frame.show, Some(Playback::Still));
    assert_eq!(final_frame.wake_ms, None);
}

#[test]
fn playback_cancels_hidden_work_and_ignores_its_completion() {
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    let started = player.event(
        0,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    let ticket = started.prepare.unwrap().0;
    let hidden = player.event(
        1,
        PictureEvent::Visibility {
            visible: false,
            attached: true,
        },
    );
    assert!(hidden.drop);
    assert_eq!(hidden.wake_ms, None);
    assert_eq!(
        player.event(
            2,
            PictureEvent::Prepared {
                ticket,
                duration_ms: 1000,
                loop_ms: 1000,
                frame_ms: 100,
                letters_pending: false,
            }
        ),
        PictureAction::default()
    );
    let resumed = player.event(
        3,
        PictureEvent::Visibility {
            visible: true,
            attached: true,
        },
    );
    assert!(resumed.prepare.is_some());
    assert_ne!(resumed.prepare.unwrap().0, ticket);
    let detached = player.event(
        4,
        PictureEvent::Visibility {
            visible: true,
            attached: false,
        },
    );
    assert!(detached.drop);
    assert_eq!(detached.wake_ms, None);
}

#[test]
fn playback_retries_busy_work_and_replaces_changed_input() {
    let mut player = PicturePlayer::default();
    player.event(0, PictureEvent::Input(Box::new(playback_test_spec())));
    let ticket = player
        .event(
            0,
            PictureEvent::Visibility {
                visible: true,
                attached: true,
            },
        )
        .prepare
        .unwrap()
        .0;
    let retry = player.event(0, PictureEvent::Busy { ticket });
    assert!(retry.wake_ms.is_some());
    let early = player.event(1, PictureEvent::Wake);
    assert!(early.prepare.is_none());
    assert_eq!(early.wake_ms, Some(19));
    assert_ne!(
        player.event(20, PictureEvent::Wake).prepare.unwrap().0,
        ticket
    );
    for event in [
        PictureEvent::SourceChanged,
        PictureEvent::ScaleChanged,
        PictureEvent::ThemeChanged,
        PictureEvent::MotionChanged(true),
    ] {
        let changed = player.event(21, event);
        assert!(changed.drop);
        assert!(changed.prepare.is_some());
    }
}

#[test]
fn picture_budget_limits_all_live_reservations_and_releases_them() {
    let budget = PictureBudget::new(16);
    let first = budget.reserve(10).unwrap();
    assert!(budget.reserve(7).is_none());
    let second = budget.reserve(6).unwrap();
    assert!(budget.reserve(1).is_none());
    drop(first);
    assert!(budget.reserve(10).is_some());
    drop(second);
}

#[test]
fn cancelling_running_picture_work_discards_its_result() {
    use std::sync::mpsc;
    let queue = PictureQueue::new(2);
    let ticket = PictureCancellation::default();
    let (started_send, started) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let (delivered, result) = mpsc::channel();
    assert!(
        queue
            .submit(
                ticket.clone(),
                move || {
                    started_send.send(()).unwrap();
                    released.recv().unwrap();
                    42
                },
                move |value| {
                    delivered.send(value).unwrap();
                }
            )
            .is_ok()
    );
    started.recv().unwrap();
    ticket.cancel();
    release.send(()).unwrap();
    let (done, finished) = mpsc::channel();
    assert!(
        queue
            .submit(
                PictureCancellation::default(),
                || (),
                move |_| {
                    done.send(()).unwrap();
                }
            )
            .is_ok()
    );
    finished.recv().unwrap();
    assert_eq!(result.try_recv(), Ok(None));
}
#[test]
fn artwork_live_gallery_reports_duration_and_distinct_frames() {
    use crate::preferences::pages::previews::sample_preview;
    use crate::toolkit::id::{NodeId, Surface};
    let drawn = DrawnValues::DEFAULT;
    let node = sample_preview(
        &NodeId::root(Surface::Preferences),
        "test",
        LayoutId::Tall,
        &drawn,
        None,
        5,
        Some(LayoutOptions::default()),
    );
    let picture = node.preview.unwrap();
    let first = picture
        .artwork(&drawn, false, false, 160.0, 100.0, Playback::At(0))
        .unwrap();
    assert!(first.duration_ms > 0);
    assert!(first.frame_ms > 0);
    let settled = picture
        .artwork(&drawn, false, false, 160.0, 100.0, Playback::Still)
        .unwrap();
    assert_ne!(first.svg(), settled.svg());
}

#[test]
fn artwork_diagram_preserves_custom_geometry_in_visible_pixels() {
    use crate::toolkit::component::{NodeKind, TreeNode};
    use crate::toolkit::factory::{Position, ResolvedNode};
    use crate::toolkit::id::{NodeId, Surface};
    use crate::toolkit::layout::Rect;
    use std::rc::Rc;
    let mut geometry = RowDiagram::SwapOnDrag.geometry();
    geometry.frame_radius += 4.0;
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("diagram"),
        NodeKind::Diagram,
    )
    .with_diagram(geometry.clone());
    let resolved = ResolvedNode::of(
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
        Rc::new(DrawnValues::DEFAULT),
    );
    let context = PictureContext {
        dark: false,
        high_contrast: false,
        size: (72.0, 48.0),
        playback: Playback::Still,
    };
    let custom = resolved
        .picture_artwork(context)
        .expect("custom geometry remains visible")
        .raster(144, 96)
        .unwrap();
    geometry.frame_radius += 6.0;
    let mut changed = resolved;
    changed.diagram = Some(geometry);
    let changed = changed
        .picture_artwork(context)
        .unwrap()
        .raster(144, 96)
        .unwrap();
    assert!(
        custom.rgba != changed.rgba,
        "geometry changes the visible diagram"
    );
}

#[test]
fn owned_picture_source_preserves_neutral_pixels_across_thread_boundary() {
    use crate::toolkit::component::{NodeKind, TreeNode};
    use crate::toolkit::factory::{Position, ResolvedNode};
    use crate::toolkit::id::{NodeId, Surface};
    use crate::toolkit::layout::Rect;
    use std::rc::Rc;
    fn send_sync<T: Send + Sync>() {}
    send_sync::<PictureSource>();
    let mut geometry = RowDiagram::SwapOnDrag.geometry();
    geometry.frame_radius += 4.0;
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("diagram"),
        NodeKind::Diagram,
    )
    .with_diagram(geometry);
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
        Rc::new(DrawnValues::DEFAULT),
    );
    let context = PictureContext {
        dark: false,
        high_contrast: false,
        size: (72.0, 48.0),
        playback: Playback::Still,
    };
    let expected = node
        .picture_artwork(context)
        .unwrap()
        .raster(144, 96)
        .unwrap();
    let source = PictureSource::of(&node);
    let actual =
        std::thread::spawn(move || source.artwork(context).unwrap().raster(144, 96).unwrap())
            .join()
            .unwrap();
    assert!(actual.rgba == expected.rgba);
}

#[test]
fn artwork_spacing_respects_custom_screen_dimensions() {
    use crate::preferences::pages::previews::picture_plan_settled;
    use crate::toolkit::component::{PreviewFrame, PreviewSpacing};
    let mut drawn = DrawnValues::DEFAULT;
    drawn.screen.radius += 13.0;
    let frame = PreviewFrame {
        layout: None,
        aspect: 0.6,
        cap_width: Some(420.0),
        spacing: Some(PreviewSpacing::default()),
        layout_spacing: None,
        windows: None,
        options: None,
    };
    let expected = picture_plan_settled(&frame, &drawn, 420.0, 252.0)
        .unwrap()
        .artwork(crate::preview::preview_palette(&drawn, false));
    let actual = frame
        .artwork(&drawn, false, false, 420.0, 252.0, Playback::Still)
        .unwrap();
    assert!(actual.raster(420, 252) == expected.raster(420, 252));
}

#[test]
fn font_fallback_is_independent_of_face_registration_order() {
    use std::sync::Arc;
    use usvg::fontdb::{
        Database, FaceInfo, Family, ID, Language, Query, Source, Stretch, Style, Weight,
    };

    fn selected(names: &[&str]) -> String {
        let mut db = Database::new();
        for name in names {
            db.push_face_info(FaceInfo {
                id: ID::dummy(),
                source: Source::Binary(Arc::new(Vec::<u8>::new())),
                index: 0,
                families: vec![((*name).to_owned(), Language::English_UnitedStates)],
                post_script_name: (*name).to_owned(),
                style: Style::Normal,
                weight: Weight::NORMAL,
                stretch: Stretch::Normal,
                monospaced: false,
            });
        }
        super::configure_font_fallbacks(&mut db);
        let id = db
            .query(&Query {
                families: &[Family::SansSerif],
                ..Default::default()
            })
            .unwrap();
        db.face(id).unwrap().families[0].0.clone()
    }

    assert_eq!(
        selected(&["Zulu", "Noto Sans", "DejaVu Sans"]),
        "DejaVu Sans"
    );
    assert_eq!(
        selected(&["DejaVu Sans", "Noto Sans", "Zulu"]),
        "DejaVu Sans"
    );
    assert_eq!(selected(&["Zulu", "Alpha"]), selected(&["Alpha", "Zulu"]));
}
#[test]
fn artwork_raster_paints_text_in_document_order() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50" viewBox="0 0 100 50"><text x="10" y="38" font-family="sans-serif" font-size="40" fill="#000000">MMMM</text><rect x="50" y="0" width="50" height="50" fill="#ff0000"/></svg>"##;
    let frame = Frame::still(svg.into()).paint(100, 50).unwrap();
    let pixels = frame.pixels.rgba.as_chunks::<4>().0;
    assert!((0..50).any(|y| (0..50).any(|x| pixels[y * 100 + x][3] > 0)));
    assert!((0..50).all(|y| (50..100).all(|x| pixels[y * 100 + x] == [255, 0, 0, 255])));
}

#[test]
fn artwork_symbol_disabled_tray_retains_the_full_approved_mark() {
    use crate::tray::{ICON_SIZES, TrayIcon, icon_rgba};
    for state in [TrayIcon::Enabled, TrayIcon::Disabled] {
        for (size, pixels) in ICON_SIZES.into_iter().zip(icon_rgba(state)) {
            let variant = if state == TrayIcon::Enabled {
                "compact"
            } else {
                "disabled"
            };
            let approved = Frame::still(
                approved_pixels::approved(&format!("light/brand/{variant}-{size}")).into(),
            )
            .raster(size, size)
            .unwrap();
            assert!(approved.rgba == pixels, "wrong {state:?} mark at {size}px");
        }
    }
}

#[test]
fn artwork_surface_topology_uses_the_reported_connectors() {
    use crate::toolkit::component::{MonitorRect, MonitorTopology};
    let monitors = ["DP-2", "DP-0"]
        .into_iter()
        .enumerate()
        .map(|(i, id)| MonitorRect {
            id: i as u32,
            name: id.into(),
            connector: Some(id.into()),
            x: 1920 * i as i32,
            y: 0,
            width: 1920,
            height: 1080,
            active: i == 1,
            focused: i == 1,
        })
        .collect();
    let topology = MonitorTopology { monitors };
    let frame = topology
        .artwork(&DrawnValues::DEFAULT.light.preview, 320., 90.)
        .unwrap();
    let labels = frame.labels();
    assert_eq!(
        labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["DP-2", "DP-0"]
    );
    assert!(labels[0].center.0 < labels[1].center.0);
}

#[test]
fn artwork_surface_custom_portrait_preserves_real_labels_and_empty_workspaces() {
    use crate::toolkit::component::{Miniature, MiniaturePiece};
    let mut miniature = Miniature {
        layout: LayoutId::Grid,
        tiled: vec![],
        floating: vec![],
        hidden: 0,
        picture_aspect: Some(1.5),
    };
    let frame = |m: &Miniature| m.artwork(&DrawnValues::DEFAULT, false, 100., 150.).unwrap();
    assert!(frame(&miniature).labels().is_empty());
    miniature.tiled.push(MiniaturePiece {
        window: None,
        letter: "A&B".into(),
        rect: PreviewRect {
            x: 4.,
            y: 3.,
            width: 72.,
            height: 58.,
        },
        main: true,
    });
    miniature.floating.push(MiniaturePiece {
        window: None,
        letter: "F".into(),
        rect: PreviewRect {
            x: 70.,
            y: 40.,
            width: 60.,
            height: 38.,
        },
        main: false,
    });
    miniature.hidden = 2;
    let picture = frame(&miniature);
    let labels = picture.labels();
    assert_eq!(
        labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["A&B", "F", "+2"]
    );
    assert!(labels[0].center.0 < labels[1].center.0);
    assert!(labels[0].center.1 < labels[1].center.1);
}

#[test]
fn artwork_symbol_brand_mark_uses_requested_optical_size() {
    use crate::toolkit::{
        component::{NodeKind, TreeNode},
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    let node = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Diagram)
        .with_symbol(Symbol::BrandMark);
    let resolved = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 16,
            height: 16,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        DrawnValues::DEFAULT.into(),
    );
    for size in [16, 24, 64] {
        let actual = resolved
            .artwork(ArtworkContext {
                design: crate::Design::Gnome,
                dark: false,
                high_contrast: false,
                rtl: false,
                foreground: PreviewColor(0, 0, 0),
                size: (size as f64, size as f64),
                playback: Playback::Still,
            })
            .unwrap();
        let expected = Artwork::Brand { size, active: true }
            .frame(false, None, None, Playback::Still)
            .unwrap();
        assert_eq!(
            actual.raster(size, size).unwrap(),
            expected.raster(size, size).unwrap()
        );
    }
}
#[test]
fn artwork_symbol_profile_and_direction_are_resolved_before_paint() {
    use crate::{
        Design,
        toolkit::{
            component::{NodeKind, TreeNode},
            factory::{Position, ResolvedNode},
            id::{NodeId, Surface},
            layout::Rect,
        },
    };
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let render = |symbol, design, rtl| {
        let node = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Diagram)
            .with_symbol(symbol)
            .with_decorative(true);
        let resolved = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 16,
                height: 16,
            }),
            &localizer,
            DrawnValues::DEFAULT.into(),
        );
        assert!(resolved.decorative);
        resolved
            .artwork(ArtworkContext {
                design,
                dark: false,
                high_contrast: false,
                rtl,
                foreground: PreviewColor(130, 0, 201),
                size: (16., 16.),
                playback: Playback::Still,
            })
            .unwrap()
            .raster(if symbol == Symbol::Grip { 12 } else { 16 }, 16)
            .unwrap()
    };
    assert_ne!(
        render(Symbol::Grip, Design::Xfce, false),
        render(Symbol::Grip, Design::Kde, false)
    );
    // Right to left, the arrow is the left to right one seen in a mirror, not merely another one.
    let mut mirrored = render(Symbol::Disclosure, Design::Windows, false);
    assert_ne!(mirrored, render(Symbol::Disclosure, Design::Windows, true));
    let row = mirrored.width * 4;
    for line in mirrored.rgba.chunks_exact_mut(row) {
        line.as_chunks_mut::<4>().0.reverse();
    }
    assert_eq!(mirrored, render(Symbol::Disclosure, Design::Windows, true));
    assert_eq!(
        render(Symbol::Level(Level::Info), Design::Gnome, false),
        render(Symbol::Level(Level::Info), Design::Gnome, true)
    );
}

#[test]
fn artwork_palette_only_the_fill_stretches_with_the_pane() {
    let drawn = &DrawnValues::DEFAULT;
    let scene =
        super::super::build_scene_with(LayoutId::Tall, &LayoutOptions::default(), 2).unwrap();
    let mut plan = super::super::scene_plan_settled(&scene, drawn, 160., 100.).unwrap();
    plan.canvas = None;
    plan.windows.remove(0);
    plan.fit.scale = 1.;
    for (width, height) in [(40u32, 160u32), (100, 100), (160, 40)] {
        plan.scene_size = (f64::from(width), f64::from(height));
        plan.windows[0].body.rect = PreviewRect {
            x: 0.,
            y: 0.,
            width: plan.scene_size.0,
            height: plan.scene_size.1,
        };
        let image = plan
            .artwork(&drawn.light.preview)
            .raster(width * 4, height * 4)
            .unwrap();
        let pixel = |x: usize, y: usize| image.rgba.as_chunks::<4>().0[y * image.width + x];
        let radius = (f64::from(width) * 0.07).min(16.);
        let corner = (radius * 0.6) as usize;
        assert!(
            pixel(corner, corner)[3] < 40,
            "clipped corner {width}x{height}"
        );
        for offset in [1, 3, 5] {
            let horizontal = (0..64).find(|&x| pixel(x, offset)[3] > 127).unwrap();
            let vertical = (0..64).find(|&y| pixel(offset, y)[3] > 127).unwrap();
            assert!(
                horizontal.abs_diff(vertical) <= 1,
                "{width}x{height} {horizontal}/{vertical}"
            );
        }
        for across in [true, false] {
            let edge = |i| {
                if across {
                    pixel(i, image.height / 2)
                } else {
                    pixel(image.width / 2, i)
                }
            };
            let bands = (0..14).filter(|&i| edge(i)[0] < 165).count();
            assert!(
                (2..=3).contains(&bands),
                "{width}x{height} rim width {bands}"
            );
        }
    }
}

#[test]
fn artwork_surface_every_approved_variant_survives_sampling() {
    for &(key, source) in FILES {
        for playback in [Playback::Still, Playback::At(173)] {
            let sample =
                motion::sample(source, playback).unwrap_or_else(|| panic!("{key} {playback:?}"));
            let raster = Frame::still(sample)
                .raster(64, 40)
                .unwrap_or_else(|| panic!("{key} {playback:?}"));
            assert!(
                raster.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0),
                "{key} {playback:?}"
            );
        }
    }
}

#[test]
fn artwork_surface_gallery_uses_a_landscape_for_live_counts() {
    use crate::preferences::PreferencesModel;
    use crate::view_model::pages::layouts::LayoutsGallery;
    use tessera_i18n::Localizer;
    let locale = Localizer::with_locale("en");
    let gallery = LayoutsGallery::new(&PreferencesModel::new(&locale), &locale);
    let frame = Frame::still(
        gallery
            .render_preview_for(LayoutId::Tall, 3, super::super::PreviewColorScheme::Light)
            .into(),
    );
    let pixels = frame.raster(160, 100).unwrap();
    let at = |x, y| pixels.rgba.as_chunks::<4>().0[y * 160usize + x];
    assert_ne!(at(30usize, 32usize), at(30usize, 72usize));
}

#[test]
fn artwork_symbol_status_pixels_keep_their_hue_and_shape() {
    for dark in [false, true] {
        let pixel = |id, ink| {
            Artwork::Icon(id)
                .frame(dark, None, Some(ink), Playback::Still)
                .unwrap()
                .raster(16, 16)
                .unwrap()
        };
        for id in [
            "error",
            "fail",
            "block",
            "warn",
            "warning",
            "ok",
            "information",
        ] {
            let image = pixel(id, PreviewColor(0, 0, 0));
            assert_eq!(image, pixel(id, PreviewColor(255, 255, 255)), "{id}");
            let colored = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| {
                    let [r, g, b, a] = [p[0], p[1], p[2], p[3]];
                    a > 180
                        && match id {
                            "information" => b > g && g > r,
                            "ok" => g > r && g > b,
                            "warn" | "warning" => r > g && g.saturating_sub(b) > 25,
                            _ => r > g && g.abs_diff(b) < 20,
                        }
                })
                .count();
            assert!(colored > 12, "{id} dark={dark} colored={colored}");
        }
        let info = pixel("information", PreviewColor(0, 0, 0));
        let about = pixel("about", PreviewColor(0, 0, 0));
        let at = 4 * (8 * 16 + 4);
        assert_eq!(info.rgba[at + 3], 255);
        assert_eq!(about.rgba[at + 3], 0);
        let grip = |name| {
            Artwork::Icon(name)
                .frame(dark, None, None, Playback::Still)
                .unwrap()
                .raster(12, 16)
                .unwrap()
        };
        let narrow = grip("grip-narrow");
        let standard = grip("grip");
        // The dedicated grip keeps the top row at full height in a 12 px slot.
        assert!(narrow.rgba.as_chunks::<4>().0[3 * 12 + 3][3] > 200);
        assert!(standard.rgba.as_chunks::<4>().0[3 * 12 + 3][3] < 100);
    }
}

#[test]
fn artwork_scene_all_layouts_and_scales_have_visible_settled_pixels() {
    for layout in LayoutId::ALL {
        for width in WIDTHS {
            for dark in [false, true] {
                let image = Artwork::Layout(layout, width)
                    .frame(dark, None, None, Playback::Still)
                    .unwrap()
                    .raster(width, width * 5 / 8)
                    .unwrap();
                assert!(
                    image.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 180),
                    "{layout:?} {width}"
                );
            }
        }
    }
}

#[test]
fn artwork_motion_reduced_replay_replacement_and_still_notice() {
    let image = |art: Artwork, playback| {
        art.frame(false, None, None, playback)
            .unwrap()
            .raster(160, 100)
            .unwrap()
    };
    let layout = Artwork::Layout(LayoutId::Tall, 160);
    let still = image(layout, Playback::Still);
    assert_eq!(image(layout, Playback::at(50, true, false)), still);
    let moving = image(layout, Playback::at(140, true, true));
    assert_ne!(moving, still);
    assert_ne!(moving, image(layout, Playback::At(0)));
    assert_eq!(image(layout, Playback::At(5000)), still);
    let notice = Artwork::Diagram(Diagram::SwapNotice);
    assert_eq!(
        image(notice, Playback::At(0)),
        image(notice, Playback::Still)
    );
    assert_ne!(image(notice, Playback::Still), still);
    let before =
        super::super::arrangement_frames(LayoutId::Tall, 4, &LayoutOptions::default()).unwrap();
    let after =
        super::super::arrangement_frames(LayoutId::Grid, 4, &LayoutOptions::default()).unwrap();
    let sample = |ms| swap_frames(&before, &after, (160., 100.), Playback::At(ms)).unwrap();
    assert_ne!(sample(600).0, before);
    assert_eq!(sample(1100).0, before);
    assert_eq!(sample(600), sample(3050));
    assert_eq!(sample(4900), (before, after));
}

#[test]
fn artwork_surface_diagrams_marks_and_live_panes_keep_their_roles() {
    for dark in [false, true] {
        for size in [14, 16, 18, 24, 32] {
            let mark = |active| {
                Artwork::Brand { size, active }
                    .frame(dark, None, None, Playback::Still)
                    .unwrap()
                    .raster(size, size)
                    .unwrap()
            };
            assert_ne!(mark(true), mark(false));
        }
        for diagram in [
            Diagram::Welcome,
            Diagram::Pro,
            Diagram::ProApp,
            Diagram::Spacing,
            Diagram::SpacingSmall,
            Diagram::SpacingPanel,
            Diagram::SpacingPanelSmall,
            Diagram::Warp,
            Diagram::Focus,
            Diagram::Swap,
            Diagram::Resize,
        ] {
            let img = Artwork::Diagram(diagram)
                .frame(dark, None, None, Playback::Still)
                .unwrap()
                .raster(144, 96)
                .unwrap();
            assert!(img.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 180));
        }
        let palette = *super::super::preview_palette(&DrawnValues::DEFAULT, dark);
        let scene =
            super::super::build_scene_with(LayoutId::Tall, &LayoutOptions::default(), 3).unwrap();
        let plan =
            super::super::scene_plan_settled(&scene, &DrawnValues::DEFAULT, 160., 100.).unwrap();
        let image = plan.artwork(&palette).raster(160, 100).unwrap();
        assert_ne!(
            image.rgba[4 * (160 * 25 + 18)..][..4],
            image.rgba[4 * (160 * 70 + 18)..][..4]
        );
    }
}
