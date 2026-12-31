// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::sync::{Arc, Mutex};
use tessera_ui_test_support::assert_eq;

const SHOWN: PictureEvent = PictureEvent::Visibility {
    visible: true,
    attached: true,
};

fn input(width: u32) -> PictureEvent {
    PictureEvent::Input(Box::new(PictureSpec {
        pixels: (width, 48),
        ..playback_test_spec()
    }))
}

fn prepared(action: PictureAction) -> PictureEvent {
    PictureEvent::Prepared {
        ticket: action.prepare.expect("a frame is asked for").0,
        duration_ms: 100,
        loop_ms: 100,
        frame_ms: 20,
        letters_pending: false,
    }
}

fn logged(run: impl FnOnce(&mut PicturePlayer)) -> Vec<String> {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&lines);
    let subscriber = tessera_ui_test_support::first_frame::subscriber(move |line| {
        sink.lock().unwrap().push(line.to_owned());
    });
    tracing::subscriber::with_default(subscriber, || run(&mut PicturePlayer::default()));
    lines.lock().unwrap().clone()
}

fn first_frames(run: impl FnOnce(&mut PicturePlayer)) -> Vec<String> {
    let mut lines = logged(run);
    lines.retain(|line| !line.contains(" prepare_ms=") && !line.contains(" diagnostic="));
    lines
}

#[test]
fn every_prepared_frame_is_logged_with_its_size_and_its_wait() {
    let lines = logged(|player| {
        player.event(0, SHOWN);
        let first = player.event(10, input(72));
        player.event(25, prepared(first));
        let second = player.event(45, PictureEvent::Wake);
        player.event(52, prepared(second));
    });
    let waits: Vec<_> = lines
        .iter()
        .filter(|line| line.contains(" pixels=Some((72, 48)) "))
        .filter_map(|line| line.split_once(" prepare_ms=").map(|(_, wait)| wait))
        .collect();
    assert_eq!(waits, ["15", "7"], "{lines:?}");
}

#[test]
fn first_frame_is_logged_once_with_its_waits_and_a_later_resize_is_reported() {
    let lines = first_frames(|player| {
        player.event(40, input(72));
        player.event(60, input(80));
        let still = player.event(100, SHOWN);
        assert_eq!(
            player.event(137, prepared_still(&still)).show,
            Some(Playback::Still)
        );
        let second = player.event(157, PictureEvent::Wake);
        assert!(player.event(160, prepared(second)).show.is_some());
        let resized = player.event(200, input(72));
        assert!(player.event(260, prepared(resized)).show.is_some());
    });
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].ends_with(" created_ms=97 visible_ms=37"),
        "{lines:?}"
    );
    assert!(lines[1].ends_with(" resized=(72, 48)"), "{lines:?}");
}

#[test]
fn first_frame_time_starts_again_for_a_place_that_was_emptied() {
    let lines = first_frames(|player| {
        player.event(0, SHOWN);
        player.event(10, input(72));
        player.event(50, PictureEvent::Empty);
        let action = player.event(80, input(72));
        player.event(100, prepared(action));
    });
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].ends_with(" created_ms=20 visible_ms=20"),
        "{lines:?}"
    );
}

#[test]
fn failed_animated_preparation_and_still_fallback_are_logged() {
    let lines = logged(|player| {
        player.event(0, SHOWN);
        let still = player.event(10, input(72));
        let first = past_the_still(player, 10, still);
        let ticket = first.prepare.expect("animated frame requested").0;
        player.event(11, PictureEvent::Failed { ticket });
    });
    let diagnostic: Vec<_> = lines
        .iter()
        .filter(|line| line.contains(" diagnostic="))
        .collect();
    let expected = [
        ("request", "Still"),
        ("request", "At(0)"),
        ("failed", "At(0)"),
        ("request", "Still"),
    ];
    assert_eq!(diagnostic.len(), expected.len(), "{lines:?}");
    for (line, (what, playback)) in diagnostic.iter().zip(expected) {
        assert!(
            line.contains(&format!("diagnostic={what}"))
                && line.contains(&format!("playback={playback}")),
            "{lines:?}"
        );
    }
}

/// A still carries no timing: the player cannot learn from it that its picture moves.
fn prepared_still(action: &PictureAction) -> PictureEvent {
    PictureEvent::Prepared {
        ticket: action.prepare.expect("a still is asked for").0,
        duration_ms: 0,
        loop_ms: 0,
        frame_ms: 20,
        letters_pending: false,
    }
}

fn asked(action: &PictureAction) -> Option<Playback> {
    action.prepare.map(|(_, playback)| playback)
}

#[test]
fn an_empty_place_shows_its_still_and_then_starts_the_animation() {
    let mut player = PicturePlayer::default();
    player.event(0, SHOWN);
    let still = player.event(10, input(72));
    assert_eq!(asked(&still), Some(Playback::Still));
    let shown = player.event(250, prepared_still(&still));
    assert_eq!(
        (shown.show, shown.wake_ms),
        (Some(Playback::Still), Some(0))
    );
    let animation = player.event(251, PictureEvent::Wake);
    assert_eq!(asked(&animation), Some(Playback::At(0)));
    // The clock of the animation starts with its own first frame, not with the still.
    let moving = player.event(400, prepared(animation));
    assert_eq!(
        (moving.show, moving.wake_ms),
        (Some(Playback::At(0)), Some(20))
    );
    let resized = player.event(500, input(80));
    assert_eq!(
        asked(&resized),
        Some(Playback::At(0)),
        "a place that shows a picture is not empty"
    );
}

#[test]
fn with_reduced_motion_the_still_is_the_final_picture() {
    let mut player = PicturePlayer::default();
    player.event(0, SHOWN);
    let still = player.event(
        10,
        PictureEvent::Input(Box::new(PictureSpec {
            reduced_motion: true,
            ..playback_test_spec()
        })),
    );
    assert_eq!(asked(&still), Some(Playback::Still));
    let shown = player.event(20, prepared_still(&still));
    assert_eq!((shown.show, shown.wake_ms), (Some(Playback::Still), None));
    assert_eq!(
        player.event(40, PictureEvent::Wake),
        PictureAction::default()
    );
}

#[test]
fn an_animation_that_fails_after_its_still_is_not_asked_again() {
    let mut player = PicturePlayer::default();
    player.event(0, SHOWN);
    let still = player.event(10, input(72));
    player.event(20, prepared_still(&still));
    let animation = player.event(21, PictureEvent::Wake);
    let ticket = animation.prepare.expect("the animation is asked for").0;
    let fallback = player.event(30, PictureEvent::Failed { ticket });
    assert_eq!(asked(&fallback), Some(Playback::Still));
    let shown = player.event(40, prepared_still(&fallback));
    assert_eq!((shown.show, shown.wake_ms), (Some(Playback::Still), None));
}
