// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use tessera_app::PageHost;

fn desk_with_monitors(twins: bool) -> tessera_backend::Snapshot {
    let mut desk = snapshot();
    desk.outputs[0].identity = tessera_backend::EdidIdentity::from_numbers(0x443, 2, 0);
    if twins {
        desk.outputs[1].identity = desk.outputs[0].identity.clone();
    }
    desk
}

fn under_profile(twins: bool) -> (Fixture, std::sync::Arc<FakeWallClock>, ManualClock) {
    let profile = if twins {
        "output-layouts: { A: column, B: column }"
    } else {
        "output-layouts: { abc-0002: column, B: column }"
    };
    let config = format!(
        "tessera-output-layouts:\n  abc-0002: wide\n  abc-0002-a: wide\n  abc-0002-b: bsp\n{}",
        base(false, true).replace("window-margin-size: 5", profile)
    );
    let mut fx = fixture_with(&config, Some(desk_with_monitors(twins)));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session = restart(&fx);
    fx.session.with_feature_access(pro());
    let wall = follow_profiles_at(&mut fx, 19);
    assert_eq!(layout(&fx, "A"), Column);
    let clock = fx.manual_clock();
    (fx, wall, clock)
}

/// Lets the wait for a changed set of monitors and the save delay pass. A profile switches only
/// after that wait. One clock serves the whole test, so a save that is due stays due.
fn pass(fx: &mut Fixture, clock: &ManualClock) {
    for _ in 0..2 {
        clock.advance(tessera_core::profiles::Trigger::Outputs.settle());
        fx.handle(Input::Tick).unwrap();
    }
}

fn profile_at(fx: &mut Fixture, wall: &FakeWallClock, hour: u8) -> Option<String> {
    wall.set(at(hour));
    fx.handle(Input::Tick).unwrap();
    let active = fx.session.active_profile();
    active.map(|name| name.as_str().to_owned())
}

fn layout(fx: &Fixture, name: &str) -> LayoutId {
    fx.session
        .state()
        .effective(Some(output_id(&fx.session, name)))
        .layout()
}

fn rename_active_profile(fx: &mut Fixture) {
    let revision = fx.session.profile_facts().revision;
    let rename = tessera_config::ProfileEdit::Save {
        index: Some(0),
        fields: serde_json::json!({ "name": "desk" }),
    };
    fx.session.save_profiles(&revision, &rename).unwrap();
}

#[rstest]
fn choice_follows_a_new_number(
    #[values(false, true)] twins: bool,
    #[values(false, true)] renamed: bool,
) {
    let (mut fx, wall, clock) = under_profile(twins);
    let a = output_id(&fx.session, "A");
    fx.handle(Input::Preferences(P::OnOutput {
        output: a.raw(),
        change: Box::new(P::SelectLayout(LayoutId::Row)),
    }))
    .unwrap();
    pass(&mut fx, &clock);
    if renamed {
        rename_active_profile(&mut fx);
    }
    let mut alone = desk_with_monitors(twins);
    alone.outputs.remove(0);
    alone.outputs[0].primary = true;
    for window in &mut alone.windows {
        window.output = Some(SCREEN_B);
    }
    plug(&mut fx, alone);
    assert_eq!(layout(&fx, "B"), Column);
    pass(&mut fx, &clock);
    assert_eq!(layout(&fx, "B"), Column);

    let mut back = desk_with_monitors(twins);
    let new = tessera_backend::OutputId::new(77);
    back.outputs[0].output = new;
    if !twins {
        back.outputs[0].connector = Some("DP-2".into());
    }
    for window in &mut back.windows {
        if window.output == Some(SCREEN_A) {
            window.output = Some(new);
        }
    }
    plug(&mut fx, back);
    assert_ne!(output_id(&fx.session, "A"), a);
    assert_eq!(layout(&fx, "A"), LayoutId::Row);
    assert_eq!(layout(&fx, "B"), Column);
    pass(&mut fx, &clock);
    assert_eq!(layout(&fx, "A"), LayoutId::Row);
    assert_eq!(profile_at(&mut fx, &wall, 12), None);
    let name = if renamed { "desk" } else { "evening" };
    assert_eq!(profile_at(&mut fx, &wall, 19).as_deref(), Some(name));
    assert_eq!(layout(&fx, "A"), Column);
}

fn send(fx: &mut Fixture, ops: &mut PendingOps, request: AgentRequest) {
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    let job = ControlJob {
        number: None,
        request: Request::Agent(request),
        deadline: CONFIRM_DEADLINE,
        reply,
    };
    ops.submit(&mut fx.session, &|_| true, job, Instant::now());
    fx.handle(Input::Tick).unwrap();
    ops.evaluate(&fx.session, Instant::now() + CONFIRM_DEADLINE);
    assert!(matches!(
        answer.try_recv().unwrap(),
        tessera_control::Response::Mutation(..)
    ));
}

fn agent_pick(fx: &mut Fixture, clock: &ManualClock) -> PendingOps {
    let mut ops = PendingOps::default();
    let command = Command::OnOutput {
        output: output_id(&fx.session, "A"),
        command: Box::new(Command::SelectLayout(LayoutId::Grid)),
    };
    send(
        fx,
        &mut ops,
        AgentRequest::Mutate {
            tool: "agent",
            command,
        },
    );
    pass(fx, clock);
    assert_eq!(layout(fx, "A"), LayoutId::Grid);
    ops
}

fn delete_active_profile(fx: &mut Fixture) {
    let revision = fx.session.profile_facts().revision;
    fx.session
        .save_profiles(&revision, &tessera_config::ProfileEdit::Delete { index: 0 })
        .unwrap();
    assert!(fx.session.active_profile().is_none());
}

#[test]
fn deleting_the_active_profile_gives_back_the_own_layout() {
    let (mut fx, _, _) = under_profile(false);
    delete_active_profile(&mut fx);
    assert_eq!(layout(&fx, "A"), Wide);
}

#[test]
fn undo_after_deleting_the_active_profile() {
    let (mut fx, _, clock) = under_profile(false);
    let mut ops = agent_pick(&mut fx, &clock);
    delete_active_profile(&mut fx);
    send(&mut fx, &mut ops, AgentRequest::RestoreLastArrangement);
    assert_eq!(layout(&fx, "A"), Wide);
}

/// A new name is no switch, so the choice stays until the next profile begins.
#[rstest]
fn a_new_name_of_the_active_profile_keeps_the_choice(
    #[values(false, true)] areas: bool,
    #[values(false, true)] independent: bool,
) {
    let (mut fx, wall) = picked(areas, independent);
    rename_active_profile(&mut fx);
    assert_eq!(profile_at(&mut fx, &wall, 19).as_deref(), Some("desk"));
    assert_eq!(layout(&fx, "A"), Tall);

    assert_eq!(profile_at(&mut fx, &wall, 9).as_deref(), Some("morning"));
    assert_eq!(layout(&fx, "A"), Column);
}

#[rstest]
fn undo_updates_both_names_of_one_twin(#[values(false, true)] end_first: bool) {
    let (mut fx, wall, clock) = under_profile(true);
    let mut ops = agent_pick(&mut fx, &clock);
    assert_eq!(layout(&fx, "B"), Column);
    plug(&mut fx, without_b(desk_with_monitors(true)));
    if end_first {
        pass(&mut fx, &clock);
        assert_eq!(profile_at(&mut fx, &wall, 12), None);
    } else {
        // The save delay is shorter than the wait, so the undo comes while the wait is open.
        clock.advance(tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY);
        fx.handle(Input::Tick).unwrap();
    }
    let (file, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(
        file.output_layout_entries()["abc-0002-a"].layout,
        LayoutId::Grid
    );
    send(&mut fx, &mut ops, AgentRequest::RestoreLastArrangement);
    pass(&mut fx, &clock);
    let (file, _) = tessera_config::load_config(&fx.config).unwrap();
    let entries = file.output_layout_entries();
    assert_eq!(entries["abc-0002"].layout, Wide);
    assert_eq!(entries["abc-0002-a"].layout, Wide);
    assert_eq!(entries["abc-0002-b"].layout, Bsp);
}
