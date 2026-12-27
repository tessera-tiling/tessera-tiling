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
pub(super) const REFUSED: &str = "The windows of monitor A do not fit";

/// Windows 1 to 3 and `more` on A, which has the focus, and window 4 on B.
pub(super) fn start(config: &str, more: &[u64], minimums: &[(u64, u32)]) -> Fixture {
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

pub(super) fn tiled(fx: &Fixture, monitor: &str) -> Vec<u64> {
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
        let shown = fx.session.state().effective(Some(output)).layout();
        assert_eq!(shown, LayoutId::Tall);
        assert_eq!(tiled(&fx, "A"), [1, 2, 3]);
        assert_eq!(frames(&fx), before);
        assert_eq!(fx.take_feedback(), [REFUSED]);
    }
}

#[test]
fn the_layout_cycle_goes_on_past_a_layout_that_does_not_fit() {
    let minimums = [(1, 500), (2, 480), (3, 700), (4, 400)];
    let next = || Input::Command(Command::CycleLayout { forward: true });
    let shown = |fx: &Fixture| {
        let output = output_id(&fx.session, "A");
        fx.session.state().effective(Some(output)).layout()
    };
    let mut fx = start(CONFIG, &[], &minimums);
    fx.handle(next()).unwrap();
    settle(&mut fx);
    assert_eq!(shown(&fx), LayoutId::Grid, "past column");
    assert_eq!(tiled(&fx, "A"), [1, 2, 3]);
    assert_eq!(fx.take_feedback(), ["Layout: Grid (1)"]);

    let config = CONFIG.replace("[tall, column, grid, wide]", "[tall, column]");
    let mut fx = start(&config, &[], &minimums);
    let before = frames(&fx);
    assert!(fx.handle(next()).is_err());
    settle(&mut fx);
    assert_eq!(shown(&fx), LayoutId::Tall);
    assert_eq!(frames(&fx), before);
    assert_eq!(fx.take_feedback(), [REFUSED]);
}

#[test]
fn a_main_pane_grown_to_the_limit_and_back_keeps_every_window() {
    let config = CONFIG.replace("A: tall", "A: column");
    let config = format!("{config}window-margins: true\nwindow-margin-size: 10\n");
    let mut fx = start(&config, &[5, 6, 7, 8, 9], &[(1, 200)]);
    let before = frames(&fx);
    let output = output_id(&fx.session, "A");
    let mut steps = 0;
    let mut refused = false;
    for _ in 0..20 {
        let before_ratio = fx
            .session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio;
        if fx.handle(Input::Command(Command::ExpandMain)).is_err() {
            refused = true;
            break;
        }
        settle(&mut fx);
        assert_eq!(fx.take_feedback(), Vec::<String>::new());
        if fx
            .session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio
            == before_ratio
        {
            break;
        }
        steps += 1;
    }
    assert!(steps > 0);
    assert_eq!(
        fx.take_feedback(),
        if refused { vec![REFUSED] } else { vec![] }
    );
    for _ in 0..steps {
        fx.handle(Input::Command(Command::ShrinkMain)).unwrap();
        settle(&mut fx);
    }
    assert_eq!(tiled(&fx, "B"), [4]);
    assert_eq!(frames(&fx), before);
}

/// Without Pro the native layout arranges a monitor that names a custom one.
#[test]
fn a_suspended_custom_layout_does_not_switch_the_refusal_off() {
    let config = CONFIG.replace("A: tall", "A: column");
    let config = format!("{config}window-margins: true\nwindow-margin-size: 10\n");
    let mut fx = start(&config, &[5, 6, 7, 8, 9], &[(1, 200)]);
    let layouts = tessera_app_test_support::FakeCustomLayouts::with_scripts(&[("spiral", "x")]);
    fx.session.install_custom_layouts(Box::new(layouts));
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    fx.session.with_feature_access(free());
    settle(&mut fx);
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none(),
        "the setup"
    );
    assert!(
        fx.session
            .stored_custom_key(fx.session.state().command_output())
            .is_some(),
        "the setup"
    );
    fx.take_feedback();
    let everyone = tiled(&fx, "A");

    let output = output_id(&fx.session, "A");
    let mut steps = 0;
    let mut refused = false;
    for _ in 0..20 {
        let before = fx
            .session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio;
        if fx.handle(Input::Command(Command::ExpandMain)).is_err() {
            refused = true;
            break;
        }
        settle(&mut fx);
        assert_eq!(tiled(&fx, "A"), everyone);
        if fx
            .session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio
            == before
        {
            break;
        }
        steps += 1;
    }
    assert!(steps > 0);
    settle(&mut fx);
    assert_eq!(tiled(&fx, "A"), everyone);
    assert_eq!(
        fx.take_feedback(),
        if refused { vec![REFUSED] } else { vec![] }
    );
}

/// Windows that open can leave the monitor no room for the main pane the user made before.
#[test]
fn a_main_pane_shrinks_step_by_step_on_a_monitor_that_is_already_full() {
    let config = CONFIG.replace("A: tall", "A: column");
    let config = format!("{config}window-margins: true\nwindow-margin-size: 10\n");
    let mut fx = start(&config, &[5, 6, 7, 8, 9], &[]);
    let output = output_id(&fx.session, "A");
    for _ in 0..20 {
        let before = fx
            .session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio;
        let before_frames = frames(&fx);
        if fx.handle(Input::Command(Command::ExpandMain)).is_err() {
            break;
        }
        settle(&mut fx);
        let after = fx
            .session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio;
        if after == before {
            break;
        }
        if frames(&fx) == before_frames {
            eprintln!("ratio changed without frame change: {before} -> {after}");
        }
    }
    for id in 10..=24 {
        let opened = window(id, SCREEN_A, rect(10, 10, 640, 700));
        let mut inventory = fx.shared.inventory.lock().unwrap();
        inventory.as_mut().unwrap().windows.push(opened);
        drop(inventory);
        fx.push_event(tessera_backend::BackendEvent::WindowAppeared(
            WindowId::new(id),
        ));
    }
    settle(&mut fx);
    let everyone = tiled(&fx, "A");
    assert_eq!(everyone.len(), 8 + 15, "the setup");
    fx.take_feedback();
    let output = output_id(&fx.session, "A");
    let fits = |fx: &Fixture| tessera_core::overflow::floors_fit(fx.session.state(), output);
    assert!(!fits(&fx), "the setup");

    let mut steps = 0;
    while !fits(&fx) {
        fx.handle(Input::Command(Command::ShrinkMain)).unwrap();
        settle(&mut fx);
        steps += 1;
        assert_eq!(tiled(&fx, "A"), everyone);
        assert_eq!(tiled(&fx, "B"), [4]);
        assert_eq!(fx.take_feedback(), Vec::<String>::new());
        assert!(steps < 20);
    }
    assert!(steps > 1, "one step alone is not enough");

    let shown = frames(&fx);
    let placed = fx.session.state().placements_for_output(output).unwrap();
    for placement in placed {
        assert!(shown.contains(&placement.frame), "{placement:?}");
    }
    let mut refused = false;
    for _ in 0..20 {
        let before = fx
            .session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio;
        let before_frames = frames(&fx);
        if fx.handle(Input::Command(Command::ExpandMain)).is_err() {
            refused = true;
            break;
        }
        settle(&mut fx);
        let after = fx
            .session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio;
        if after == before {
            break;
        }
        if frames(&fx) == before_frames {
            eprintln!("ratio changed without frame change: {before} -> {after}");
        }
    }
    assert_eq!(
        fx.take_feedback(),
        if refused { vec![REFUSED] } else { vec![] }
    );
    assert!(fits(&fx));
}
