// SPDX-License-Identifier: GPL-3.0-or-later
//! Compare the running arrangement with a fresh session on the same desktop.

use std::collections::BTreeMap;

use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestRunner};
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::*;
use tessera_backend::{BackendEvent, OutputId, ShortcutAction, WindowId};
use tessera_core::actions::{IndexedFamily, action_ids, parse_indexed};
use tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY;
use tessera_core::layout::LayoutId;
use tessera_ui::PreferencesChange;

#[derive(Clone, Debug)]
enum Step {
    Shortcut(String),
    Pick(&'static str, LayoutId),
    Reload,
    Restart,
    ToggleMonitor,
}

impl Step {
    fn carries_windows(&self) -> bool {
        let Self::Shortcut(id) = self else {
            return false;
        };
        // A directional swap at the edge can continue on the next output.
        matches!(
            id.as_str(),
            "swap-left"
                | "swap-right"
                | "swap-up"
                | "swap-down"
                | "swap-screen-cw"
                | "swap-screen-ccw"
        ) || matches!(
            parse_indexed(id),
            Some((IndexedFamily::ThrowScreen | IndexedFamily::SwapScreen, _))
        )
    }
}

fn steps() -> impl Strategy<Value = Step> {
    let mut ids = action_ids();
    for id in [
        // Transient window state and limits change the set of visible tiles.
        "toggle-zoom-focused",
        "toggle-float",
        "toggle-sticky",
        "assign-scratchpad",
        "toggle-scratchpad",
        "increase-window-max-count",
        "decrease-window-max-count",
        // These stop arranging windows or restore their original frames.
        "disable-tiling",
        "toggle-tiling",
        "toggle-presentation-mode",
        "restore-window-positions",
        "relaunch-controller",
        // The fixture has one occupied workspace and no custom layout or window rules.
        "select-previous-workspace",
        "throw-space-left",
        "throw-space-right",
        "command1",
        "command2",
        "command3",
        "command4",
        "save-focused-window-rule",
    ] {
        let index = ids
            .iter()
            .position(|key| key == id)
            .unwrap_or_else(|| panic!("obsolete exclusion: {id}"));
        ids.remove(index);
    }
    // Numbered shortcuts need a real target on this two-monitor desktop.
    ids.retain(|id| match parse_indexed(id) {
        Some((IndexedFamily::ThrowSpace, _)) => false,
        Some((_, screen)) => screen <= 2,
        None => true,
    });
    prop_oneof![
        7 => prop::sample::select(ids).prop_map(Step::Shortcut),
        2 => (prop::sample::select(vec!["A", "B"]),
            prop::sample::select(vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column]))
            .prop_map(|(output, layout)| Step::Pick(output, layout)),
        1 => Just(Step::Reload),
        1 => Just(Step::Restart),
    ]
}

fn frames(fx: &Fixture) -> Vec<(i32, i32, u32, u32)> {
    let inventory = fx.shared.inventory.lock().unwrap();
    let mut sorted: Vec<_> = inventory
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .map(|window| {
            let r = window.frame;
            (r.x(), r.y(), r.width(), r.height())
        })
        .collect();
    sorted.sort_unstable();
    sorted
}

fn monitors(fx: &Fixture) -> BTreeMap<WindowId, Option<OutputId>> {
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .map(|window| (window.window, window.output))
        .collect()
}

fn start(fx: &mut Fixture) {
    fx.handle(Input::Start).unwrap();
    settle(&mut fx.session);
}

#[derive(Clone, Copy, Debug)]
struct Case {
    workspace: bool,
    independent: bool,
    quit: bool,
}

#[derive(Clone, Copy)]
enum Check {
    Frames,
    Monitors,
    NoOverlap,
}

// A window can wait for a neighbour to vacate its tile. Compare by window here
// so a swap counts as motion even when the set of rectangles stays the same.
fn settled_frames(fx: &mut Fixture, clock: &ManualClock) -> Vec<(i32, i32, u32, u32)> {
    const MAX_ROUNDS: usize = 8;
    let observe = |fx: &Fixture| {
        let inventory = fx.shared.inventory.lock().unwrap();
        inventory
            .as_ref()
            .unwrap()
            .windows
            .iter()
            .map(|window| (window.window, window.frame))
            .collect::<BTreeMap<_, _>>()
    };
    let mut previous = observe(fx);
    for _ in 0..MAX_ROUNDS {
        // As long as the wait after which an unanswered request goes out again.
        clock.advance(std::time::Duration::from_millis(500));
        settle(&mut fx.session);
        let current = observe(fx);
        if current == previous {
            return frames(fx);
        }
        previous = current;
    }
    panic!("window frames did not settle in {MAX_ROUNDS} rounds: {previous:?}");
}

fn restart(fx: &mut Fixture, clock: &ManualClock, quit: bool, check: Check) {
    let before = settled_frames(fx, clock);
    if quit {
        fx.handle(Input::Shutdown).unwrap();
    }
    fx.session = reopen(&fx.config, &fx.shared);
    fx.session.set_clock(Box::new(clock.clone()));
    start(fx);
    if matches!(check, Check::Frames) {
        assert_eq!(settled_frames(fx, clock), before);
    }
}

fn finish_step(fx: &mut Fixture, clock: &ManualClock) {
    settle(&mut fx.session);
    clock.advance(REMEMBERED_LAYOUT_SAVE_DELAY);
    settle(&mut fx.session);
}

#[test]
fn cancelling_main_count_restores_the_original_tiles_before_and_after_restart() {
    let mut fx = fixture_with(
        "layouts: [tall, wide, bsp, column]\nfloat-small-windows: false\n\
         per-workspace-layouts: false\nindependent-layouts-per-output: true\n",
        Some(inventory_with_window_four()),
    );
    *fx.shared.apply_frames.lock().unwrap() = true;
    let clock = fx.manual_clock();
    start(&mut fx);
    let original = settled_frames(&mut fx, &clock);
    let a = output_id(&fx.session, "A");
    for (key, count) in [("increase-main", 2), ("decrease-main", 1)] {
        fx.push_event(BackendEvent::ShortcutTriggered(
            ShortcutAction::from_key(key).unwrap(),
        ));
        finish_step(&mut fx, &clock);
        let live = fx.session.state().effective(Some(a));
        let (config, _) = tessera_config::load_config(&fx.config).unwrap();
        let entries = config.output_layout_entries();
        let saved = &entries["port-a"];
        assert_eq!(live.layout(), LayoutId::Tall);
        assert_eq!(live.options.main_pane_count, count);
        assert_eq!(saved.layout, live.layout());
        assert_eq!(
            saved.main_pane_count.unwrap_or(1) as usize,
            count,
            "{key} live={:?} saved={saved:?}",
            live.options
        );
    }
    restart(&mut fx, &clock, false, Check::Frames);
    assert_eq!(frames(&fx), original);
}

fn only_monitor_a(fx: &Fixture) -> bool {
    let inventory = fx.shared.inventory.lock().unwrap();
    inventory.as_ref().unwrap().outputs.len() == 1
}

fn toggle_monitor(fx: &mut Fixture) {
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let desk = inventory.as_mut().unwrap();
        if desk.outputs.len() == 2 {
            desk.outputs.retain(|o| o.output != SCREEN_B);
            desk.screen = OUTPUT_A_FRAME;
            for window in &mut desk.windows {
                if window.output == Some(SCREEN_B) {
                    window.output = Some(SCREEN_A);
                    window.frame = rect(15, 15, 600, 600);
                    window.client = window.frame;
                }
            }
        } else {
            let original = snapshot();
            desk.outputs = original.outputs;
            desk.screen = original.screen;
        }
    }
    fx.push_event(BackendEvent::OutputsChanged);
}

fn assert_disjoint_tiles(fx: &mut Fixture, clock: &ManualClock, step: &Step) {
    settled_frames(fx, clock);
    let state = fx.session.state();
    let inventory = fx.shared.inventory.lock().unwrap();
    let desk = inventory.as_ref().unwrap();
    for window in state.windows.values() {
        assert!(
            !window.is_floating(),
            "after {step:?}: window {:?} unexpectedly floats",
            window.id()
        );
    }
    let mut tiles = Vec::new();
    for window in state.windows.values().filter(|w| state.is_window_tiled(w)) {
        // Maximized and the secondary stack of TwoPane share space by design.
        if matches!(
            state.effective(Some(window.output())).layout(),
            LayoutId::Maximized | LayoutId::TwoPane | LayoutId::TwoPaneRight | LayoutId::Floating
        ) {
            continue;
        }
        let id = window.id();
        let frame = desk.window(id).unwrap().frame;
        for &(other, occupied) in &tiles {
            assert!(
                frame.intersection(occupied).is_none(),
                "after {step:?}: tiles overlap: {id:?} {frame:?} and {other:?} {occupied:?}"
            );
        }
        tiles.push((id, frame));
    }
}

fn exercise(case: Case, sequence: &[Step], check: Check) {
    let layouts = match check {
        Check::NoOverlap => "layouts: [bsp, tall, wide, column]",
        Check::Frames | Check::Monitors => {
            "layouts: [tall, wide, bsp, column]\nfloat-small-windows: false"
        }
    };
    let config = format!(
        "{layouts}\nper-workspace-layouts: {}\nindependent-layouts-per-output: {}\n",
        case.workspace, case.independent
    );
    let mut fx = fixture_with(&config, Some(inventory_with_window_four()));
    if matches!(check, Check::NoOverlap) {
        // Recovery needs a class to match a tile to its saved size.
        for id in monitors(&fx).into_keys() {
            let metadata = app_metadata("app", "App", "private");
            fx.shared.metadata.lock().unwrap().insert(id, metadata);
        }
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    let clock = fx.manual_clock();
    start(&mut fx);
    for step in sequence {
        let before = monitors(&fx);
        match step {
            Step::Shortcut(id) => fx.push_event(BackendEvent::ShortcutTriggered(
                ShortcutAction::from_key(id).unwrap(),
            )),
            // The program refuses a layout for a monitor that is away.
            Step::Pick("B", _) if only_monitor_a(&fx) => {}
            Step::Pick(output, layout) => {
                apply_change(
                    &mut fx.session,
                    PreferencesChange::SetWorkspaceOutputLayout {
                        workspace: 0,
                        output: (*output).to_owned(),
                        layout: *layout,
                    },
                )
                .unwrap();
            }
            Step::Reload => {
                fx.handle(Input::Reload).unwrap();
            }
            Step::ToggleMonitor => {
                toggle_monitor(&mut fx);
                settle(&mut fx.session);
                // The windows stay where they are until the set of monitors is quiet this long.
                clock.advance(std::time::Duration::from_secs(2));
            }
            Step::Restart => restart(&mut fx, &clock, case.quit, check),
        }
        finish_step(&mut fx, &clock);
        if matches!(check, Check::NoOverlap) {
            assert_disjoint_tiles(&mut fx, &clock, step);
        }
        if matches!(check, Check::Monitors) && !step.carries_windows() {
            assert_eq!(monitors(&fx), before, "after {step:?}");
        }
    }
    let before = monitors(&fx);
    restart(&mut fx, &clock, case.quit, check);
    if matches!(check, Check::NoOverlap) {
        assert_disjoint_tiles(&mut fx, &clock, &Step::Restart);
    }
    if matches!(check, Check::Monitors) {
        assert_eq!(monitors(&fx), before, "after final restart");
    }
}

fn run(
    check: Check,
    case: Case,
    seed: u64,
    cases: u32,
    sequences: &impl Strategy<Value = Vec<Step>>,
) {
    let mut runner = TestRunner::new(Config {
        cases,
        rng_seed: RngSeed::Fixed(seed),
        failure_persistence: None,
        ..Config::default()
    });
    runner
        .run(sequences, |sequence| {
            exercise(case, &sequence, check);
            Ok(())
        })
        .unwrap_or_else(|error| panic!("seed={seed} {case:?}: {error}"));
}

fn generated(check: Check) {
    let sequences = prop::collection::vec(steps(), 1..=6);
    // Unplugging moves windows by design, so only the overlap check changes outputs.
    let docks = (
        prop::collection::vec(steps(), 0..=2),
        prop::collection::vec(steps(), 0..=2),
    )
        .prop_map(|(mut before, away)| {
            before.push(Step::ToggleMonitor);
            before.extend(away);
            before.extend([Step::Restart, Step::ToggleMonitor]);
            before
        });
    for bits in 0..8_u64 {
        let case = Case {
            workspace: bits & 1 != 0,
            independent: bits & 2 != 0,
            quit: bits & 4 != 0,
        };
        let seed = 0x5eed_0000 + bits;
        if matches!(check, Check::NoOverlap) {
            run(check, case, seed, 8, &docks);
        } else {
            run(check, case, seed, 8, &sequences);
        }
    }
}

#[test]
fn restart_gives_back_the_frames() {
    // Keep the one-step shared-layout regression independent of catalog order.
    run(
        Check::Frames,
        Case {
            workspace: false,
            independent: false,
            quit: false,
        },
        0x5eed,
        1,
        &Just(vec![Step::Shortcut("select-wide-layout".into())]),
    );
    generated(Check::Frames);
}

#[test]
fn only_a_carrying_command_changes_the_monitor() {
    generated(Check::Monitors);
}

#[test]
fn tiles_stay_disjoint_when_restarting_without_a_monitor() {
    generated(Check::NoOverlap);
}
