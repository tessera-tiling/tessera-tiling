// SPDX-License-Identifier: GPL-3.0-or-later
//! A monitor whose layout refuses its windows never stops the other monitors, and is no
//! failure of the session.

use super::readmission::{DESK, desk, edit};
use super::*;

/// The desk with a wide margin and a main column that leaves the eight windows of A no room.
fn a_refuses() -> Fixture {
    let config =
        format!("{DESK}window-margins: true\nwindow-margin-size: 10\nwindow-minimum-width: 200\n");
    let mut fx = fixture_with(&config, Some(desk()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    let a = output_id(&fx.session, "A");
    fx.handle(Input::Command(Command::OnOutput {
        output: a,
        command: Box::new(Command::SetMainPaneRatio(0.70)),
    }))
    .unwrap();
    settle(&mut fx);
    fx.take_feedback();
    edit(&fx, |inventory| {
        for id in 8..=12 {
            let opened = window(id, SCREEN_A, rect(10, 10, 640, 700));
            inventory.windows.push(opened);
        }
        inventory.windows.retain(|info| info.window.raw() != 7);
    });
    fx
}

const REFUSED: &str = "The minimum window size in the preferences does not fit monitor A";

fn frame_of(fx: &Fixture, id: u64) -> Rect {
    let inventory = fx.shared.inventory.lock().unwrap();
    let info = inventory.as_ref().unwrap().window(WindowId::new(id));
    info.unwrap().frame
}

#[test]
fn a_retile_that_one_monitor_refuses_still_places_the_other() {
    let mut fx = a_refuses();
    let before = frame_of(&fx, 4);
    settle(&mut fx);

    assert_ne!(
        frame_of(&fx, 4),
        before,
        "B gives the room of window 7 away"
    );
    assert_eq!(fx.take_feedback(), [REFUSED]);
}

#[test]
fn a_command_that_one_monitor_refuses_still_reaches_the_other() {
    let mut fx = a_refuses();
    settle(&mut fx);
    let (first, second) = (frame_of(&fx, 4), frame_of(&fx, 5));
    fx.handle(Input::Command(Command::SwapWindows {
        left: WindowId::new(4),
        right: WindowId::new(5),
    }))
    .unwrap();
    settle(&mut fx);
    assert_eq!((frame_of(&fx, 4), frame_of(&fx, 5)), (second, first));

    fx.handle(Input::Command(Command::DisableTiling)).unwrap();
    edit(&fx, |inventory| {
        let info = &mut inventory.windows[3];
        info.frame = rect(1400, 50, 300, 300);
    });
    settle(&mut fx);
    fx.handle(Input::Command(Command::EnableTiling)).unwrap();
    settle(&mut fx);
    assert_eq!(frame_of(&fx, 4), second, "B is arranged again");
}
