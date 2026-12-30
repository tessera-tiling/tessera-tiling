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
        let first = player.event(100, SHOWN);
        assert_eq!(
            player.event(137, prepared(first)).show,
            Some(Playback::At(0))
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
        let first = player.event(10, input(72));
        let ticket = first.prepare.expect("animated frame requested").0;
        player.event(11, PictureEvent::Failed { ticket });
    });
    let diagnostic: Vec<_> = lines
        .iter()
        .filter(|line| line.contains(" diagnostic="))
        .collect();
    assert_eq!(diagnostic.len(), 3, "{lines:?}");
    assert!(
        diagnostic[0].contains("diagnostic=request") && diagnostic[0].contains("playback=At(0)"),
        "{lines:?}"
    );
    assert!(
        diagnostic[1].contains("diagnostic=failed") && diagnostic[1].contains("playback=At(0)"),
        "{lines:?}"
    );
    assert!(
        diagnostic[2].contains("diagnostic=request") && diagnostic[2].contains("playback=Still"),
        "{lines:?}"
    );
}
