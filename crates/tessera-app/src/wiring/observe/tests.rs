// SPDX-License-Identifier: GPL-3.0-or-later
use super::outputs::{distinct_labels, reconcile_output_ids};
use super::*;
use crate::wiring::session_helpers::{KWIN_WAYLAND_SLUG, MACOS_SLUG};

mod application_names;
mod preferences_offer;

fn fake_output(raw: u64, x: i32, connected: bool) -> tessera_backend::OutputInfo {
    tessera_backend::OutputInfo {
        identity: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        output: BackendOutputId::new(raw),
        name: format!("fake-{raw}"),
        connector: None,
        frame: Some(Rect::new(x, 0, 800, 600).expect("valid output frame")),
        primary: raw == 1,
        connected,
    }
}

#[test]
fn fake_hotplug_and_reordering_preserve_existing_core_identity_and_spatial_order() {
    let screen = Rect::new(0, 0, 1600, 600).expect("screen");
    let initial = [fake_output(11, 800, false), fake_output(22, 0, true)];
    let (ids, order) = reconcile_output_ids(&BTreeMap::new(), &initial, screen).unwrap();
    let left_core = ids[&BackendOutputId::new(22)];
    assert_eq!(
        order
            .iter()
            .map(|output| output.output.raw())
            .collect::<Vec<_>>(),
        [22]
    );

    // Simulate insertion plus a backend snapshot in a different enumeration order.
    let hotplugged = [fake_output(22, 0, true), fake_output(33, -800, true)];
    let (ids, order) = reconcile_output_ids(&ids, &hotplugged, screen).unwrap();
    assert_eq!(ids[&BackendOutputId::new(22)], left_core);
    assert_eq!(
        order
            .iter()
            .map(|output| output.output.raw())
            .collect::<Vec<_>>(),
        [33, 22]
    );
    let associated_layout_output = ids[&BackendOutputId::new(22)];

    // Removal does not discard the runtime identity; reconnect restores the same association.
    let removed = [fake_output(33, -800, true)];
    let (ids, _) = reconcile_output_ids(&ids, &removed, screen).unwrap();
    let reconnected = [fake_output(22, 0, true), fake_output(33, -800, true)];
    let (ids, order) = reconcile_output_ids(&ids, &reconnected, screen).unwrap();
    assert_eq!(ids[&BackendOutputId::new(22)], associated_layout_output);
    assert_eq!(
        order
            .iter()
            .map(|output| output.output.raw())
            .collect::<Vec<_>>(),
        [33, 22]
    );
}

#[test]
fn output_identity_exhaustion_rolls_back_candidate_mapping() {
    let screen = Rect::new(0, 0, 800, 600).expect("screen");
    let existing_backend = BackendOutputId::new(7);
    let new_backend = BackendOutputId::new(8);
    let before = BTreeMap::from([(existing_backend, OutputId::new(u32::MAX))]);
    let outputs = [fake_output(8, 0, true)];

    assert!(reconcile_output_ids(&before, &outputs, screen).is_err());
    assert_eq!(
        before.get(&existing_backend),
        Some(&OutputId::new(u32::MAX))
    );
    assert!(!before.contains_key(&new_backend));
}

#[test]
fn an_output_failure_names_the_output_and_the_error() {
    use super::super::session_helpers::{NamedFactory, Script, scripted_session};

    static SCRIPT: Script = Script::new();
    static FACTORY: NamedFactory = NamedFactory(MACOS_SLUG, &SCRIPT);
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("tessera.yml");
    std::fs::write(&config_path, "").unwrap();
    let session = scripted_session(config_path, &FACTORY);

    let text = super::translator::output_failure_text(
        &session.localizer,
        BackendOutputId::new(7),
        &"work area gone",
    );

    assert_eq!(text, "output 7: work area gone");
}

#[test]
fn the_tiling_order_keeps_the_known_windows_and_puts_the_new_ones_last() {
    // The order the user keeps is not the order the backend reports.
    let previous = [WindowId::new(3), WindowId::new(1), WindowId::new(2)];
    let ranks = super::windows::window_ranks(&previous);
    // The rank of a window is the place it holds in the order, as the
    // search it replaces said.
    for id in previous {
        assert_eq!(
            ranks.get(&id),
            Some(&previous.iter().position(|known| *known == id).unwrap())
        );
    }
    // A window the order does not know has no rank: it is new.
    assert_eq!(ranks.get(&WindowId::new(4)), None);

    // The backend reports the windows in another order, with two new ones.
    let reported: Vec<Window> = [2, 1, 4, 3, 5]
        .into_iter()
        .map(|id| Window::new(WindowId::new(id), OutputId::new(0), CoreWorkspaceId::new(0)))
        .collect();
    // The order the previous implementation gave.
    let mut expected = reported.clone();
    expected.sort_by_key(|window| {
        previous
            .iter()
            .position(|id| *id == window.id())
            .unwrap_or(usize::MAX)
    });

    let empty = std::collections::HashSet::new();
    let mut ordered = reported.clone();
    super::windows::sort_by_previous_rank(&mut ordered, &ranks, false, &empty);

    let mut to_main = reported;
    super::windows::sort_by_previous_rank(&mut to_main, &ranks, true, &empty);
    // With `new-windows-to-main` the new windows lead, still in reported order.
    assert_eq!(
        to_main.iter().map(|w| w.id().raw()).collect::<Vec<_>>(),
        [4, 5, 3, 1, 2]
    );

    let ids = |windows: &[Window]| windows.iter().map(|w| w.id().raw()).collect::<Vec<_>>();
    assert_eq!(ids(&ordered), ids(&expected));
    // The known windows keep the place the user gave them; the new ones
    // come last, in the order the backend reported them.
    assert_eq!(ids(&ordered), [3, 1, 2, 4, 5]);
}

#[test]
fn structured_wm_class_rule_matches_window_instance() {
    let mut window = Window::new(WindowId::new(1), OutputId::new(0), CoreWorkspaceId::new(0));
    window.observed.identity.instance = "terminal-instance".into();
    window.observed.identity.class = "terminal-class".into();
    window.observed.frame = Some(tessera_core::geometry::Rect::new(0, 0, 800, 600).unwrap());
    let rules = tessera_core::rules::WindowRuleSet {
        floating_rules: vec![tessera_core::rules::WindowRule::with_selector(
            tessera_core::model::RuleSelector::new(
                tessera_core::model::IdentityField::WmClass,
                "terminal-instance",
            ),
        )],
        floating_is_blacklist: true,
        ..Default::default()
    };

    assert!(should_float_with_instance_identity(&window, &rules, "Main", (800, 600)).floats());
}

/// The order a duplicated id holds is its first place, not its last.
#[test]
fn a_window_listed_twice_in_the_order_keeps_its_first_place() {
    let ranks =
        super::windows::window_ranks(&[WindowId::new(1), WindowId::new(2), WindowId::new(1)]);
    assert_eq!(ranks.get(&WindowId::new(1)), Some(&0));
    assert_eq!(ranks.get(&WindowId::new(2)), Some(&1));
    assert_eq!(ranks.len(), 2);
}

/// `float-small-windows` floats a window only when both client dimensions
/// are strictly below `small-window-size`.
#[test]
fn small_windows_float_only_when_both_dimensions_are_below_the_threshold() {
    let rules = tessera_core::rules::WindowRuleSet {
        float_small_windows: true,
        small_window_size: 500,
        ..Default::default()
    };
    for (size, floats) in [
        ((499, 499), true),
        ((500, 499), false),
        ((499, 500), false),
        ((500, 500), false),
        ((100, 900), false),
        ((900, 100), false),
    ] {
        let mut window = Window::new(WindowId::new(1), OutputId::new(0), CoreWorkspaceId::new(0));
        window.observed.identity.instance = "app".into();
        window.observed.identity.class = "App".into();
        window.observed.frame =
            Some(tessera_core::geometry::Rect::new(0, 0, size.0, size.1).unwrap());
        assert_eq!(
            should_float_with_instance_identity(&window, &rules, "Main", size).floats(),
            floats,
            "a window of {size:?}"
        );
    }
}

/// With the legacy whitelist (`floating-is-blacklist: false`), a window whose
/// class is listed tiles, and its own instance being unlisted does not
/// make it float: the instance only widens a rule that names it.
#[test]
fn an_unlisted_instance_does_not_float_a_listed_class_in_whitelist_mode() {
    let rules = tessera_core::rules::WindowRuleSet {
        floating_rules: vec![tessera_core::rules::WindowRule::new("terminal-class")],
        floating_is_blacklist: false,
        float_small_windows: false,
        ..Default::default()
    };
    let window = |instance: &str| {
        let mut window = Window::new(WindowId::new(1), OutputId::new(0), CoreWorkspaceId::new(0));
        window.observed.identity.instance = instance.into();
        window.observed.identity.class = "terminal-class".into();
        window.observed.frame = Some(tessera_core::geometry::Rect::new(0, 0, 800, 600).unwrap());
        window
    };
    assert!(
        !should_float_with_instance_identity(
            &window("terminal-instance"),
            &rules,
            "Main",
            (800, 600)
        )
        .floats()
    );
    assert!(!should_float_with_instance_identity(&window(""), &rules, "Main", (800, 600)).floats());
}

/// The class a backend reports lands in the field its own backend names, so a
/// structured rule of that field finds the window; a regression to `wm_class` fails here.
#[test]
fn observed_windows_carry_the_identity_field_of_their_backend() {
    use super::super::session_helpers::{NamedFactory, Script, scripted_session};
    use tessera_backend::{FrameExtents, WindowInfo};
    use tessera_core::IdentityField;
    use tessera_core::WorkspaceId;

    static MACOS: Script = Script::new();
    static MACOS_FACTORY: NamedFactory = NamedFactory(MACOS_SLUG, &MACOS);
    static KWIN: Script = Script::new();
    static KWIN_FACTORY: NamedFactory = NamedFactory(KWIN_WAYLAND_SLUG, &KWIN);

    let frame = Rect::new(10, 10, 200, 200).unwrap();
    let window = WindowInfo {
        window: WindowId::new(1),
        frame,
        client: frame,
        extents: Some(FrameExtents::default()),
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: None,
    };
    for (script, factory, class, rule, field) in [
        (
            &MACOS,
            &MACOS_FACTORY,
            "com.apple.Terminal",
            "bundle_id: com.apple.*",
            IdentityField::BundleId,
        ),
        (
            &KWIN,
            &KWIN_FACTORY,
            "org.kde.konsole",
            "app_id: org.kde.*",
            IdentityField::AppId,
        ),
    ] {
        *script.windows.lock().unwrap() = vec![window.clone()];
        *script.class.lock().unwrap() = class.to_owned();
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("tessera.yml");
        std::fs::write(&config_path, format!("floating:\n  - {rule}\n")).unwrap();

        let mut session = scripted_session(config_path, factory);
        session.handle(crate::wiring::Input::Tick).result.unwrap();

        assert_eq!(
            session.state().windows.len(),
            1,
            "one observed window expected"
        );
        let observed = session.state().windows.values().next().unwrap();
        assert_eq!(&*observed.observed.identity.class, class);
        assert_eq!(session.state().class_field, field);
        assert!(
            observed.is_floating(),
            "the {field:?} rule must match {class}"
        );
    }
}

/// A window on another Space is neither minimized nor tiled here, and keeps its slot: when it
/// comes back it takes the place its order gave it.
#[test]
fn a_window_on_another_space_leaves_the_layout_and_returns_to_its_slot() {
    use super::super::session_helpers::{NamedFactory, Script, scripted_session};
    use tessera_backend::{FrameExtents, WindowInfo, WindowState};
    use tessera_core::WorkspaceId;
    use tessera_core::observed::Observed;

    static MACOS: Script = Script::new();
    static MACOS_FACTORY: NamedFactory = NamedFactory(MACOS_SLUG, &MACOS);

    let windows = |off_space: bool| {
        (1..=3_u64)
            .map(|id| {
                let frame = Rect::new(i32::try_from(id).unwrap() * 100, 10, 600, 600).unwrap();
                WindowInfo {
                    window: WindowId::new(id),
                    frame,
                    client: frame,
                    extents: Some(FrameExtents::default()),
                    state: WindowState {
                        off_space: Observed::Known(off_space && id == 2),
                        ..tessera_backend_test_support::ordinary()
                    },
                    membership: WorkspaceId::new(0).into(),
                    output: None,
                }
            })
            .collect::<Vec<_>>()
    };
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("tessera.yml");
    std::fs::write(&config_path, "layouts: [tall]\n").unwrap();
    let mut session = scripted_session(config_path, &MACOS_FACTORY);
    let ids = |session: &crate::wiring::App| {
        let state = session.state();
        let output = state.windows.values().next().unwrap().output();
        state
            .tiled_window_ids(output)
            .iter()
            .map(|id| id.raw())
            .collect::<Vec<_>>()
    };

    *MACOS.windows.lock().unwrap() = windows(false);
    session.handle(crate::wiring::Input::Tick).result.unwrap();
    assert_eq!(ids(&session), [1, 2, 3]);

    *MACOS.windows.lock().unwrap() = windows(true);
    session.handle(crate::wiring::Input::Tick).result.unwrap();
    let away = session
        .state()
        .window(WindowId::new(2))
        .expect("the window stays known");
    assert_eq!(away.observed.off_space, Observed::Known(true));
    assert_eq!(away.observed.minimized, Observed::Known(false));
    assert_eq!(ids(&session), [1, 3]);

    *MACOS.windows.lock().unwrap() = windows(false);
    session.handle(crate::wiring::Input::Tick).result.unwrap();
    assert_eq!(ids(&session), [1, 2, 3]);
}

#[test]
fn equal_monitor_names_stay_distinguishable() {
    let mut names = BTreeMap::from([
        (OutputId::new(1), "LG UltraFine".to_owned()),
        (OutputId::new(2), "LG UltraFine".to_owned()),
        (OutputId::new(3), "Built-in Retina Display".to_owned()),
    ]);
    distinct_labels(&mut names);
    assert_eq!(names[&OutputId::new(1)], "LG UltraFine");
    assert_eq!(names[&OutputId::new(2)], "LG UltraFine (2)");
    assert_eq!(names[&OutputId::new(3)], "Built-in Retina Display");
}

#[test]
fn hotplug_topology_capture_schedules_config_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = crate::wiring::session_helpers::isolated_session(path);
    assert!(session.store.save_due().is_none());

    session.persist_topology_profiles();
    assert!(session.store.save_due().is_some());
}

/// The file as an earlier start left it, after a monitor was unplugged and came back.
#[test]
fn the_saved_monitor_profiles_survive_a_start_and_a_save_without_a_diagnostic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let written = r"topology-profiles:
  DP-0:
    gap: 4
    layout-memory: global
    main-pane-ratio: 0.62
    scope: all-outputs
  DP-0+DP-2:
    gap: 12
    layout-memory: per-workspace
    main-pane-ratio: 0.55
    scope: all-outputs
";
    std::fs::write(&path, written).unwrap();
    let (before, diagnostics) = tessera_config::load_config(&path).unwrap();
    assert_eq!(diagnostics, [], "at the start");

    let mut session = crate::wiring::session_helpers::isolated_session(path.clone());
    assert_eq!(session.topology_profiles.len(), 2);
    session.persist_topology_profiles();
    session
        .store
        .flush_scheduled_save(std::time::Instant::now(), true)
        .unwrap();
    let (after, diagnostics) = tessera_config::load_config(&path).unwrap();
    assert_eq!(diagnostics, [], "after the save");
    assert_eq!(after.extra, before.extra);
}

fn listed_output(raw: u32, primary: bool) -> tessera_core::observed::Output {
    let frame = Rect::new(i32::try_from(raw).expect("small id") * 800, 0, 800, 600).expect("frame");
    tessera_core::observed::Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        id: OutputId::new(raw),
        key: tessera_core::OutputKey::new(format!("out-{raw}")),
        name: format!("out-{raw}"),
        connector: None,
        frame: Some(frame),
        reported_work_area: Some(frame),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: None,
        rotation: None,
        primary,
        builtin: false,
    }
}

/// A translator that knows backend outputs 1 and 2 as core outputs 0 (primary)
/// and 1, with window 7 last attributed to output 1.
fn translator_with_window_on_second_output()
-> (ObservationTranslator, Vec<tessera_core::observed::Output>) {
    let mut translator = ObservationTranslator::default();
    translator.output_ids_mut().extend([
        (BackendOutputId::new(1), OutputId::new(0)),
        (BackendOutputId::new(2), OutputId::new(1)),
    ]);
    let outputs = vec![listed_output(0, true), listed_output(1, false)];
    let fallback = ObservationTranslator::fallback_output(&outputs);
    let first = translator.resolve_output(
        WindowId::new(7),
        Some(BackendOutputId::new(2)),
        &outputs,
        fallback,
    );
    assert_eq!(first, OutputId::new(1));
    (translator, outputs)
}

#[test]
fn window_without_backend_output_keeps_last_output() {
    let (mut translator, outputs) = translator_with_window_on_second_output();
    let fallback = ObservationTranslator::fallback_output(&outputs);

    let resolved = translator.resolve_output(WindowId::new(7), None, &outputs, fallback);

    assert_eq!(resolved, OutputId::new(1));
}

#[test]
fn window_with_unknown_backend_output_keeps_last_output() {
    let (mut translator, outputs) = translator_with_window_on_second_output();
    let fallback = ObservationTranslator::fallback_output(&outputs);

    let resolved = translator.resolve_output(
        WindowId::new(7),
        Some(BackendOutputId::new(99)),
        &outputs,
        fallback,
    );

    assert_eq!(resolved, OutputId::new(1));
}

#[test]
fn window_whose_last_output_is_gone_falls_back_to_primary() {
    let (mut translator, _) = translator_with_window_on_second_output();
    let remaining = vec![listed_output(0, true)];
    let fallback = ObservationTranslator::fallback_output(&remaining);

    let resolved = translator.resolve_output(WindowId::new(7), None, &remaining, fallback);

    assert_eq!(resolved, OutputId::new(0));
}

/// A clamped window wider than its tile overhangs the monitor edge, so the backend
/// attributes it to the neighbouring output; while its frame order is unsatisfied by that
/// own frame it keeps the output it was planned on. Satisfied, moved elsewhere (also while
/// the request is out, unless the frame is a late echo of a replaced order), given up,
/// without an order, with its planned output gone or reported on an output plugged in by
/// this observation, it follows the observation.
#[test]
fn clamped_window_overhanging_monitor_edge_keeps_its_output() {
    use std::time::Duration;
    use tessera_core::conciliation::{Order, OrderView, OrderWait, SettleOutcome, SettleStatus};

    let outputs = vec![listed_output(0, true), listed_output(1, false)];
    let id = WindowId::new(7);
    let target = Rect::new(400, 0, 400, 600).expect("tile");
    let clamped = Rect::new(400, 0, 900, 600).expect("clamped");
    let elsewhere = Rect::new(900, 0, 400, 600).expect("moved by the user");
    let mut state = Session::default();
    state.outputs.clone_from(&outputs);
    state.windows.insert(
        id,
        Window::new(id, OutputId::new(0), CoreWorkspaceId::new(0)),
    );
    let in_flight = OrderView {
        window: id,
        order: Order::Frame(target),
        generation: 1,
        attempts: 1,
        wait: OrderWait::Running {
            due_in: Duration::from_millis(100),
        },
        outcome: None,
        asked_at: Some(Rect::new(0, 0, 400, 600).expect("old tile")),
        replaced: None,
        given_up: false,
        slow: false,
    };
    let answered = OrderView {
        wait: OrderWait::Over,
        outcome: Some(SettleOutcome {
            window: id,
            requested: target,
            effective: clamped,
            status: SettleStatus::Clamped,
        }),
        ..in_flight
    };
    let hold = |seen_on, frame, state: &Session, orders: &[OrderView], outputs: &[_]| {
        let mut window = Window::new(id, seen_on, CoreWorkspaceId::new(0));
        window.observed.frame = Some(frame);
        let mut windows = [window];
        let moved = hold_planned_outputs(&mut windows, state, outputs, orders, |_| false);
        (windows[0].observed.output, moved)
    };
    let output_after = |frame, orders: &[OrderView], outputs: &[_]| {
        hold(OutputId::new(1), frame, &state, orders, outputs).0
    };

    assert_eq!(
        output_after(clamped, &[in_flight], &outputs),
        OutputId::new(0)
    );
    assert_eq!(
        output_after(clamped, &[answered], &outputs),
        OutputId::new(0)
    );
    assert_eq!(
        output_after(target, &[in_flight], &outputs),
        OutputId::new(1)
    );
    assert_eq!(
        output_after(elsewhere, &[answered], &outputs),
        OutputId::new(1)
    );
    assert_eq!(
        output_after(elsewhere, &[in_flight], &outputs),
        OutputId::new(1),
        "the user moves the window while the request is out"
    );
    let echoed = OrderView {
        replaced: Some(elsewhere),
        ..in_flight
    };
    assert_eq!(
        output_after(elsewhere, &[echoed], &outputs),
        OutputId::new(0),
        "the request of the replaced order lands late"
    );
    let given_up = OrderView {
        given_up: true,
        ..answered
    };
    assert_eq!(
        output_after(clamped, &[given_up], &outputs),
        OutputId::new(1)
    );
    assert_eq!(output_after(clamped, &[], &outputs), OutputId::new(1));
    assert_eq!(
        output_after(clamped, &[answered], &outputs[1..]),
        OutputId::new(1)
    );
    let mut before_plug = state.clone();
    before_plug.outputs.truncate(1);
    let mut plugged = [Window::new(id, OutputId::new(1), CoreWorkspaceId::new(0))];
    plugged[0].observed.frame = Some(clamped);
    hold_planned_outputs(&mut plugged, &before_plug, &outputs, &[in_flight], |_| {
        false
    });
    assert_eq!(
        plugged[0].observed.output,
        OutputId::new(1),
        "the window manager put the window on the output just plugged in"
    );
    let three = vec![
        listed_output(0, true),
        listed_output(1, false),
        listed_output(2, false),
    ];
    let mut moving = state.clone();
    moving.outputs.clone_from(&three);
    moving.windows.get_mut(&id).unwrap().intent.output =
        Some(tessera_core::observed::MoveIntent::new(
            OutputId::new(1),
            tessera_core::observed::ObsSeq::ZERO,
            tessera_core::observed::MoveOrigin::Automatic,
        ));
    let old_frame = in_flight.asked_at.expect("asked_at");
    assert_eq!(
        hold(OutputId::new(0), old_frame, &moving, &[in_flight], &three),
        (OutputId::new(0), vec![]),
        "the window has not moved yet and stays on its order"
    );
    assert_eq!(
        hold(OutputId::new(2), elsewhere, &moving, &[in_flight], &three),
        (OutputId::new(2), vec![(id, in_flight.order)]),
        "a move to a third monitor while an order is in flight takes back the order"
    );
}

/// A resolution change plugs no monitor in or out, yet the cards of "Areas and windows"
/// show each monitor's size: an open page reads the session again, without a rebuild.
#[test]
fn a_resolution_change_tells_an_open_page_to_read_the_session_again() {
    use crate::wiring::session_helpers::{NO_WORKSPACE_MOVE_FACTORY, scripted_session};
    use tessera_backend::BackendFactory;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let mut session = scripted_session(path, &NO_WORKSPACE_MOVE_FACTORY);
    let observe = |session: &mut App, width: u32| {
        let factory: &dyn BackendFactory = &NO_WORKSPACE_MOVE_FACTORY;
        let mut snapshot = factory.open(&factory.probe()).unwrap().snapshot().unwrap();
        snapshot.outputs = vec![tessera_backend::OutputInfo {
            identity: None,
            frame: Some(Rect::new(0, 0, width, 1082).unwrap()),
            ..fake_output(1, 0, true)
        }];
        session.observe_backend_snapshot(snapshot).unwrap();
    };

    observe(&mut session, 1800);
    session.take_preferences_changes();
    observe(&mut session, 1512);

    assert_eq!(
        tessera_ui::preferences_refresh(session.take_preferences_changes()),
        tessera_ui::PreferencesRefresh::Reread
    );
}

mod paused;

#[test]
fn workspace_ratios_follow_new_numbers_even_after_the_active_workspace_is_removed() {
    use tessera_config::RawValue;
    use tessera_core::WorkspaceId;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, r#"topology-profiles:
  dock: { workspace: 0, main-pane-ratio: 0.7, workspace-ratios: { "1": 0.55, "2": 0.62, "3": 0.48 } }
"#).unwrap();
    let mut session = crate::wiring::session_helpers::isolated_session(path);
    for pairs in [[(1, 0), (2, 1), (3, 2)], [(1, 0), (2, 1), (3, 3)]] {
        let moved = pairs.map(|(from, to)| (WorkspaceId::new(from), WorkspaceId::new(to)));
        assert!(session.topology_profiles.renumber_workspaces(&moved.into()));
    }
    session.persist_topology_profiles();
    let RawValue::Mapping(profiles) = &session.store.config.extra["topology-profiles"] else {
        panic!()
    };
    let RawValue::Mapping(profile) = &profiles["dock"] else {
        panic!()
    };
    assert!(!profile.contains_key("main-pane-ratio"));
    assert!(!profile.contains_key("workspace"));
    assert_eq!(
        profile["workspace-ratios"],
        RawValue::Mapping(BTreeMap::from([
            ("0".into(), RawValue::Float(0.62)),
            ("1".into(), RawValue::Float(0.48))
        ]))
    );
}

fn dock_without_workspace_layout(
    output: Option<ArrangementMode>,
) -> tessera_core::layout::LayoutId {
    use tessera_core::layout::LayoutId;
    use tessera_core::model::{OutputKey, TopologyKey};
    use tessera_core::{LayoutMemory, WorkspaceId};

    let (_dir, mut session) = crate::wiring::session_helpers::session_with_config(
        r#"per-workspace-layouts: false
topology-profiles:
  dock: { layout-memory: per-workspace, workspace: 0, main-pane-ratio: 0.7, workspace-ratios: { "1": 0.55 } }
"#,
    );
    let active = WorkspaceId::new(0);
    assert_eq!(session.state.workspace, active);
    assert_eq!(session.state.policy.layout_memory, LayoutMemory::Global);
    session.state.slot_mut(None).pick(LayoutId::Wide);
    let monitor = OutputId::new(1);
    if let Some(arrangement) = output {
        session.state.update_policy(|policy| {
            policy.arrangement = arrangement;
            if arrangement == ArrangementMode::IndependentPerOutput {
                // Live outputs get their own slots. The shared one is still absent.
                policy.layout_memory = LayoutMemory::PerWorkspace;
            }
        });
        session
            .state
            .set_work_area(monitor, Rect::new(0, 0, 800, 600).unwrap());
        session.state.slot_mut(Some(monitor)).pick(LayoutId::Wide);
    }
    assert!(session.state.stored_layout(Some(active), None).is_none());
    let key = |name| TopologyKey::from_outputs([OutputKey::new(name)]);
    session.observed_once = true;
    session.current_topology_key = Some(key("laptop"));
    session.apply_topology(key("dock")).unwrap();
    if output.is_some() {
        assert_eq!(
            session.state.effective(Some(monitor)).layout(),
            LayoutId::Wide
        );
    }
    assert!(
        session
            .state
            .stored_layout(Some(WorkspaceId::new(1)), None)
            .is_none()
    );
    let entry = session
        .state
        .stored_layout(Some(active), None)
        .expect("active dock size");
    assert!((entry.options.main_pane_ratio - 0.7).abs() < 1e-9);
    entry.layout()
}

#[test]
fn dock_seeds_only_the_active_workspace_ratio() {
    let _ = dock_without_workspace_layout(Some(ArrangementMode::IndependentPerOutput));
}

#[test]
fn dock_size_preserves_the_global_layout_on_the_active_workspace() {
    assert_eq!(
        dock_without_workspace_layout(None),
        tessera_core::layout::LayoutId::Wide
    );
}

#[test]
fn dock_preserves_the_layout_when_policy_creates_the_live_slot() {
    assert_eq!(
        dock_without_workspace_layout(Some(ArrangementMode::Shared)),
        tessera_core::layout::LayoutId::Wide
    );
}
