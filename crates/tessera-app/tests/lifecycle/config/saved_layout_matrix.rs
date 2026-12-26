// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session shows after a change is what it shows after a restart, a reload, a profile
//! switch and a monitor that returns.

use crate::config::common;
use common::*;

use std::time::Instant;

use rstest::rstest;
use tessera_app::control::{ControlJob, PendingOps};
use tessera_app::wiring::{App, StartupEnv, SystemClock};
use tessera_app_test_support::extension::FakeLicense;
use tessera_app_test_support::{FakeContextProfiles, FakeCustomLayouts, FakeWallClock};
use tessera_backend::BackendRegistry;
use tessera_config::RawValue;
use tessera_control::{AgentRequest, CONFIRM_DEADLINE, Request, StateView};
use tessera_core::layout::LayoutId::{self, Bsp, Column, Tall, Wide};
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_core::{ArrangementMode, Command, LayoutMemory, TilingScope, WorkspaceId};
use tessera_ui::PreferencesChange as P;
use tessera_ui::preferences::ArrangementChoice;
use tessera_ui::tray::TrayAction;

const SPIRAL: &[(&str, &str)] = &[("spiral", "x")];

fn restart(fx: &Fixture) -> App {
    restart_with_access(fx, pro())
}

fn restart_with_access(fx: &Fixture, access: tessera_app::LicenseState) -> App {
    let factory: &'static Factory = Box::leak(Box::new(Factory(std::sync::Arc::clone(&fx.shared))));
    let mut app = App::load_with_registry_and_env(
        fx.config.clone(),
        "en",
        &BackendRegistry::new().register(factory),
        Box::new(SystemClock),
        StartupEnv {
            extensions: tessera_app::Extensions::none()
                .with_license(FakeLicense(access))
                .with_custom_layouts(|| Box::new(FakeCustomLayouts::with_scripts(SPIRAL))),
            ..StartupEnv::hermetic()
        },
    )
    .expect("the session opens")
    .0;
    start(&mut app);
    app
}

fn start(app: &mut App) {
    app.handle(Input::Start).result.expect("the session starts");
    app.handle(Input::Tick).result.expect("the tick runs");
}

/// What the user sees of every choice.
fn seen(app: &App) -> Vec<String> {
    let state = app.state();
    let view = StateView::new(state);
    let mut out = vec![format!(
        "{:?} {:?} tiling={} max={}",
        state.policy.arrangement,
        state.policy.layout_memory,
        state.policy.tiling_enabled,
        state.policy.window_max_count
    )];
    for (name, output) in ["A", "B"].iter().zip(&view.outputs) {
        out.push(format!(
            "{name}: {} {:.3} x{}",
            output.layout, output.main_ratio, output.main_pane_count
        ));
        if output.layout != "spiral" {
            let frames: Vec<_> = state
                .placements_for_output(output_id(app, name))
                .map(|all| {
                    all.iter()
                        .map(|p| {
                            let f = p.frame;
                            format!(
                                "{}:{},{},{}x{}",
                                p.window.raw(),
                                f.x(),
                                f.y(),
                                f.width(),
                                f.height()
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            out.push(format!("{name} frames {}", frames.join(" ")));
        }
    }
    out
}

enum Step {
    In(Input),
    Agent(Command),
}

fn command(command: Command) -> Step {
    Step::In(Input::Command(command))
}
fn prefs(change: P) -> Step {
    Step::In(Input::Preferences(change))
}
fn prefs_b(b: u32, change: P) -> Step {
    prefs(P::OnOutput {
        output: b,
        change: Box::new(change),
    })
}
fn pick(workspace: u32, layout: LayoutId) -> Step {
    prefs(P::SetWorkspaceOutputLayout {
        workspace,
        output: "B".into(),
        layout,
    })
}

/// Every way to change a layout, a main pane, a split or a limit.
fn steps(b: tessera_core::OutputId, area: u32) -> Vec<(&'static str, Vec<Step>)> {
    let on_b = |inner| {
        command(Command::OnOutput {
            output: b,
            command: Box::new(inner),
        })
    };
    vec![
        (
            "command select wide",
            vec![command(Command::SelectLayout(Wide))],
        ),
        (
            "command select tall (same)",
            vec![command(Command::SelectLayout(Tall))],
        ),
        (
            "command toggle wide",
            vec![command(Command::ToggleLayout(Wide))],
        ),
        (
            "command cycle",
            vec![command(Command::CycleLayout { forward: true })],
        ),
        (
            "command ratio",
            vec![command(Command::SetMainPaneRatio(0.62))],
        ),
        ("command count", vec![command(Command::SetMainPaneCount(2))]),
        ("command expand", vec![command(Command::ExpandMain)]),
        (
            "command increase",
            vec![command(Command::IncreaseMainPaneCount)],
        ),
        ("command equalize", vec![command(Command::EqualizeSplits)]),
        (
            "command bsp + flip",
            vec![
                command(Command::SelectLayout(Bsp)),
                command(Command::FlipBspSplit),
            ],
        ),
        (
            "command limit",
            vec![command(Command::IncreaseWindowMaxCount)],
        ),
        ("command tiling", vec![command(Command::ToggleTiling)]),
        (
            "command shared",
            vec![command(Command::SelectArrangement(ArrangementMode::Shared))],
        ),
        (
            "command independent",
            vec![command(Command::SelectArrangement(
                ArrangementMode::IndependentPerOutput,
            ))],
        ),
        ("command B wide", vec![on_b(Command::SelectLayout(Wide))]),
        (
            "command B ratio",
            vec![on_b(Command::SetMainPaneRatio(0.62))],
        ),
        ("command B count", vec![on_b(Command::SetMainPaneCount(2))]),
        (
            "custom",
            vec![Step::In(Input::Action("select-custom-spiral".into()))],
        ),
        (
            "custom, then tall",
            vec![
                Step::In(Input::Action("select-custom-spiral".into())),
                command(Command::SelectLayout(Tall)),
            ],
        ),
        (
            "custom, then ratio",
            vec![
                Step::In(Input::Action("select-custom-spiral".into())),
                command(Command::SetMainPaneRatio(0.62)),
            ],
        ),
        (
            "tray wide",
            vec![Step::In(Input::Tray(TrayAction::SelectLayout(Wide)))],
        ),
        ("agent wide", vec![Step::Agent(Command::SelectLayout(Wide))]),
        (
            "agent ratio",
            vec![Step::Agent(Command::SetMainPaneRatio(0.62))],
        ),
        ("prefs wide", vec![prefs(P::SelectLayout(Wide))]),
        ("prefs cycle", vec![prefs(P::CycleLayout { forward: true })]),
        ("prefs ratio", vec![prefs(P::SetMainPaneRatio(62))]),
        ("prefs count", vec![prefs(P::SetMainPaneCount(2))]),
        (
            "prefs B wide",
            vec![prefs_b(b.raw(), P::SelectLayout(Wide))],
        ),
        (
            "prefs B ratio",
            vec![prefs_b(b.raw(), P::SetMainPaneRatio(62))],
        ),
        (
            "prefs B count",
            vec![prefs_b(b.raw(), P::SetMainPaneCount(2))],
        ),
        (
            "prefs order",
            vec![prefs(P::SetLayoutCycle(vec![Wide, Tall]))],
        ),
        ("prefs limit", vec![prefs(P::SetWindowMaxCount(5))]),
        (
            "prefs shared",
            vec![prefs(P::SetArrangement(ArrangementChoice::Shared))],
        ),
        (
            "prefs independent",
            vec![prefs(P::SetArrangement(
                ArrangementChoice::IndependentPerOutput,
            ))],
        ),
        (
            "prefs areas on",
            vec![prefs(P::SetPerWorkspaceLayouts(true))],
        ),
        (
            "prefs areas off",
            vec![prefs(P::SetPerWorkspaceLayouts(false))],
        ),
        (
            "prefs area 0 wide",
            vec![prefs(P::SetWorkspaceLayout {
                workspace: area,
                layout: Wide,
            })],
        ),
        (
            "prefs area 1 wide",
            vec![prefs(P::SetWorkspaceLayout {
                workspace: 1,
                layout: Wide,
            })],
        ),
        ("prefs area B wide", vec![pick(area, Wide)]),
        ("prefs area B tall (same)", vec![pick(area, Tall)]),
        ("prefs area 1 B wide", vec![pick(1, Wide)]),
        (
            "prefs area 1 B wide twice",
            vec![pick(1, Wide), pick(1, Wide)],
        ),
        (
            "B wide, B ratio, B wide again",
            vec![
                pick(area, Wide),
                prefs_b(b.raw(), P::SetMainPaneRatio(62)),
                pick(area, Wide),
            ],
        ),
        (
            "column for A, then ratio for B",
            vec![
                command(Command::SelectLayout(Column)),
                on_b(Command::SetMainPaneRatio(0.62)),
            ],
        ),
        (
            "custom, then independent",
            vec![
                Step::In(Input::Action("select-custom-spiral".into())),
                command(Command::SelectArrangement(
                    ArrangementMode::IndependentPerOutput,
                )),
            ],
        ),
        (
            "custom, then shared",
            vec![
                Step::In(Input::Action("select-custom-spiral".into())),
                command(Command::SelectArrangement(ArrangementMode::Shared)),
            ],
        ),
        (
            "B wide, then shared",
            vec![
                pick(area, Wide),
                command(Command::SelectArrangement(ArrangementMode::Shared)),
            ],
        ),
        (
            "B wide, shared, ratio, independent",
            vec![
                pick(area, Wide),
                command(Command::SelectArrangement(ArrangementMode::Shared)),
                command(Command::SetMainPaneRatio(0.62)),
                command(Command::SelectArrangement(
                    ArrangementMode::IndependentPerOutput,
                )),
            ],
        ),
    ]
}

fn base(areas: bool, independent: bool) -> String {
    format!(
        "per-workspace-layouts: {areas}\nindependent-layouts-per-output: {independent}\n\
layouts: [tall, wide, grid, bsp, column]\nfloat-small-windows: false\n\
profiles:\n  - name: evening\n    when:\n      time: {{ days: [mon], from: \"18:00\", to: \"23:00\" }}\n    set:\n      window-margin-size: 5\n"
    )
}

#[derive(Clone, Copy, Debug)]
enum Check {
    Restart,
    Reload,
    Profile,
    Replug,
    NextArea,
    LateArea,
    OtherArrangement,
}

fn at(hour: u8) -> Fact<LocalTime> {
    Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(hour, 0).unwrap(),
    })
}

/// Runs `step`; a step the session refuses changes nothing, which the comparison covers too.
fn apply(fx: &mut Fixture, step: Step) {
    match step {
        Step::In(input) => drop(fx.handle(input)),
        Step::Agent(command) => {
            let (reply, _answer) = tokio::sync::oneshot::channel();
            let mut ops = PendingOps::default();
            ops.submit(
                &mut fx.session,
                &|_| true,
                ControlJob {
                    number: None,
                    request: Request::Agent(AgentRequest::Mutate {
                        tool: "agent",
                        command,
                    }),
                    deadline: CONFIRM_DEADLINE,
                    reply,
                },
                Instant::now(),
            );
        }
    }
    for _ in 0..2 {
        let _ = fx.handle(Input::Tick);
    }
}

fn go(app: &mut App, shared: &Shared, workspace: u32) {
    execute_confirmed(
        app,
        shared,
        Command::SelectWorkspace(WorkspaceId::new(workspace)),
    );
}

fn other_arrangement(app: &mut App) {
    let mode = match app.state().policy.arrangement {
        ArrangementMode::Shared => ArrangementMode::IndependentPerOutput,
        ArrangementMode::IndependentPerOutput => ArrangementMode::Shared,
    };
    app.handle(Input::Command(Command::SelectArrangement(mode)))
        .result
        .expect("the arrangement applies");
}

fn plug(fx: &mut Fixture, inventory: tessera_backend::Snapshot) {
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(tessera_backend::BackendEvent::OutputsChanged);
    fx.handle(Input::Tick).unwrap();
    fx.handle(Input::Tick).unwrap();
}

/// The two states that must be equal: in the session, and after the event of `check`.
fn both(fx: &mut Fixture, clock: &FakeWallClock, check: Check) -> (Vec<String>, Vec<String>) {
    match check {
        Check::Restart => {
            let now = seen(&fx.session);
            fx.write_scheduled_save();
            (now, seen(&restart(fx)))
        }
        Check::Reload => {
            let now = seen(&fx.session);
            fx.handle(Input::Reload).expect("the file reloads");
            (now, seen(&fx.session))
        }
        Check::Profile => {
            let now = seen(&fx.session);
            clock.set(at(19));
            fx.handle(Input::Tick).unwrap();
            assert!(fx.session.active_profile().is_some());
            clock.set(at(23));
            fx.handle(Input::Tick).unwrap();
            assert!(fx.session.active_profile().is_none());
            (now, seen(&fx.session))
        }
        Check::Replug => {
            let now = seen(&fx.session);
            let inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
            let mut one = inventory.clone();
            one.outputs.retain(|output| output.output != SCREEN_B);
            for window in &mut one.windows {
                window.output = Some(SCREEN_A);
            }
            plug(fx, one);
            plug(fx, inventory);
            (now, seen(&fx.session))
        }
        Check::NextArea => {
            fx.write_scheduled_save();
            let mut again = restart(fx);
            go(&mut again, &fx.shared, 1);
            let after = seen(&again);
            drop(again);
            // Back to the area the first session knows, then the same step there.
            fx.shared
                .inventory
                .lock()
                .unwrap()
                .as_mut()
                .unwrap()
                .workspace = fx.session.state().workspace;
            go(&mut fx.session, &fx.shared, 1);
            (seen(&fx.session), after)
        }
        Check::LateArea => {
            fx.write_scheduled_save();
            let desk = fx.shared.inventory.lock().unwrap().clone().unwrap();
            let mut without = desk.clone();
            without.workspaces.remove(1);
            without.workspace_names.remove(1);
            without.workspace = without.workspaces[0];
            for window in &mut without.windows {
                window.membership = without.workspace.into();
            }
            *fx.shared.inventory.lock().unwrap() = Some(without);
            let mut again = restart(fx);
            *fx.shared.inventory.lock().unwrap() = Some(desk);
            fx.push_event(tessera_backend::BackendEvent::OutputsChanged);
            for _ in 0..2 {
                again.handle(Input::Tick).result.expect("the tick runs");
            }
            assert_eq!(again.state().workspace, WorkspaceId::new(1));
            (seen(&fx.session), seen(&again))
        }
        Check::OtherArrangement => {
            fx.write_scheduled_save();
            let mut again = restart(fx);
            other_arrangement(&mut again);
            other_arrangement(&mut fx.session);
            (seen(&fx.session), seen(&again))
        }
    }
}

#[rstest]
fn every_choice_is_saved_and_loaded(
    #[values(
        Check::Restart,
        Check::Reload,
        Check::Profile,
        Check::Replug,
        Check::NextArea,
        Check::LateArea,
        Check::OtherArrangement
    )]
    check: Check,
    #[values(true, false)] areas: bool,
    #[values(true, false)] independent: bool,
    #[values(false, true)] sized: bool,
) {
    let area = u32::from(matches!(check, Check::LateArea));
    let mut faults = Vec::new();
    let mut index = 0;
    loop {
        let mut fx = fixture_with(
            &base(areas, independent),
            Some(desk(&[0, 1, 2], area, area)),
        );
        *fx.shared.apply_frames.lock().unwrap() = true;
        let clock = std::sync::Arc::new(FakeWallClock::default());
        clock.set(at(12));
        fx.session
            .install_context_profiles(Box::new(FakeContextProfiles::new(clock.clone())));
        fx.session.with_feature_access(pro());
        fx.session
            .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(SPIRAL)));
        start(&mut fx.session);
        if sized {
            fx.handle(Input::Command(Command::SetMainPaneRatio(0.7)))
                .unwrap();
        }
        let mut all = steps(output_id(&fx.session, "B"), area);
        if index == all.len() {
            break;
        }
        let (name, steps) = all.swap_remove(index);
        index += 1;
        for step in steps {
            apply(&mut fx, step);
        }
        let (now, after) = both(&mut fx, &clock, check);
        if now != after {
            faults.push(format!("{name}: {now:?}, then {after:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The file knows B, which is connected only after the start.
#[rstest]
fn a_monitor_connected_later_has_its_saved_layout(#[values(true, false)] areas: bool) {
    let saved = if areas {
        "tessera-workspace-layouts:\n  \"0\":\n    layout: tall\n    outputs:\n      B: { layout: wide, main-pane-ratio: 0.62 }\n"
    } else {
        "tessera-output-layouts:\n  A: tall\n  B: { layout: wide, main-pane-ratio: 0.62 }\n"
    };
    let mut one = snapshot();
    one.outputs.retain(|output| output.output != SCREEN_B);
    for window in &mut one.windows {
        window.output = Some(SCREEN_A);
    }
    let mut fx = fixture_with(&format!("{}{saved}", base(areas, true)), Some(one));
    *fx.shared.apply_frames.lock().unwrap() = true;
    start(&mut fx.session);
    plug(&mut fx, snapshot());
    let shown = seen(&fx.session)[3].clone();
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.55)))
        .unwrap();
    fx.write_scheduled_save();
    let after = seen(&restart(&fx))[3].clone();
    assert_eq!(
        (shown.as_str(), after.as_str()),
        ("B: wide 0.620 x1", "B: wide 0.620 x1")
    );
}

/// The undo of a change of B while the monitors share one layout is there after a restart.
#[rstest]
fn an_undo_of_a_hidden_monitor_survives_a_restart(#[values(true, false)] areas: bool) {
    let mut fx = fixture_with(&base(areas, true), Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    start(&mut fx.session);
    let b = output_id(&fx.session, "B");
    fx.handle(Input::Command(Command::OnOutput {
        output: b,
        command: Box::new(Command::SetMainPaneRatio(0.62)),
    }))
    .unwrap();
    let mut ops = PendingOps::default();
    let mut send = |fx: &mut Fixture, request| {
        let (reply, answer) = tokio::sync::oneshot::channel();
        let job = ControlJob {
            number: None,
            request,
            deadline: CONFIRM_DEADLINE,
            reply,
        };
        ops.submit(&mut fx.session, &|_| true, job, Instant::now());
        fx.handle(Input::Tick).unwrap();
        ops.evaluate(&fx.session, Instant::now());
        drop(answer);
    };
    send(
        &mut fx,
        Request::Agent(AgentRequest::Mutate {
            tool: "agent",
            command: Command::OnOutput {
                output: b,
                command: Box::new(Command::SetMainPaneRatio(0.8)),
            },
        }),
    );
    assert_eq!(seen(&fx.session)[3], "B: tall 0.800 x1");
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::Shared,
    )))
    .unwrap();
    send(
        &mut fx,
        Request::Agent(AgentRequest::RestoreLastArrangement),
    );
    fx.write_scheduled_save();
    let mut again = restart(&fx);
    other_arrangement(&mut again);
    assert_eq!(seen(&again)[3], "B: tall 0.620 x1");
}

/// The fixture desk with the workspaces `ids`, on `active`, and every window on workspace `home`.
fn desk(ids: &[u32], active: u32, home: u32) -> tessera_backend::Snapshot {
    let mut desk = snapshot();
    desk.workspaces = ids.iter().copied().map(WorkspaceId::new).collect();
    desk.workspace_names = vec![String::new(); ids.len()];
    desk.workspace = WorkspaceId::new(active);
    for window in &mut desk.windows {
        window.membership = WorkspaceId::new(home).into();
    }
    desk
}

const SAVED_AREAS: &str = "per-workspace-layouts: true\nindependent-layouts-per-output: false\nlayouts: [tall, wide, column]\nfloat-small-windows: false\ntessera-workspace-layouts:\n  \"0\": tall\n  \"1\": { layout: wide, main-pane-ratio: 0.62 }\n  \"2\": { layout: column, main-pane-ratio: 0.7 }\n";

fn shown(app: &App) -> (LayoutId, f64) {
    let entry = app.state().effective(None);
    (entry.layout(), entry.options.main_pane_ratio)
}

fn opened(yaml: &str, first: tessera_backend::Snapshot) -> Fixture {
    let mut fx = fixture_with(yaml, Some(first));
    *fx.shared.apply_frames.lock().unwrap() = true;
    start(&mut fx.session);
    fx
}

#[test]
fn a_workspace_that_appears_later_has_its_saved_layout() {
    let mut fx = opened(SAVED_AREAS, desk(&[0], 0, 0));
    plug(&mut fx, desk(&[0, 1], 0, 0));
    plug(&mut fx, desk(&[0, 1], 1, 1));
    assert_eq!(shown(&fx.session), (Wide, 0.62));
    fx.write_scheduled_save();
    let again = restart(&fx);
    assert_eq!(shown(&again), (Wide, 0.62), "restart");
}

#[test]
fn a_workspace_that_returns_keeps_what_the_session_changed() {
    let mut fx = opened(SAVED_AREAS, desk(&[0, 1, 2], 2, 2));
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.55)))
        .unwrap();
    plug(&mut fx, desk(&[0, 1], 0, 0));
    plug(&mut fx, desk(&[0, 1, 2], 2, 2));
    assert_eq!(shown(&fx.session), (Column, 0.55));
}

#[test]
fn a_desktop_that_does_not_count_from_zero_has_its_saved_layout() {
    let fx = opened(SAVED_AREAS, desk(&[1], 1, 1));
    assert_eq!(shown(&fx.session), (Wide, 0.62), "one desktop");
    let fx = opened(SAVED_AREAS, desk(&[1, 2], 2, 2));
    assert_eq!(shown(&fx.session), (Column, 0.7), "two desktops");
    // The first desktop is closed: the other one keeps its id.
    let mut fx = opened(SAVED_AREAS, desk(&[2], 2, 2));
    let rows = tessera_app::wiring::preferences_model(&fx.session).workspace_layout_rows;
    let rows: Vec<_> = rows
        .iter()
        .map(|row| (row.workspace, row.name.as_str()))
        .collect();
    assert_eq!(rows, [(2, "Workspace 1")]);
    fx.handle(Input::Preferences(P::SetWorkspaceLayout {
        workspace: 2,
        layout: Tall,
    }))
    .unwrap();
    assert_eq!(shown(&fx.session).0, Tall, "picked in the settings");
}

/// `desk` with an identity for each workspace.
fn keyed(mut desk: tessera_backend::Snapshot, keys: &[&str]) -> tessera_backend::Snapshot {
    desk.workspace_keys = keys.iter().map(ToString::to_string).collect();
    desk
}

/// The desktop gives the number of a removed workspace to the next one.
#[test]
fn a_workspace_whose_number_moves_takes_its_layout_along() {
    let mut fx = opened(SAVED_AREAS, keyed(desk(&[0, 1, 2], 0, 0), &["a", "b", "c"]));
    plug(&mut fx, keyed(desk(&[0, 1], 1, 1), &["a", "c"]));
    assert_eq!(shown(&fx.session), (Column, 0.7));
    fx.write_scheduled_save();
    assert_eq!(shown(&restart(&fx)), (Column, 0.7), "restart");
    plug(&mut fx, keyed(desk(&[0, 1, 2], 2, 2), &["a", "c", "d"]));
    fx.handle(Input::Command(Command::SelectLayout(Tall)))
        .unwrap();
    plug(&mut fx, keyed(desk(&[0, 1, 2], 1, 1), &["a", "c", "d"]));
    assert_eq!(
        shown(&fx.session),
        (Column, 0.7),
        "the new workspace is another one"
    );
}

/// The active workspace is removed, and the next one is active under the same number.
#[test]
fn the_workspace_after_a_removed_active_one_shows_its_own_layout() {
    let mut fx = opened(SAVED_AREAS, keyed(desk(&[0, 1, 2], 1, 1), &["a", "b", "c"]));
    assert_eq!(shown(&fx.session), (Wide, 0.62));
    plug(&mut fx, keyed(desk(&[0, 1], 1, 1), &["a", "c"]));
    assert_eq!(shown(&fx.session), (Column, 0.7));
    let inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    assert_eq!(inventory.windows[0].frame.width(), 700, "the window moved");
}

/// A workspace put before the others takes no layout with it.
#[test]
fn a_workspace_inserted_before_the_last_moves_the_last_one() {
    let mut fx = opened(SAVED_AREAS, keyed(desk(&[0, 1], 1, 1), &["a", "b"]));
    plug(&mut fx, keyed(desk(&[0, 1, 2], 2, 2), &["a", "new", "b"]));
    assert_eq!(shown(&fx.session), (Wide, 0.62));
}

/// The fixture desk with three workspaces, on `active`. The windows of B are on the active
/// workspace when it shows the same ones on each.
fn beside_b(fx: &Fixture, active: u32, spans: bool) -> tessera_backend::Snapshot {
    let mut desk = snapshot();
    desk.workspaces = [0, 1, 2].map(WorkspaceId::new).to_vec();
    desk.workspace_names = vec![String::new(); 3];
    desk.workspace = WorkspaceId::new(active);
    let mut spanning = fx.shared.spanning.lock().unwrap();
    spanning.clear();
    if spans {
        spanning.insert(SCREEN_B);
        for window in &mut desk.windows {
            if window.output == Some(SCREEN_B) {
                window.membership = desk.workspace.into();
            }
        }
    }
    desk
}

/// B shows the same windows on every workspace while it is not the primary monitor. Nothing that
/// was chosen for it before is lost, in the session or in the file.
#[rstest]
fn a_monitor_that_loses_its_workspaces_for_a_while_keeps_every_choice(
    #[values(true, false)] areas: bool,
    #[values(true, false)] independent: bool,
) {
    let mut fx = fixture_with(&base(areas, independent), Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    let desk = beside_b(&fx, 0, false);
    *fx.shared.inventory.lock().unwrap() = Some(desk);
    start(&mut fx.session);
    let b = output_id(&fx.session, "B");
    let on_b = |command| {
        Input::Command(Command::OnOutput {
            output: b,
            command: Box::new(command),
        })
    };
    let at = |fx: &mut Fixture, workspace, spans| {
        let desk = beside_b(fx, workspace, spans);
        plug(fx, desk);
        seen(&fx.session)[3].clone()
    };
    for (workspace, layout, ratio) in [(0, Tall, 0.6), (1, Wide, 0.62), (2, Column, 0.7)] {
        at(&mut fx, workspace, false);
        fx.handle(on_b(Command::SelectLayout(layout))).unwrap();
        fx.handle(on_b(Command::SetMainPaneRatio(ratio))).unwrap();
    }
    let all = |fx: &mut Fixture| [0, 1, 2].map(|workspace| at(fx, workspace, false));
    let before = all(&mut fx);
    fx.write_scheduled_save();
    let file = std::fs::read_to_string(&fx.config).unwrap();

    let docked = [0, 1, 2].map(|workspace| at(&mut fx, workspace, true));
    if independent {
        assert_eq!(
            docked,
            [0; 3].map(|_| before[0].clone()),
            "a switch changed B"
        );
    }
    fx.write_scheduled_save();
    assert_eq!(std::fs::read_to_string(&fx.config).unwrap(), file);
    fx.session = restart(&fx);
    assert_eq!(seen(&fx.session)[3], docked[2], "a restart while docked");
    assert_eq!(all(&mut fx), before);

    // A choice made meanwhile survives a restart, and changes no other workspace.
    at(&mut fx, 2, true);
    fx.handle(on_b(Command::SetMainPaneRatio(0.45))).unwrap();
    fx.write_scheduled_save();
    let chosen = seen(&fx.session)[3].clone();
    fx.session = restart(&fx);
    assert_eq!(seen(&fx.session)[3], chosen);
    let after = all(&mut fx);
    if areas && independent {
        assert_eq!(after[1..], before[1..]);

        // A pick in the settings for the active workspace is for what B shows.
        at(&mut fx, 2, true);
        apply(&mut fx, pick(2, Wide));
        fx.write_scheduled_save();
        let picked = seen(&fx.session)[3].clone();
        assert!(picked.starts_with("B: wide"), "{picked}");
        fx.session = restart(&fx);
        assert_eq!(seen(&fx.session)[3], picked);
        assert_eq!(all(&mut fx)[1..], before[1..]);
    }
}

/// The session on workspace `active`, where B shows the same windows on every one if it `spans`.
fn started(config: &str, active: u32, spans: bool) -> Fixture {
    let mut fx = fixture_with(config, Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    let desk = beside_b(&fx, active, spans);
    *fx.shared.inventory.lock().unwrap() = Some(desk);
    start(&mut fx.session);
    fx
}

/// B shows the first workspace, so it starts with the layout of that one.
#[rstest]
fn a_monitor_without_workspaces_starts_its_own_layout_from_the_first_one(
    #[values(true, false)] spans: bool,
) {
    let mut fx = started(&base(true, false), 0, false);
    for (workspace, layout) in [(0, Wide), (2, Column)] {
        apply(&mut fx, prefs(P::SetWorkspaceLayout { workspace, layout }));
    }
    let desk = beside_b(&fx, 2, spans);
    plug(&mut fx, desk);
    let own = P::SetArrangement(ArrangementChoice::IndependentPerOutput);
    apply(&mut fx, prefs(own));
    let desk = beside_b(&fx, 0, false);
    plug(&mut fx, desk);
    let shown = seen(&fx.session)[3].clone();
    assert!(shown.starts_with("B: wide"), "{shown}");
}

#[rstest]
fn one_layout_for_every_workspace_keeps_the_main_pane_of_a_monitor_without_them(
    #[values(true, false)] spans: bool,
) {
    let mut fx = started(&base(true, true), 2, spans);
    let b = output_id(&fx.session, "B");
    for command in [
        Command::SelectLayout(Column),
        Command::SetMainPaneRatio(0.7),
    ] {
        fx.handle(Input::Command(Command::OnOutput {
            output: b,
            command: Box::new(command),
        }))
        .unwrap();
    }
    fx.write_scheduled_save();
    apply(&mut fx, prefs(P::SetPerWorkspaceLayouts(false)));
    fx.write_scheduled_save();
    let before = seen(&fx.session);
    assert!(before[3].starts_with("B: column 0.700"), "{before:?}");
    assert_eq!(seen(&restart(&fx)), before);
}

/// A layout for the active workspace is not for B, which shows the first one: its script stays.
#[test]
fn a_monitor_without_workspaces_keeps_its_script_when_another_workspace_gets_a_layout() {
    let mut fx = fixture_with(&base(true, true), Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    let mut desk = beside_b(&fx, 2, true);
    desk.active_window = Some(tessera_backend::WindowId::new(3));
    *fx.shared.inventory.lock().unwrap() = Some(desk);
    fx.session.with_feature_access(pro());
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(SPIRAL)));
    start(&mut fx.session);
    let script = Input::Action("select-custom-spiral".into());
    apply(&mut fx, Step::In(script));
    let on_b = |app: &App| seen(app).into_iter().find(|line| line.starts_with("B: "));
    let before = on_b(&fx.session);
    assert!(
        before.as_ref().unwrap().starts_with("B: spiral"),
        "{before:?}"
    );
    let layout = P::SetWorkspaceLayout {
        workspace: 2,
        layout: Wide,
    };
    apply(&mut fx, prefs(layout));
    assert_eq!(on_b(&fx.session), before);
    fx.write_scheduled_save();
    assert_eq!(on_b(&restart(&fx)), before, "after a restart");
}

/// B without workspaces, on `active`, with the workspaces `keys`.
fn docked(fx: &Fixture, active: u32, keys: &[&str]) -> tessera_backend::Snapshot {
    let mut desk = beside_b(fx, active, true);
    desk.workspaces.truncate(keys.len());
    desk.workspace_names.truncate(keys.len());
    keyed(desk, keys)
}

/// What B shows on the first workspace of [`own_layouts`].
const FIRST_OF_B: &str = "B: column 0.700 x1";

/// B has a layout of its own on the first workspace and another one on the second.
fn own_layouts() -> Fixture {
    let mut fx = started(&base(true, true), 0, false);
    for (workspace, layout, ratio) in [(0, Column, 0.7), (1, Wide, 0.62)] {
        let desk = beside_b(&fx, workspace, false);
        plug(&mut fx, desk);
        let output = output_id(&fx.session, "B");
        for command in [
            Command::SelectLayout(layout),
            Command::SetMainPaneRatio(ratio),
        ] {
            let command = Box::new(command);
            fx.handle(Input::Command(Command::OnOutput { output, command }))
                .unwrap();
        }
    }
    let desk = docked(&fx, 1, &["a", "b", "c"]);
    plug(&mut fx, desk);
    assert_eq!(seen(&fx.session)[3], FIRST_OF_B);
    fx
}

/// The desktop removes the first workspace once it is empty. B shows the same windows before and
/// after, so it keeps its layout, although the workspace that is the first one now has another.
fn first_workspace_goes(mut fx: Fixture) {
    let desk = docked(&fx, 0, &["b", "c"]);
    plug(&mut fx, desk);
    assert_eq!(seen(&fx.session)[3], FIRST_OF_B);
    fx.write_scheduled_save();
    assert_eq!(seen(&restart(&fx))[3], FIRST_OF_B, "after a restart");
}

#[test]
fn a_monitor_without_workspaces_keeps_its_own_layout_when_the_first_one_goes() {
    first_workspace_goes(own_layouts());
}

#[test]
fn a_monitor_without_workspaces_keeps_the_shared_layout_when_the_first_one_goes() {
    let saved = "tessera-workspace-layouts:
  \"0\": { layout: column, main-pane-ratio: 0.7 }
  \"1\": { layout: wide, main-pane-ratio: 0.62 }\n";
    let mut fx = started(&(base(true, true) + saved), 1, true);
    let desk = docked(&fx, 1, &["a", "b", "c"]);
    plug(&mut fx, desk);
    first_workspace_goes(fx);
}

/// The desktop with the workspaces `keys` while B is unplugged.
fn plug_without_b(fx: &mut Fixture, active: u32, keys: &[&str]) {
    let mut desk = docked(fx, active, keys);
    desk.outputs.retain(|output| output.output != SCREEN_B);
    for window in &mut desk.windows {
        window.output = Some(SCREEN_A);
    }
    fx.shared.spanning.lock().unwrap().clear();
    plug(fx, desk);
}

/// B is unplugged while the first workspace goes, and comes back without workspaces.
#[rstest]
fn an_unplugged_monitor_without_workspaces_keeps_its_layout_when_the_first_one_goes(
    #[values(false, true)] restarted: bool,
) {
    let mut fx = own_layouts();
    for (active, keys) in [(1, &["a", "b", "c"][..]), (0, &["b", "c"])] {
        plug_without_b(&mut fx, active, keys);
    }
    if restarted {
        fx.write_scheduled_save();
        fx.session = restart(&fx);
    }
    let desk = docked(&fx, 0, &["b", "c"]);
    plug(&mut fx, desk);
    assert_eq!(seen(&fx.session)[3], FIRST_OF_B);
}

/// While the monitors share one layout, only the file knows the one of B.
#[test]
fn the_file_keeps_the_layout_of_a_monitor_without_workspaces_when_the_first_one_goes() {
    let mut fx = own_layouts();
    other_arrangement(&mut fx.session);
    fx.write_scheduled_save();
    fx.session = restart(&fx);
    let desk = docked(&fx, 0, &["b", "c"]);
    plug(&mut fx, desk);
    fx.write_scheduled_save();
    fx.session = restart(&fx);
    other_arrangement(&mut fx.session);
    assert_eq!(seen(&fx.session)[3], FIRST_OF_B);
}

/// The file holds a layout for the first workspace alone, and the desktop removes that workspace
/// in the same moment in which it shows the next one.
#[rstest]
#[case::one_layout_for_all_monitors(false)]
#[case::a_layout_for_each_monitor_while_b_is_unplugged(true)]
fn a_monitor_without_workspaces_keeps_its_layout_when_the_next_workspace_has_none_stored(
    #[case] unplugged: bool,
) {
    let saved = "tessera-workspace-layouts:
  \"0\": { layout: tall, outputs: { B: { layout: column, main-pane-ratio: 0.7 } } }\n";
    let mut fx = started(&(base(true, unplugged) + saved), 0, true);
    let desk = docked(&fx, 0, &["a", "b", "c"]);
    plug(&mut fx, desk);
    if unplugged {
        plug_without_b(&mut fx, 0, &["b", "c"]);
    } else {
        let desk = docked(&fx, 0, &["b", "c"]);
        plug(&mut fx, desk);
    }
    fx.write_scheduled_save();
    fx.session = restart(&fx);
    if unplugged {
        let desk = docked(&fx, 0, &["b", "c"]);
        plug(&mut fx, desk);
    } else {
        other_arrangement(&mut fx.session);
    }
    assert_eq!(seen(&fx.session)[3], FIRST_OF_B);
}

#[test]
fn an_unplugged_monitor_without_workspaces_keeps_its_layout_when_a_workspace_comes_first() {
    let mut fx = own_layouts();
    plug_without_b(&mut fx, 1, &["a", "b", "c"]);
    plug_without_b(&mut fx, 1, &["new", "a", "b"]);
    fx.write_scheduled_save();
    fx.session = restart(&fx);
    let desk = docked(&fx, 1, &["new", "a", "b"]);
    plug(&mut fx, desk);
    assert_eq!(seen(&fx.session)[3], FIRST_OF_B);
}

/// The session starts while B is unplugged, so it has never seen whether B has workspaces. The
/// first workspace goes, and B comes back.
#[rstest]
#[case::without_workspaces(true, FIRST_OF_B)]
#[case::with_workspaces(false, "B: wide 0.620 x1")]
fn a_monitor_unplugged_since_before_the_start_has_its_layout_when_the_first_workspace_goes(
    #[case] spans: bool,
    #[case] expected: &str,
) {
    let mut fx = own_layouts();
    let with_b = |fx: &Fixture, active, keys: &[&str]| {
        let mut desk = docked(fx, active, keys);
        if !spans {
            desk.windows = beside_b(fx, active, false).windows;
        }
        desk
    };
    let desk = with_b(&fx, 1, &["a", "b", "c"]);
    plug(&mut fx, desk);
    plug_without_b(&mut fx, 1, &["a", "b", "c"]);
    fx.write_scheduled_save();
    fx.session = restart(&fx);
    plug_without_b(&mut fx, 0, &["b", "c"]);
    fx.write_scheduled_save();
    fx.session = restart(&fx);
    let desk = with_b(&fx, 0, &["b", "c"]);
    plug(&mut fx, desk);
    assert_eq!(seen(&fx.session)[3], expected);
}

/// A session on a system that names its desktops, started on `first`.
fn opened_by_name(yaml: &str, first: tessera_backend::Snapshot) -> Fixture {
    let mut fx = fixture_with(yaml, Some(first));
    *fx.shared.apply_frames.lock().unwrap() = true;
    *fx.shared.names_workspaces.lock().unwrap() = true;
    fx.session = restart(&fx);
    fx
}

fn restored(fx: &Fixture) -> (Vec<(String, u32)>, u32) {
    let restored = fx.shared.restored_workspaces.lock().unwrap();
    let (known, next) = restored.clone().expect("the session restored the numbers");
    let known = known.into_iter().map(|(key, id)| (key, id.raw()));
    (known.collect(), next.raw())
}

/// The file names the desktops, so a restart on another one gives each its own layout.
#[test]
fn a_named_desktop_has_its_layout_after_a_restart_on_another_one() {
    let mut fx = opened_by_name("", keyed(desk(&[1], 1, 1), &["a"]));
    assert_eq!(restored(&fx), (vec![], 1));
    plug(&mut fx, keyed(desk(&[1, 2], 2, 2), &["a", "b"]));
    fx.handle(Input::Command(Command::SelectLayout(Wide)))
        .unwrap();
    fx.write_scheduled_save();
    let (saved, _) = tessera_config::load_config(&fx.config).unwrap();
    let stored: Vec<_> = saved.workspace_layouts().into_keys().collect();
    assert_eq!(stored, [1, 2], "only desktops that exist");
    let again = restart(&fx);
    assert_eq!(restored(&fx), (vec![("a".into(), 1), ("b".into(), 2)], 3));
    assert_eq!(shown(&again).0, Wide);
    // The other desktop has no window at this start, which is no fault of the file.
    *fx.shared.inventory.lock().unwrap() = Some(keyed(desk(&[1], 1, 1), &["a"]));
    let debug = tessera_app::wiring::preferences_model(&restart(&fx)).debug;
    let warnings = debug.diagnostic_summary.unwrap().workspace_layout_warnings;
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// The new session counts from the start again, so it needs the numbers as well.
#[test]
fn a_named_desktop_keeps_its_number_when_the_backend_is_opened_again() {
    let mut fx = opened_by_name("", keyed(desk(&[1, 2], 2, 2), &["a", "b"]));
    *fx.shared.restored_workspaces.lock().unwrap() = None;
    fx.push_event(tessera_backend::BackendEvent::SessionInvalidated {
        epoch: tessera_core::SessionEpoch::initial(),
        reason: tessera_backend::SessionInvalidation::PermissionGranted,
    });
    fx.handle(Input::Tick).unwrap();
    assert_eq!(restored(&fx), (vec![("a".into(), 1), ("b".into(), 2)], 3));
}

/// One old entry and one desktop belong together; the entry is moved, not copied.
#[rstest]
#[case::alone("")]
#[case::beside_the_layout_from_before_the_first_inventory("  \"0\": tall\n")]
fn the_only_entry_of_an_old_file_goes_to_the_only_desktop(#[case] no_desktop: &str) {
    let old = format!(
        "tessera-workspace-layouts:\n{no_desktop}  \"1\": {{ layout: wide, main-pane-ratio: 0.62 }}\n"
    );
    let mut fx = opened_by_name(&old, keyed(desk(&[2], 2, 2), &["a"]));
    assert_eq!(restored(&fx), (vec![], 2));
    assert_eq!(shown(&fx.session), (Wide, 0.62));
    fx.write_scheduled_save();
    assert_eq!(shown(&restart(&fx)), (Wide, 0.62), "restart");
    assert_eq!(restored(&fx), (vec![("a".into(), 2)], 3));
}

/// Nothing says which desktop an old entry belongs to: no desktop takes it, and it stays.
#[rstest]
#[case::two_entries(SAVED_AREAS, &[3], &["a"])]
#[case::two_desktops("layouts: [tall, wide]\ntessera-workspace-layouts:\n  \"1\": wide\n", &[2, 3], &["a", "b"])]
fn an_old_entry_of_an_unknown_desktop_stays_in_the_file(
    #[case] yaml: &str,
    #[case] ids: &[u32],
    #[case] keys: &[&str],
) {
    let mut fx = opened_by_name(yaml, keyed(desk(ids, ids[0], ids[0]), keys));
    assert_eq!(restored(&fx).1, ids[0]);
    assert_eq!(shown(&fx.session).0, Tall);
    fx.write_scheduled_save();
    let (saved, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(saved.workspace_layouts().get(&1), Some(&Wide));
}

/// B is unplugged on one workspace and returns on another one: each workspace keeps the main area
/// it had, in the session and after a restart.
#[rstest]
fn a_monitor_that_returns_on_another_workspace_keeps_the_main_area_of_each(
    #[values(true, false)] independent: bool,
    #[values(true, false)] restarts: bool,
    #[values(true, false)] windows_return: bool,
) {
    let config = format!(
        "{}return-windows-with-monitor: {windows_return}\n",
        base(true, independent)
    );
    let mut fx = started(&config, 0, false);
    for (workspace, layout, ratio) in [(0, Column, 0.7), (1, Wide, 0.62)] {
        let desk = beside_b(&fx, workspace, false);
        plug(&mut fx, desk);
        for name in ["A", "B"] {
            let output = output_id(&fx.session, name);
            for command in [
                Command::SelectLayout(layout),
                Command::SetMainPaneRatio(ratio),
            ] {
                let command = Box::new(command);
                fx.handle(Input::Command(Command::OnOutput { output, command }))
                    .unwrap();
            }
        }
    }
    let mut clock = fx.manual_clock();
    let on = |fx: &mut Fixture, clock: &ManualClock, active, with_b: bool| -> Vec<String> {
        let mut desk = beside_b(fx, active, false);
        if !with_b {
            desk.outputs.retain(|output| output.output != SCREEN_B);
            for window in &mut desk.windows {
                window.output = Some(SCREEN_A);
            }
        }
        plug(fx, desk);
        // The return waits until the monitors are quiet.
        for _ in 0..6 {
            clock.advance(std::time::Duration::from_secs(1));
            fx.handle(Input::Tick).unwrap();
        }
        let lines = seen(&fx.session).into_iter();
        lines.filter(|line| !line.contains("frames")).collect()
    };
    let before = [on(&mut fx, &clock, 1, true), on(&mut fx, &clock, 0, true)];
    on(&mut fx, &clock, 0, false);
    on(&mut fx, &clock, 1, false);
    if restarts {
        fx.write_scheduled_save();
        fx.session = restart(&fx);
        clock = fx.manual_clock();
    }
    let after = [on(&mut fx, &clock, 1, true), on(&mut fx, &clock, 0, true)];
    assert_eq!(after, before);
}

fn without_b(mut desk: tessera_backend::Snapshot) -> tessera_backend::Snapshot {
    desk.outputs.retain(|output| output.output != SCREEN_B);
    for window in &mut desk.windows {
        window.output = Some(SCREEN_A);
    }
    desk
}

/// The sizes of the user, which the layout of a profile can cover.
fn ratios(fx: &Fixture) -> [Option<f64>; 2] {
    [0, 1].map(|workspace| {
        let layouts = fx.session.state().layouts().iter();
        let own = layouts.filter(|(slot, _)| {
            slot.workspace == Some(WorkspaceId::new(workspace)) && slot.output.is_none()
        });
        own.map(|(_, entry)| entry.user().options.main_pane_ratio)
            .next()
    })
}

fn monitor_set(fx: &mut Fixture, clock: &ManualClock, active: u32, dock: bool) {
    let desk = beside_b(fx, active, false);
    plug(fx, if dock { desk } else { without_b(desk) });
    for _ in 0..6 {
        clock.advance(std::time::Duration::from_secs(1));
        fx.handle(Input::Tick).unwrap();
    }
}

#[rstest]
fn each_monitor_set_restores_both_workspace_ratios(
    #[values(0, 1)] leave: u32,
    #[values(0, 1)] return_on: u32,
    #[values(false, true)] restart_away: bool,
) {
    let mut fx = started(&base(true, false), 0, false);
    let mut clock = fx.manual_clock();
    let dock = [0.7, 0.55];
    let laptop = [0.48, 0.62];
    for (connected, sizes, active) in [(true, dock, leave), (false, laptop, return_on)] {
        for workspace in [0, 1] {
            monitor_set(&mut fx, &clock, workspace, connected);
            let ratio = sizes[workspace as usize];
            fx.handle(Input::Command(Command::SetMainPaneRatio(ratio)))
                .unwrap();
        }
        monitor_set(&mut fx, &clock, active, connected);
        assert_eq!(ratios(&fx), sizes.map(Some));
    }
    if restart_away {
        fx.write_scheduled_save();
        fx.session = restart(&fx);
        clock = fx.manual_clock();
    }
    monitor_set(&mut fx, &clock, return_on, true);
    assert_eq!(ratios(&fx), dock.map(Some));
    monitor_set(&mut fx, &clock, leave, false);
    assert_eq!(ratios(&fx), laptop.map(Some));
}

fn laptop_with_dock_settings(extra: &str) -> Fixture {
    laptop_with_arrangement(extra, false)
}

fn laptop_with_arrangement(extra: &str, independent: bool) -> Fixture {
    let outputs = if independent {
        "tessera-output-layouts:\n  port-a: { layout: tall, main-pane-ratio: 0.58 }\n  port-b: { layout: column, main-pane-ratio: 0.63 }\n"
    } else {
        ""
    };
    let config = format!(
        r#"{}{outputs}active-layout: wide
window-margin-size: 8
tessera-workspace-layouts:
  "0": {{ layout: column, main-pane-ratio: 0.48 }}
  "1": {{ layout: wide, main-pane-ratio: 0.62 }}
topology-profiles:
  A+B: {{ gap: 12, main-pane-ratio: 0.7{extra} }}
"#,
        base(true, independent).replace(
            "window-margin-size: 5",
            "window-margin-size: 5\n      layouts: [grid]"
        )
    );
    let fx = fixture_with(&config, Some(without_b(snapshot())));
    let alone = without_b(beside_b(&fx, 1, false));
    *fx.shared.inventory.lock().unwrap() = Some(alone);
    fx
}

fn check_workspace_ratios(fx: &Fixture, expected: [f64; 2]) {
    assert_eq!(ratios(fx), expected.map(Some));
    let (file, _) = tessera_config::load_config(&fx.config).unwrap();
    let entries = file.workspace_layout_entries();
    assert_eq!(
        [0, 1].map(|id| entries[&id].main_pane_ratio),
        expected.map(Some)
    );
}

#[rstest]
fn workspace_ratios_survive_a_restart_at_the_dock(#[values(false, true)] profile: bool) {
    let mut fx = laptop_with_dock_settings(r#", workspace: 0, workspace-ratios: { "1": 0.55 }"#);
    let wall = std::sync::Arc::new(FakeWallClock::default());
    if profile {
        wall.set(at(19));
        fx.session
            .install_context_profiles(Box::new(FakeContextProfiles::new(wall.clone())));
        fx.session.with_feature_access(pro());
    }
    start(&mut fx.session);
    let laptop = [0.48, 0.62];
    let dock = [0.7, 0.55];
    check_workspace_ratios(&fx, laptop);
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, true);
    assert_eq!(fx.session.active_profile().is_some(), profile);
    check_workspace_ratios(&fx, dock);

    fx.session = restart(&fx);
    check_workspace_ratios(&fx, dock);
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, false);
    check_workspace_ratios(&fx, laptop);
    monitor_set(&mut fx, &clock, 1, true);
    check_workspace_ratios(&fx, dock);
}

#[rstest]
fn dock_gap_survives_restart(#[values(false, true)] profile: bool) {
    let mut fx = laptop_with_dock_settings("");
    let wall = std::sync::Arc::new(FakeWallClock::default());
    if profile {
        wall.set(at(19));
        fx.session
            .install_context_profiles(Box::new(FakeContextProfiles::new(wall.clone())));
        fx.session.with_feature_access(pro());
    }
    start(&mut fx.session);
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, true);
    assert_eq!(
        fx.session.config().window_margin_size,
        if profile { 5 } else { 12 }
    );
    let (file, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(file.window_margin_size, 12);
    fx.session = restart(&fx);
    assert_eq!(fx.session.config().window_margin_size, 12);
}

#[rstest]
fn dock_memory_survives_restart(#[values(false, true)] independent: bool) {
    let mut fx = laptop_with_arrangement(", layout-memory: global", independent);
    start(&mut fx.session);
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, true);
    let check_global = |fx: &Fixture| {
        let state = fx.session.state();
        assert_eq!(state.policy.layout_memory, LayoutMemory::Global);
        let (file, _) = tessera_config::load_config(&fx.config).unwrap();
        assert_eq!(file.active_layout(), Some(Wide));
        if independent {
            let entries = file.output_layout_entries();
            for (name, key, layout, ratio) in
                [("A", "port-a", Tall, 0.58), ("B", "port-b", Column, 0.63)]
            {
                let shown = state.effective(Some(output_id(&fx.session, name)));
                assert_eq!(shown.layout(), layout);
                assert_eq!(shown.options.main_pane_ratio, ratio);
                assert_eq!(entries[key].layout, layout);
                assert_eq!(entries[key].main_pane_ratio, Some(ratio));
            }
            return;
        }
        assert_eq!(state.effective(None).layout(), Wide);
        assert_eq!(state.effective(None).options.main_pane_ratio, 0.7);
        let shared = file.every_output_entry().unwrap();
        assert_eq!(shared.layout, Wide);
        assert_eq!(shared.main_pane_ratio, Some(0.7));
    };
    check_global(&fx);
    fx.session = restart(&fx);
    check_global(&fx);
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, false);
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::PerWorkspace
    );
    check_workspace_ratios(&fx, [0.48, 0.62]);
    fx.session = restart(&fx);
    check_workspace_ratios(&fx, [0.48, 0.62]);
}

#[test]
fn dock_scope_survives_restart() {
    let mut fx = laptop_with_dock_settings("");
    start(&mut fx.session);
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, true);
    let scope = |fx: &Fixture| TilingScope::Output(output_id(&fx.session, "B"));
    let selected = scope(&fx);
    fx.handle(Input::Command(Command::SelectScope(selected)))
        .unwrap();
    monitor_set(&mut fx, &clock, 1, false);
    assert_eq!(fx.session.state().policy.scope, TilingScope::AllOutputs);
    monitor_set(&mut fx, &clock, 1, true);
    assert_eq!(fx.session.state().policy.scope, scope(&fx));
    fx.session = restart(&fx);
    assert_eq!(fx.session.state().policy.scope, scope(&fx));
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, false);
    assert_eq!(fx.session.state().policy.scope, TilingScope::AllOutputs);
    monitor_set(&mut fx, &clock, 1, true);
    assert_eq!(fx.session.state().policy.scope, scope(&fx));

    fx.handle(Input::Command(Command::SelectScope(
        TilingScope::AllOutputs,
    )))
    .unwrap();
    clock.advance(std::time::Duration::from_secs(1));
    fx.handle(Input::Tick).unwrap();
    fx.session = restart(&fx);
    assert_eq!(fx.session.state().policy.scope, TilingScope::AllOutputs);
}

#[test]
fn dock_save_keeps_the_user_ratio_under_a_monitor_profile() {
    let config = format!(
        r#"{}tessera-workspace-layouts:
  "1": {{ layout: wide, outputs: {{ port-a: {{ layout: column, main-pane-ratio: 0.64 }} }} }}
topology-profiles:
  A+B: {{ gap: 12, workspace: 1, main-pane-ratio: 0.7 }}
"#,
        base(true, true).replace("window-margin-size: 5", "output-layouts: { A: wide }")
    );
    let mut fx = fixture_with(&config, Some(without_b(snapshot())));
    let alone = without_b(beside_b(&fx, 1, false));
    *fx.shared.inventory.lock().unwrap() = Some(alone);
    let wall = std::sync::Arc::new(FakeWallClock::default());
    wall.set(at(12));
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(wall.clone())));
    fx.session.with_feature_access(pro());
    start(&mut fx.session);
    wall.set(at(19));
    fx.handle(Input::Tick).unwrap();
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, true);
    let output = output_id(&fx.session, "A");
    let shown = fx.session.state().effective(Some(output));
    assert!(shown.shows_profile_layout());
    assert_eq!(shown.options.main_pane_ratio, 0.5);
    let (file, _) = tessera_config::load_config(&fx.config).unwrap();
    let entries = file.workspace_output_layout_entries(1);
    assert_eq!(entries["port-a"].layout, Column);
    assert_eq!(entries["port-a"].main_pane_ratio, Some(0.64));
    fx.session = restart(&fx);
    let output = output_id(&fx.session, "A");
    assert_eq!(
        fx.session
            .state()
            .effective(Some(output))
            .options
            .main_pane_ratio,
        0.64
    );
}

#[rstest]
#[case::one_size("", 0.62)]
#[case::two_sizes(r#", workspace-ratios: { "1": 0.55 }"#, 0.55)]
#[case::mixed(
    r#", workspace-ratios: { "0": 0.42, "1": 2, bad: 0.65, "2": wrong, "99": 0.6 }"#,
    tessera_core::commands::MAX_MAIN_RATIO
)]
fn monitor_keys_keep_the_workspace_ratios(#[case] extra: &str, #[case] second: f64) {
    let config = format!(
        r#"{}tessera-workspace-layouts:
  "0": {{ layout: column, main-pane-ratio: 0.48 }}
  "1": {{ layout: wide, main-pane-ratio: 0.62 }}
topology-profiles:
  A+B: {{ gap: 12, workspace: 0, main-pane-ratio: 0.7{extra} }}
"#,
        base(true, false)
    );
    let mut fx = fixture_with(&config, Some(without_b(snapshot())));
    let alone = without_b(beside_b(&fx, 1, false));
    *fx.shared.inventory.lock().unwrap() = Some(alone);
    start(&mut fx.session);
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, true);
    assert_eq!(ratios(&fx), [Some(0.7), Some(second)]);
    assert!(
        !fx.session
            .state()
            .layouts()
            .keys()
            .any(|slot| slot.workspace == Some(WorkspaceId::new(99)))
    );
    fx.write_scheduled_save();
    let (file, _) = tessera_config::load_config(&fx.config).unwrap();
    let Some(RawValue::Mapping(profiles)) = file.extra.get("topology-profiles") else {
        panic!("{:?}", file.extra);
    };
    for key in ["A+B", "port-a+port-b"] {
        let RawValue::Mapping(record) = &profiles[key] else {
            panic!("{profiles:?}")
        };
        assert_eq!(record["main-pane-ratio"], RawValue::Float(0.7));
        let expected = match extra {
            "" => None,
            _ => {
                let mut entries =
                    std::collections::BTreeMap::from([("1".to_owned(), RawValue::Float(second))]);
                if extra.contains("99") {
                    entries.insert("99".to_owned(), RawValue::Float(0.6));
                }
                Some(RawValue::Mapping(entries))
            }
        };
        assert_eq!(record.get("workspace-ratios"), expected.as_ref());
    }
}

/// A version that did not save the workspace of a main area left its size in the file. The only
/// workspace that has this size, or else the active one, owns it from then on, and no other one
/// gets it.
#[rstest]
#[case::of_the_workspace_that_has_it(0.7, [0.7, 0.62], 0)]
#[case::of_the_active_workspace(0.55, [0.7, 0.55], 1)]
fn the_main_area_in_an_old_file_goes_to_one_workspace(
    #[case] saved: f64,
    #[case] expected: [f64; 2],
    #[case] owner: i64,
) {
    let config = format!(
        "{}tessera-workspace-layouts:\n  \"0\": {{ layout: column, main-pane-ratio: 0.7 }}\n  \"1\": {{ layout: wide, main-pane-ratio: 0.62 }}\n\
topology-profiles:\n  A+B: {{ gap: 12, layout-memory: per-workspace, main-pane-ratio: {saved}, scope: all-outputs }}\n",
        base(true, false)
    );
    let mut fx = fixture_with(&config, Some(without_b(snapshot())));
    // The settings of the monitors apply when these are quiet.
    let connect = |fx: &mut Fixture, desk| {
        let clock = fx.manual_clock();
        plug(fx, desk);
        for _ in 0..6 {
            clock.advance(std::time::Duration::from_secs(1));
            fx.handle(Input::Tick).unwrap();
        }
    };
    let alone = without_b(beside_b(&fx, 1, false));
    *fx.shared.inventory.lock().unwrap() = Some(alone.clone());
    start(&mut fx.session);
    assert_eq!(ratios(&fx), [Some(0.7), Some(0.62)], "before the monitor");

    let both = beside_b(&fx, 1, false);
    connect(&mut fx, both);
    assert_eq!(ratios(&fx), expected.map(Some));
    fx.write_scheduled_save();
    let (file, _) = tessera_config::load_config(&fx.config).unwrap();
    let Some(RawValue::Mapping(profiles)) = file.extra.get("topology-profiles") else {
        panic!("{:?}", file.extra);
    };
    let Some(RawValue::Mapping(profile)) = profiles.get("port-a+port-b") else {
        panic!("{profiles:?}");
    };
    assert_eq!(profile.get("workspace"), Some(&RawValue::Integer(owner)));
    assert_eq!(
        profile.get("main-pane-ratio"),
        Some(&RawValue::Float(saved))
    );

    connect(&mut fx, alone);
    let both = beside_b(&fx, 0, false);
    connect(&mut fx, both);
    assert_eq!(
        ratios(&fx),
        expected.map(Some),
        "back on the other workspace"
    );
}

/// The desktops are counted while the file cannot be read, in another order than the file has.
#[test]
fn a_corrected_file_gives_the_named_desktops_their_numbers_and_layouts() {
    let mut fx = opened_by_name("layouts: ]\n", keyed(desk(&[1, 2], 1, 1), &["a", "b"]));
    assert_eq!(restored(&fx), (vec![], 1));
    let corrected = "layouts: [tall]\ntessera-desktops: { a: 2, b: 1 }\n\
                     tessera-workspace-layouts: { \"1\": wide, \"2\": column }\n";
    std::fs::write(&fx.config, corrected).unwrap();
    // What the backend lists once the session gave it the numbers of the file.
    *fx.shared.inventory.lock().unwrap() = Some(keyed(desk(&[1, 2], 2, 2), &["b", "a"]));
    fx.handle(Input::Reload).unwrap();
    assert_eq!(restored(&fx), (vec![("a".into(), 2), ("b".into(), 1)], 3));
    assert_eq!(shown(&fx.session).0, Column, "on the desktop a");
    fx.write_scheduled_save();
    plug(&mut fx, keyed(desk(&[1, 2], 1, 1), &["b", "a"]));
    assert_eq!(shown(&fx.session).0, Wide, "on the desktop b");
    fx.write_scheduled_save();
    let (saved, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(
        saved.desktop_numbers(),
        [("a".into(), 2), ("b".into(), 1)].into()
    );
    assert_eq!(saved.workspace_layouts(), [(1, Wide), (2, Column)].into());
}

/// The desktop in front was counted as number 1, and the file gives this number to the other one.
#[rstest]
#[case::the_other_desktop_has_one("\"1\": wide", Column)]
#[case::the_desktop_in_front_has_one("\"2\": wide", Wide)]
fn a_corrected_file_gives_the_layouts_of_a_normal_start(
    #[case] stored: &str,
    #[case] in_front: LayoutId,
) {
    let numbers = "tessera-desktops: { a: 2, b: 1 }";
    let file = format!("layouts: [column]\n{numbers}\ntessera-workspace-layouts: {{ {stored} }}\n");
    let on = |number| keyed(desk(&[1, 2], number, number), &["b", "a"]);
    let mut fx = opened_by_name("layouts: ]\n", keyed(desk(&[1, 2], 1, 1), &["a", "b"]));
    std::fs::write(&fx.config, &file).unwrap();
    *fx.shared.inventory.lock().unwrap() = Some(on(2));
    fx.handle(Input::Reload).unwrap();
    let mut fresh = opened_by_name(&file, on(2));
    assert_eq!(shown(&fx.session).0, in_front);
    assert_eq!(
        shown(&fx.session),
        shown(&fresh.session),
        "on the desktop a"
    );
    plug(&mut fx, on(1));
    plug(&mut fresh, on(1));
    assert_eq!(
        shown(&fx.session),
        shown(&fresh.session),
        "on the desktop b"
    );
}

#[test]
fn public_tray_hides_the_stored_script_and_profile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.yml");
    std::fs::write(&path, "profiles:\n  - name: docked\n    priority: 10\n    when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set:\n      window-margins: false\n").unwrap();
    let (app, _) = App::load_with_registry_and_env(
        path,
        "en",
        &BackendRegistry::new().register(&tessera_app_test_support::ISOLATED_FACTORY),
        Box::new(SystemClock),
        StartupEnv {
            extensions: tessera_app::Extensions::none()
                .with_custom_layouts(|| Box::new(FakeCustomLayouts::with_scripts(SPIRAL))),
            ..StartupEnv::hermetic()
        },
    )
    .unwrap();
    let tray = tessera_app::wiring::tray_model(&app);
    assert!(tray.custom_layouts.is_empty());
    assert!(tray.profiles.is_none());
    assert!(tray.entries.is_empty());
}

fn workspace_choices(app: &mut App, shared: &Shared) -> [[LayoutId; 2]; 3] {
    [2, 0, 1].map(|workspace| {
        if app.state().workspace != WorkspaceId::new(workspace) {
            go(app, shared, workspace);
        }
        ["A", "B"].map(|name| app.state().effective(Some(output_id(app, name))).layout())
    })
}

fn choices_across_restart(fx: &mut Fixture) -> [[LayoutId; 2]; 3] {
    fx.write_scheduled_save();
    // Restart before any visit can add the missing workspaces to the file.
    let mut again = restart(fx);
    let after = workspace_choices(&mut again, &fx.shared);
    drop(again);
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .workspace = fx.session.state().workspace;
    let before = workspace_choices(&mut fx.session, &fx.shared);
    assert_eq!(after, before);
    before
}

#[rstest]
fn unvisited_workspaces_keep_the_shared_layout(#[values(false, true)] independent: bool) {
    let mut fx = opened(&base(false, independent), desk(&[0, 1, 2], 2, 2));
    let choice = if independent {
        // SelectLayout targets only the focused monitor in this arrangement.
        P::SetWorkspaceLayout {
            workspace: 2,
            layout: Wide,
        }
    } else {
        P::SelectLayout(Wide)
    };
    fx.handle(Input::Preferences(choice)).unwrap();
    fx.handle(Input::Preferences(P::SetPerWorkspaceLayouts(true)))
        .unwrap();
    let (saved, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(saved.active_layout(), Some(Wide));
    assert_eq!(choices_across_restart(&mut fx), [[Wide; 2]; 3]);
}

#[test]
fn an_old_file_without_active_layout_keeps_the_cycle_default_and_saved_workspace() {
    let yaml = format!(
        "{}tessera-workspace-layouts:\n  \"1\": column\n",
        base(true, false)
    );
    let mut fx = opened(&yaml, desk(&[0, 1, 2], 2, 2));
    assert_eq!(
        choices_across_restart(&mut fx),
        [[Tall; 2], [Tall; 2], [Column; 2]]
    );
}

#[rstest]
fn workspace_choices_survive_returning_to_independent_monitors(
    #[values(false, true)] independent: bool,
) {
    let mut fx = opened(&base(false, independent), desk(&[0, 1, 2], 2, 2));
    for change in [
        P::SetArrangement(ArrangementChoice::Shared),
        P::SetPerWorkspaceLayouts(true),
        P::SetWorkspaceLayout {
            workspace: 2,
            layout: Wide,
        },
        P::SetWorkspaceLayout {
            workspace: 0,
            layout: Column,
        },
        P::SetArrangement(ArrangementChoice::IndependentPerOutput),
    ] {
        fx.handle(Input::Preferences(change)).unwrap();
    }
    assert_eq!(
        fx.session.state().policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );
    // Existing independent entries can take precedence over the shared choices.
    assert_eq!(shown(&fx.session).0, Wide);
    choices_across_restart(&mut fx);
}

#[test]
fn global_monitor_sizes_stay_beneath_the_profile_layout() {
    let config = format!(
        "{}window-margin-size: 12\ntopology-profiles:\n  A: {{ layout-memory: global, main-pane-ratio: 0.7, gap: 9 }}\n",
        base(false, false).replace(
            "window-margin-size: 5",
            "window-margin-size: 5\n      layouts: [wide]"
        )
    );
    let mut fx = started(&config, 0, false);
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.6)))
        .unwrap();
    fx.write_scheduled_save();
    let wall = std::sync::Arc::new(FakeWallClock::default());
    wall.set(at(19));
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(wall.clone())));
    fx.session.with_feature_access(pro());
    fx.handle(Input::Tick).unwrap();
    let clock = fx.manual_clock();
    for (dock, ratio, gap) in [(false, 0.7, 9), (true, 0.6, 12)] {
        monitor_set(&mut fx, &clock, 0, dock);
        let shown = fx.session.state().effective(None);
        assert!(shown.shows_profile_layout());
        assert_eq!(shown.layout(), Wide);
        assert_eq!(shown.options.main_pane_ratio, 0.5);
        assert_eq!(shown.user().options.main_pane_ratio, ratio);
        assert_eq!(fx.session.config().window_margin_size, 5);
        let (file, _) = tessera_config::load_config(&fx.config).unwrap();
        assert_eq!(
            file.every_output_entry().unwrap().main_pane_ratio,
            Some(ratio)
        );
        assert_eq!(file.window_margin_size, gap);
    }
    wall.set(at(12));
    fx.handle(Input::Tick).unwrap();
    for (dock, ratio, gap) in [(true, 0.6, 12), (false, 0.7, 9)] {
        monitor_set(&mut fx, &clock, 0, dock);
        let entry = fx.session.state().effective(None);
        assert_eq!(entry.layout(), Tall);
        assert_eq!(entry.options.main_pane_ratio, ratio);
        assert_eq!(fx.session.config().window_margin_size, gap);
    }
    fx.session = restart(&fx);
    assert_eq!(
        fx.session.state().effective(None).options.main_pane_ratio,
        0.7
    );
}

#[rstest]
fn docking_keeps_memory_and_gap_local_with_sync_enabled(#[values(false, true)] refuse_save: bool) {
    use tessera_config::sync_state::{SyncSettings, SyncState};
    use tessera_core::sync::snapshot::SHARED_FILE;

    let mut fx = laptop_with_dock_settings(", layout-memory: global");
    let dir = tempfile::tempdir().unwrap();
    let state = SyncState::open(dir.path()).unwrap();
    state.machine_id(|| Ok([0xab; 16])).unwrap();
    state
        .save_settings(&SyncSettings {
            folder: Some(dir.path().to_path_buf()),
            machine_label: "laptop".to_owned(),
            enabled: true,
        })
        .unwrap();
    let load = |fx: &Fixture| {
        let factory: &'static Factory = Box::leak(Box::new(Factory(fx.shared.clone())));
        let (mut app, _) = App::load_with_registry_and_env(
            fx.config.clone(),
            "en",
            &BackendRegistry::new().register(factory),
            Box::new(SystemClock),
            StartupEnv {
                extensions: tessera_app::Extensions::none()
                    .with_license(FakeLicense(pro()))
                    .with_sync_folder(|_, id| {
                        Some(Box::new(tessera_app_test_support::FakeSyncFolder::new(id)))
                    }),
                ..StartupEnv::hermetic()
            },
        )
        .unwrap();
        app.with_feature_access(pro());
        app.open_sync(Some(dir.path().to_path_buf()));
        start(&mut app);
        app
    };
    let published = || {
        let bytes = std::fs::read(state.base_dir().join("snapshot.json")).unwrap();
        let base: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let text = base["files"][SHARED_FILE].as_str().unwrap();
        let keys = tessera_config::sync::decode_shared(text, dir.path()).unwrap();
        ["per-workspace-layouts", "window-margin-size"]
            .map(|key| (keys.get(key).cloned(), base["exported"][key].clone()))
    };
    fx.session = load(&fx);
    let before = published();
    assert_eq!(before[0].0, Some(RawValue::Bool(true)));
    assert_eq!(fx.session.config().window_margin_size, 8);
    if refuse_save {
        // A directory refuses atomic replacement even when the test can bypass permissions.
        let snapshot = state.base_dir().join("snapshot.json");
        std::fs::remove_file(&snapshot).unwrap();
        std::fs::create_dir(snapshot).unwrap();
        let clock = fx.manual_clock();
        monitor_set(&mut fx, &clock, 1, true);
        assert_eq!(
            fx.session.state().policy.layout_memory,
            LayoutMemory::Global
        );
        assert_eq!(
            fx.session.state().effective(None).options.main_pane_ratio,
            0.7
        );
        assert_eq!(fx.session.config().window_margin_size, 12);
        return;
    }
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, true);
    clock.advance(std::time::Duration::from_secs(65));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::Global
    );
    assert_eq!(fx.session.config().window_margin_size, 12);
    assert_eq!(published(), before);
    fx.session = load(&fx);
    assert_eq!(published(), before);

    // A deliberate change back to the old value ends the automatic override.
    let clock = fx.manual_clock();
    for per_workspace in [true, false] {
        fx.handle(Input::Preferences(P::SetPerWorkspaceLayouts(per_workspace)))
            .unwrap();
        clock.advance(std::time::Duration::from_secs(65));
        fx.handle(Input::Tick).unwrap();
        assert_eq!(published()[0].0, Some(RawValue::Bool(per_workspace)));
    }
}

#[path = "saved_layout_matrix/profile_over_one_layout.rs"]
mod profile_over_one_layout;
#[path = "saved_layout_matrix/profile_picks.rs"]
mod profile_picks;
