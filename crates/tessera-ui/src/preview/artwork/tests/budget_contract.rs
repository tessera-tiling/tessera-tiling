// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::sync::mpsc::{self, Receiver, Sender};
use tessera_ui_test_support::assert_eq;

struct Picture {
    player: PicturePlayer,
    visible: bool,
    held: Option<PictureReservation>,
    wait: Option<PictureBudgetWait>,
    wake_tx: Sender<()>,
    wake_rx: Receiver<()>,
}

impl Picture {
    fn new() -> Self {
        let (wake_tx, wake_rx) = mpsc::channel();
        Self {
            player: PicturePlayer::default(),
            visible: false,
            held: None,
            wait: None,
            wake_tx,
            wake_rx,
        }
    }

    fn event(&mut self, event: PictureEvent) -> PictureAction {
        let action = self.player.event(0, event);
        if action.drop {
            self.wait = None;
        }
        if action.discard_non_visible {
            self.held = None;
        }
        if action.clear {
            self.visible = false;
        }
        if action.show.is_some() {
            self.visible = true;
            self.held = None;
        }
        action
    }

    fn start(&mut self) -> u64 {
        self.event(PictureEvent::Input(Box::new(playback_test_spec())));
        self.event(PictureEvent::Visibility {
            visible: true,
            attached: true,
        })
        .prepare
        .unwrap()
        .0
    }

    fn show(&mut self, ticket: u64) {
        let action = self.event(PictureEvent::Prepared {
            ticket,
            duration_ms: 0,
            loop_ms: 0,
            frame_ms: 1,
            letters_pending: false,
        });
        assert!(action.show.is_some());
    }

    fn reserve(&mut self, budget: &PictureBudget, bytes: usize, ticket: u64) -> bool {
        let wake = self.wake_tx.clone();
        match budget.reserve_or_wait(bytes, move || {
            let _ = wake.send(());
        }) {
            Some(PictureBudgetRequest::Reserved(reservation)) => {
                self.held = Some(reservation);
                true
            }
            Some(PictureBudgetRequest::Waiting(wait)) => {
                self.wait = Some(wait);
                self.event(PictureEvent::BudgetBlocked { ticket });
                false
            }
            None => {
                self.event(PictureEvent::Failed { ticket });
                false
            }
        }
    }
}

#[test]
fn visible_64_mib_does_not_block_128_mib_replacement() {
    const MIB: usize = 1024 * 1024;
    let budget = PictureBudget::new(128 * MIB);
    let mut picture = Picture::new();
    let first = picture.start();
    assert!(picture.reserve(&budget, 64 * MIB, first));
    picture.show(first);
    let mut next = playback_test_spec();
    next.context.dark = true;
    let action = picture.event(PictureEvent::Input(Box::new(next)));
    assert!(picture.visible);
    assert!(picture.reserve(&budget, 128 * MIB, action.prepare.unwrap().0));
}

#[test]
fn two_waiting_pictures_resume_after_outstanding_work_releases_bytes() {
    let budget = PictureBudget::new(128);
    let worker_a = budget.reserve(64).unwrap();
    let worker_b = budget.reserve(64).unwrap();
    let mut a = Picture::new();
    let mut b = Picture::new();
    let a_ticket = a.start();
    let b_ticket = b.start();
    assert!(!a.reserve(&budget, 128, a_ticket));
    assert!(!b.reserve(&budget, 128, b_ticket));
    drop(worker_a);
    assert_eq!(a.wake_rx.try_recv(), Ok(()));
    assert_eq!(b.wake_rx.try_recv(), Ok(()));
    assert_eq!(
        a.event(PictureEvent::BudgetAvailable { ticket: a_ticket })
            .prepare
            .unwrap()
            .0,
        a_ticket
    );
    assert!(!a.reserve(&budget, 128, a_ticket));
    assert_eq!(
        b.event(PictureEvent::BudgetAvailable { ticket: b_ticket })
            .prepare
            .unwrap()
            .0,
        b_ticket
    );
    assert!(!b.reserve(&budget, 128, b_ticket));
    drop(worker_b);
    assert_eq!(a.wake_rx.try_recv(), Ok(()));
    assert_eq!(b.wake_rx.try_recv(), Ok(()));
    a.event(PictureEvent::BudgetAvailable { ticket: a_ticket });
    assert!(a.reserve(&budget, 128, a_ticket));
    b.event(PictureEvent::BudgetAvailable { ticket: b_ticket });
    assert!(!b.reserve(&budget, 128, b_ticket));
    a.show(a_ticket);
    assert_eq!(b.wake_rx.try_recv(), Ok(()));
    b.event(PictureEvent::BudgetAvailable { ticket: b_ticket });
    assert!(b.reserve(&budget, 128, b_ticket));
    b.show(b_ticket);
    assert!(a.visible && b.visible);
}

#[test]
fn request_larger_than_limit_never_waits() {
    let budget = PictureBudget::new(128);
    let (tx, rx) = mpsc::channel();
    assert!(
        budget
            .reserve_or_wait(129, move || {
                let _ = tx.send(());
            })
            .is_none()
    );
    assert!(rx.try_recv().is_err());
    let mut picture = Picture::new();
    let ticket = picture.start();
    assert!(!picture.reserve(&budget, 129, ticket));
    assert!(
        picture
            .event(PictureEvent::BudgetAvailable { ticket })
            .prepare
            .is_none()
    );
}

#[test]
fn oversized_still_keeps_same_subject_but_clears_another() {
    let mut picture = Picture::new();
    let ticket = picture.start();
    picture.show(ticket);
    let mut same = playback_test_spec();
    same.pixels = (4097, 4097);
    same.still_bytes = picture_preparation_bytes(4097, 4097, false);
    same.frame_bytes = same.still_bytes;
    assert!(!picture.event(PictureEvent::Input(Box::new(same))).clear);
    assert!(picture.visible);
    let mut different = playback_test_spec();
    use crate::toolkit::{
        component::{NodeKind, TreeNode},
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("another"),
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
        std::rc::Rc::new(DrawnValues::DEFAULT),
    );
    different.source = PictureSource::of(&resolved);
    different.pixels = (4097, 4097);
    different.still_bytes = picture_preparation_bytes(4097, 4097, false);
    different.frame_bytes = different.still_bytes;
    assert!(
        picture
            .event(PictureEvent::Input(Box::new(different)))
            .clear
    );
    assert!(!picture.visible);
}

#[test]
fn replacement_cancels_old_wait_and_ignores_its_preparation() {
    let budget = PictureBudget::new(128);
    let blocker = budget.reserve(128).unwrap();
    let mut picture = Picture::new();
    let old = picture.start();
    assert!(!picture.reserve(&budget, 128, old));
    let mut next = playback_test_spec();
    next.context.dark = true;
    let new_ticket = picture
        .event(PictureEvent::Input(Box::new(next)))
        .prepare
        .unwrap()
        .0;
    assert!(!picture.reserve(&budget, 128, new_ticket));
    assert!(
        picture
            .event(PictureEvent::Prepared {
                ticket: old,
                duration_ms: 0,
                loop_ms: 0,
                frame_ms: 1,
                letters_pending: false,
            })
            .show
            .is_none()
    );
    drop(blocker);
    assert_eq!(picture.wake_rx.try_recv(), Ok(()));
    assert!(picture.wake_rx.try_recv().is_err());
    assert_eq!(
        picture
            .event(PictureEvent::BudgetAvailable { ticket: new_ticket })
            .prepare
            .unwrap()
            .0,
        new_ticket
    );
}

#[test]
fn closing_waiting_picture_cancels_wait_and_returns_held_bytes() {
    let budget = PictureBudget::new(128);
    let mut picture = Picture::new();
    let ticket = picture.start();
    picture.held = budget.reserve(64);
    let (tx, rx) = mpsc::channel();
    let wait = budget.reserve_or_wait(128, move || {
        let _ = tx.send(());
    });
    picture.wait = match wait {
        Some(PictureBudgetRequest::Waiting(wait)) => Some(wait),
        _ => panic!("expected wait"),
    };
    picture.event(PictureEvent::BudgetBlocked { ticket });
    let closed = picture.event(PictureEvent::Visibility {
        visible: false,
        attached: false,
    });
    assert!(closed.prepare.is_none());
    assert!(budget.reserve(128).is_some());
    assert!(rx.try_recv().is_err());
}
