// SPDX-License-Identifier: GPL-3.0-or-later
//! Unit tests for presets, equalize/flip/set-main-pane-count, MRU ring, same-app cycling, and rule capture.

use tessera_core::actions::action_command_for;
use tessera_core::geometry::RationalScale;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::MAX_MRU_LEN;
use tessera_core::observed::{Output, Window, Workspace};
use tessera_core::rules::FloatPlacement;
use tessera_core::{
    Command, CoreError, Effect, OutputId, OutputKey, Session, WorkspaceId, apply_command,
    apply_layout_preset,
};

#[path = "support/rects.rs"]
mod rects;
use rects::rect;

fn make_window(id: u64, class: &str, output: OutputId, ws: WorkspaceId) -> Window {
    let mut w = Window::new(WindowId::new(id), output, ws);
    w.observed.identity.class = class.into();
    w.observed.frame = Some(rect(100, 100, 800, 600));
    w
}

fn seeded_session() -> Session {
    let mut s = Session::default();
    let out = OutputId::new(0);
    let work_area = rect(0, 0, 1920, 1080);
    s.outputs = vec![Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::NotProvided,
        ),
        id: out,
        key: OutputKey::new("DP-1"),
        name: "DP-1".to_owned(),
        connector: None,
        frame: Some(work_area),
        reported_work_area: Some(work_area),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(RationalScale::default()),
        rotation: None,
        primary: true,
        builtin: false,
    }];
    s.workspaces = vec![Workspace {
        id: WorkspaceId::new(0),
        name: "1".to_owned(),
    }];
    s.count_known = true;
    s
}

#[test]
fn a_captured_layout_preset_applies_again_and_names_belong_to_an_extension() {
    let mut s = seeded_session();
    let out = OutputId::new(0);
    let ws = WorkspaceId::new(0);
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(1, "Term", out, ws))),
    )
    .unwrap();
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(2, "Editor", out, ws))),
    )
    .unwrap();
    apply_command(&mut s, Command::SelectLayout(LayoutId::Wide)).unwrap();
    apply_command(&mut s, Command::SetMainPaneRatio(0.65)).unwrap();
    apply_command(&mut s, Command::SetMainPaneCount(2)).unwrap();

    let preset = s.layout_preset();

    apply_command(&mut s, Command::SelectLayout(LayoutId::Tall)).unwrap();
    apply_command(&mut s, Command::SetMainPaneRatio(0.5)).unwrap();
    apply_command(&mut s, Command::SetMainPaneCount(1)).unwrap();

    apply_layout_preset(&mut s, &preset).unwrap();
    let active = s.effective(None);
    assert_eq!(active.layout(), LayoutId::Wide);
    assert!((active.options.main_pane_ratio - 0.65).abs() < 1e-6);
    assert_eq!(active.options.main_pane_count, 2);

    // Saving and applying by name is an extension's; deleting a saved one stays free.
    for command in [
        Command::SavePreset("coding".into()),
        Command::ApplyPreset("coding".into()),
    ] {
        assert_eq!(apply_command(&mut s, command), Err(CoreError::Unhandled));
    }
    assert!(s.presets.is_empty());
    s.presets.save("coding", preset);
    apply_command(&mut s, Command::DeletePreset("coding".into())).unwrap();
    assert!(s.presets.get("coding").is_none());
    assert_eq!(
        apply_command(&mut s, Command::DeletePreset("coding".into())),
        Err(CoreError::UnknownPreset)
    );
    assert_eq!(
        apply_command(&mut s, Command::DeletePreset("   ".into())),
        Err(CoreError::InvalidPresetName)
    );
}

#[test]
fn flip_bsp_follows_the_focused_window_when_the_pointer_is_elsewhere() {
    let mut s = seeded_session();
    let out = OutputId::new(0);
    let ws = WorkspaceId::new(0);
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(1, "A", out, ws))),
    )
    .unwrap();
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(2, "B", out, ws))),
    )
    .unwrap();
    s.record_focus(Some(WindowId::new(1))).unwrap();
    apply_command(&mut s, Command::SelectLayout(LayoutId::Bsp)).unwrap();
    apply_command(&mut s, Command::SetMainPaneRatio(0.7)).unwrap();

    let other = OutputId::new(1);
    let mut monitor = s.outputs[0].clone();
    monitor.id = other;
    monitor.key = OutputKey::new("DP-2");
    s.outputs.push(monitor);
    s.update_policy(|policy| policy.focus_follows_mouse = true);
    use tessera_core::observed::{Observed, ObservedChange};
    s.observe(ObservedChange::PointerOutput(Observed::Known(other)));
    assert_eq!(s.command_output(), Some(other));
    let effects = apply_command(&mut s, Command::FlipBspSplit)
        .unwrap()
        .effects;
    assert!(
        matches!(effects.as_slice(), [Effect::ApplyFrames { output, .. }, ..] if *output == out)
    );
}

#[test]
fn equalize_splits_flip_bsp_and_set_main_pane_count() {
    let mut s = seeded_session();
    let out = OutputId::new(0);
    let ws = WorkspaceId::new(0);
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(1, "A", out, ws))),
    )
    .unwrap();
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(2, "B", out, ws))),
    )
    .unwrap();
    s.record_focus(Some(WindowId::new(1))).unwrap();
    apply_command(&mut s, Command::SelectLayout(LayoutId::Bsp)).unwrap();
    apply_command(&mut s, Command::SetMainPaneRatio(0.7)).unwrap();

    let effects_flip = apply_command(&mut s, Command::FlipBspSplit)
        .unwrap()
        .effects;
    assert!(matches!(
        effects_flip.as_slice(),
        [Effect::ApplyFrames { .. }, ..]
    ));

    apply_command(&mut s, Command::EqualizeSplits).unwrap();
    assert!((s.effective(None).options.main_pane_ratio - 0.5).abs() < 1e-6);

    assert_eq!(
        apply_command(&mut s, Command::SetMainPaneCount(0)),
        Err(CoreError::InvalidMainPaneCount)
    );
    apply_command(&mut s, Command::SetMainPaneCount(3)).unwrap();
    apply_command(&mut s, Command::SetMainPaneCount(3)).unwrap();
    assert_eq!(s.effective(None).options.main_pane_count, 3);
}

#[test]
fn mru_ring_and_same_app_cycling() {
    let mut s = seeded_session();
    let out = OutputId::new(0);
    let ws = WorkspaceId::new(0);
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(1, "kitty", out, ws))),
    )
    .unwrap();
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(2, "firefox", out, ws))),
    )
    .unwrap();
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(3, "kitty", out, ws))),
    )
    .unwrap();

    s.record_focus(Some(WindowId::new(1))).unwrap();
    s.record_focus(Some(WindowId::new(2))).unwrap();
    s.record_focus(Some(WindowId::new(3))).unwrap();
    assert!(s.mru().len() <= MAX_MRU_LEN);
    assert_eq!(s.mru().front().copied(), Some(WindowId::new(3)));

    let back = apply_command(&mut s, Command::FocusMruBack)
        .unwrap()
        .effects;
    assert_eq!(
        back,
        vec![Effect::FocusWindow {
            window: WindowId::new(2)
        }]
    );

    let next_same = apply_command(&mut s, Command::FocusNextSameApp { forward: true })
        .unwrap()
        .effects;
    assert_eq!(
        next_same,
        vec![Effect::FocusWindow {
            window: WindowId::new(1)
        }]
    );

    apply_command(&mut s, Command::RemoveWindow(WindowId::new(2))).unwrap();
    assert!(!s.mru().contains(&WindowId::new(2)));
}

#[test]
fn save_focused_window_rule_and_float_placement_from_frame() {
    let mut s = seeded_session();
    let out = OutputId::new(0);
    let ws = WorkspaceId::new(0);
    apply_command(
        &mut s,
        Command::AddWindow(Box::new(make_window(1, "Slack", out, ws))),
    )
    .unwrap();
    s.record_focus(Some(WindowId::new(1))).unwrap();
    let effects = apply_command(&mut s, Command::SaveFocusedWindowRule)
        .unwrap()
        .effects;
    assert_eq!(
        effects,
        vec![Effect::SaveFocusedWindowRule {
            window: WindowId::new(1)
        }]
    );

    let fp = FloatPlacement::from_frame(rect(192, 108, 960, 540), rect(0, 0, 1920, 1080)).unwrap();
    assert_eq!(fp.x_percent, 10);
    assert_eq!(fp.y_percent, 10);
    assert_eq!(fp.width_percent, 50);
    assert_eq!(fp.height_percent, 50);

    assert_eq!(
        action_command_for("save-preset-work", None),
        Some(Command::SavePreset("work".into()))
    );
    assert_eq!(
        action_command_for("set-main-pane-count-2", None),
        Some(Command::SetMainPaneCount(2))
    );
}

fn focus_candidates_with_minimized_neighbors() -> Session {
    use tessera_core::observed::{Observed, Unobserved};

    let mut s = seeded_session();
    for id in [3, 2, 4, 1] {
        let mut window = make_window(id, "kitty", OutputId::new(0), WorkspaceId::new(0));
        if id == 3 {
            window.observed.minimized = Observed::Unknown(Unobserved::Unread);
        }
        apply_command(&mut s, Command::AddWindow(Box::new(window))).unwrap();
        s.record_focus(Some(WindowId::new(id))).unwrap();
    }
    s.window_mut(WindowId::new(2)).unwrap().observed.minimized = Observed::Known(true);
    s.request_minimized(WindowId::new(4), true);
    s
}

#[test]
fn mru_skips_minimized_neighbors_and_accepts_unknown_state() {
    let mut s = focus_candidates_with_minimized_neighbors();
    assert_eq!(
        apply_command(&mut s, Command::FocusMruBack)
            .unwrap()
            .effects,
        [Effect::FocusWindow {
            window: WindowId::new(3)
        }]
    );
}

#[test]
fn same_app_skips_minimized_neighbors_in_both_directions() {
    for forward in [true, false] {
        let mut s = focus_candidates_with_minimized_neighbors();
        assert_eq!(
            apply_command(&mut s, Command::FocusNextSameApp { forward })
                .unwrap()
                .effects,
            [Effect::FocusWindow {
                window: WindowId::new(3)
            }]
        );
    }
}

#[test]
fn only_named_focus_can_choose_a_minimized_neighbor() {
    let mut s = focus_candidates_with_minimized_neighbors();
    s.request_minimized(WindowId::new(3), true);
    for command in [
        Command::FocusMruBack,
        Command::FocusNextSameApp { forward: true },
        Command::FocusNextSameApp { forward: false },
    ] {
        assert!(apply_command(&mut s, command).unwrap().effects.is_empty());
    }
    let window = WindowId::new(2);
    assert_eq!(
        apply_command(&mut s, Command::FocusWindow(window))
            .unwrap()
            .effects,
        [Effect::FocusWindow { window }]
    );
}
