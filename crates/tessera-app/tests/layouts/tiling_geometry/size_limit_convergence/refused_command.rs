// SPDX-License-Identifier: GPL-3.0-or-later
//! A size or layout command that leaves its own monitor no room is refused with a notice: no
//! window leaves the monitor for it.

use super::readmission::desk;
use super::*;

use tessera_core::layout::LayoutId;

const CONFIG: &str = "\
per-workspace-layouts: false
layouts: [tall, column, grid, wide]
independent-layouts-per-output: true
tessera-output-layouts: { A: tall, B: grid }
";
const REFUSED: &str = "The windows of monitor A do not fit";

/// Windows 1 to 3 and `more` on A, which has the focus, and window 4 on B.
fn start(config: &str, more: &[u64], minimums: &[(u64, u32)]) -> Fixture {
    let mut inventory = desk();
    inventory.windows.retain(|w| w.window.raw() <= 4);
    let opened = more
        .iter()
        .map(|id| window(*id, SCREEN_A, rect(10, 10, 640, 700)));
    inventory.windows.extend(opened);
    let mut fx = fixture_with(config, Some(inventory));
    declare(&fx, minimums);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    fx.handle(Input::Command(Command::FocusWindow(WindowId::new(1))))
        .unwrap();
    settle(&mut fx);
    assert_eq!(fx.take_feedback(), Vec::<String>::new(), "the setup");
    assert_eq!(tiled(&fx, "B"), [4], "the setup");
    fx
}

fn tiled(fx: &Fixture, monitor: &str) -> Vec<u64> {
    let output = output_id(&fx.session, monitor);
    let ids = fx.session.state().tiled_window_ids(output);
    ids.into_iter().map(WindowId::raw).collect()
}

fn frames(fx: &Fixture) -> Vec<Rect> {
    let inventory = fx.shared.inventory.lock().unwrap();
    let windows = &inventory.as_ref().unwrap().windows;
    windows.iter().map(|w| w.frame).collect()
}

#[test]
fn a_layout_that_does_not_fit_its_monitor_is_refused_with_a_notice() {
    let mut fx = start(CONFIG, &[], &[(1, 500), (2, 480), (3, 700), (4, 400)]);
    let before = frames(&fx);
    let output = output_id(&fx.session, "A");
    let command = Box::new(Command::SelectLayout(LayoutId::Column));
    for command in [
        Command::SelectLayout(LayoutId::Column),
        Command::OnOutput { output, command },
    ] {
        assert!(fx.handle(Input::Command(command)).is_err());
        settle(&mut fx);
        let shown = fx.session.state().output_layout(output).unwrap().layout;
        assert_eq!(shown, LayoutId::Tall);
        assert_eq!(tiled(&fx, "A"), [1, 2, 3]);
        assert_eq!(frames(&fx), before);
        assert_eq!(fx.take_feedback(), [REFUSED]);
    }
}

#[test]
fn a_main_pane_grown_to_the_limit_and_back_keeps_every_window() {
    let config = CONFIG.replace("A: tall", "A: column");
    let config = format!("{config}window-margins: true\nwindow-margin-size: 10\n");
    let mut fx = start(&config, &[5, 6, 7, 8, 9], &[(1, 200)]);
    let before = frames(&fx);
    let mut steps = 0;
    while fx.handle(Input::Command(Command::ExpandMain)).is_ok() {
        settle(&mut fx);
        assert_eq!(fx.take_feedback(), Vec::<String>::new());
        steps += 1;
        assert!(steps < 20, "the last steps leave no room for eight windows");
    }
    assert!(steps > 0);
    assert_eq!(fx.take_feedback(), [REFUSED]);
    for _ in 0..steps {
        fx.handle(Input::Command(Command::ShrinkMain)).unwrap();
        settle(&mut fx);
    }
    assert_eq!(tiled(&fx, "B"), [4]);
    assert_eq!(frames(&fx), before);
}
