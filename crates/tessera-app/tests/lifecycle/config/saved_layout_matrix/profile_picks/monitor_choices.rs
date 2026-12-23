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

fn under_profile(twins: bool) -> (Fixture, std::sync::Arc<FakeWallClock>) {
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
    (fx, wall)
}

fn layout(fx: &Fixture, name: &str) -> LayoutId {
    fx.session
        .state()
        .effective(Some(output_id(&fx.session, name)))
        .layout()
}

#[rstest]
fn choice_follows_a_new_number(#[values(false, true)] twins: bool) {
    let (mut fx, wall) = under_profile(twins);
    let a = output_id(&fx.session, "A");
    fx.handle(Input::Preferences(P::OnOutput {
        output: a.raw(),
        change: Box::new(P::SelectLayout(LayoutId::Row)),
    }))
    .unwrap();
    fx.write_scheduled_save();
    let mut alone = desk_with_monitors(twins);
    alone.outputs.remove(0);
    alone.outputs[0].primary = true;
    for window in &mut alone.windows {
        window.output = Some(SCREEN_B);
    }
    plug(&mut fx, alone);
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
    wall.set(at(12));
    fx.handle(Input::Tick).unwrap();
    wall.set(at(19));
    fx.handle(Input::Tick).unwrap();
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

fn agent_pick(fx: &mut Fixture) -> PendingOps {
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
    fx.write_scheduled_save();
    assert_eq!(layout(fx, "A"), LayoutId::Grid);
    ops
}

#[test]
fn undo_after_deleting_the_active_profile() {
    let (mut fx, _) = under_profile(false);
    let mut ops = agent_pick(&mut fx);
    let revision = fx.session.profile_facts().revision;
    fx.session
        .save_profiles(&revision, &tessera_config::ProfileEdit::Delete { index: 0 })
        .unwrap();
    assert!(fx.session.active_profile().is_none());
    send(&mut fx, &mut ops, AgentRequest::RestoreLastArrangement);
    assert_eq!(layout(&fx, "A"), Wide);
}

#[rstest]
fn undo_updates_both_names_of_one_twin(#[values(false, true)] end_first: bool) {
    let (mut fx, wall) = under_profile(true);
    let mut ops = agent_pick(&mut fx);
    assert_eq!(layout(&fx, "B"), Column);
    plug(&mut fx, without_b(desk_with_monitors(true)));
    fx.write_scheduled_save();
    let (file, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(
        file.output_layout_entries()["abc-0002-a"].layout,
        LayoutId::Grid
    );
    if end_first {
        wall.set(at(12));
        fx.handle(Input::Tick).unwrap();
    }
    send(&mut fx, &mut ops, AgentRequest::RestoreLastArrangement);
    fx.write_scheduled_save();
    let (file, _) = tessera_config::load_config(&fx.config).unwrap();
    let entries = file.output_layout_entries();
    assert_eq!(entries["abc-0002"].layout, Wide);
    assert_eq!(entries["abc-0002-a"].layout, Wide);
    assert_eq!(entries["abc-0002-b"].layout, Bsp);
}
