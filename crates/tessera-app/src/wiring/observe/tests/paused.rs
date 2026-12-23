// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
#[test]
fn broken_configuration_monitor_and_workspace_visits_keep_offline_values() {
    use crate::wiring::session_helpers::{ISOLATED_FACTORY, session_with_config};
    use tessera_backend::BackendFactory;
    let (dir, mut app) = session_with_config("window-max-count: ]");
    let path = dir.path().join("tessera.yml");
    let bytes = std::fs::read(&path).unwrap();
    let observe = |app: &mut App, second: bool, workspace: u32| {
        let mut snapshot = ISOLATED_FACTORY
            .open(&ISOLATED_FACTORY.probe())
            .unwrap()
            .snapshot()
            .unwrap();
        let mut portrait = fake_output(1, 0, true);
        portrait.frame = Some(Rect::new(0, 0, 600, 1200).unwrap());
        snapshot.outputs = vec![portrait];
        if second {
            snapshot.outputs.push(fake_output(2, 600, true));
        }
        snapshot.workspaces = vec![
            tessera_core::WorkspaceId::new(0),
            tessera_core::WorkspaceId::new(1),
        ];
        snapshot.workspace = snapshot.workspaces[workspace as usize];
        app.observe_backend_snapshot(snapshot).unwrap();
        app.refresh_layout_suggestions();
    };
    observe(&mut app, false, 0);
    let key = app.layout_suggestion_report()[0]["output"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(app.layout_suggestion_report()[0]["reason"], "off");
    observe(&mut app, true, 0);
    app.handle(Input::Command(Command::SelectWorkspace(
        CoreWorkspaceId::new(1),
    )))
    .result
    .unwrap();
    observe(&mut app, true, 1);
    assert_eq!(app.state.workspace, CoreWorkspaceId::new(1));
    assert!(app.layout_suggestions().is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let document = format!(
        "layouts: [tall]\ntessera-layout-suggestions:\n  {key:?}: [portrait]\ntopology-profiles:\n  first: {{gap: 9}}\n  second: {{gap: 23}}\n"
    );
    std::fs::write(&path, document).unwrap();
    app.handle(Input::Reload).result.unwrap();
    observe(&mut app, false, 0);
    assert_eq!(app.layout_suggestion_report()[0]["reason"], "dismissed");
    assert!(
        app.layout_suggestion_rows()
            .iter()
            .all(|r| r.layout.is_none())
    );
    assert!(app.drain_feedback().is_empty());
    observe(&mut app, true, 0);
    app.save().unwrap();
    let saved = crate::wiring::session_helpers::isolated_session(path);
    for (name, gap) in [("first", 9), ("second", 23)] {
        let key = tessera_core::model::TopologyKey::from_outputs([tessera_core::OutputKey::new(
            name.to_owned(),
        )]);
        assert!(
            saved
                .topology_profiles
                .iter()
                .any(|(id, p)| *id == key && p.gap == gap)
        );
    }
}
