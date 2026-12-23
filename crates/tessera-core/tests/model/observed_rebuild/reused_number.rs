// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_reused_number_loses_the_original_frame_float_and_rank() {
    let mut session = Session::default();
    let ws = WorkspaceId::new(0);
    let id = WindowId::new(1);
    let rebuild = |class: &str| {
        let mut first = sample_window(1, 1, WindowMembership::One(ws));
        first.observed.identity.class = Arc::from(class);
        ObservedChange::Rebuild(base_snapshot(
            vec![sample_output(1, rect(0, 0, 1920, 1080), None)],
            vec![first, sample_window(2, 1, WindowMembership::One(ws))],
            0,
        ))
    };
    session.observe(rebuild("Term"));
    session.record_first_frame(id);
    session.window_mut(id).unwrap().model.set_user_float(true);
    session.observe(rebuild(""));
    assert!(session.window(id).unwrap().model.initial.is_some());
    session.observe(rebuild("Editor"));
    let replacement = session.window(id).unwrap();
    assert!(replacement.model.initial.is_none());
    assert_eq!(replacement.model.user_float(), None);
    assert_eq!(
        session.area_members(ws, OutputId::new(1)),
        vec![WindowId::new(2), id]
    );
}

#[test]
fn a_reused_number_loses_the_frozen_size_even_after_an_absence() {
    let id = WindowId::new(1);
    for absent in [false, true] {
        let mut session = Session::default();
        let mut window = sample_window(1, 1, WindowMembership::All);
        let rebuild = |windows| {
            ObservedChange::Rebuild(base_snapshot(
                vec![sample_output(1, rect(0, 0, 1920, 1080), None)],
                windows,
                0,
            ))
        };
        session.observe(rebuild(vec![window.clone()]));
        session.freeze_natural_size(id);
        if absent {
            session.observe(rebuild(vec![]));
        }
        window.observed.identity.class = Arc::from("Editor");
        window.observed.client = Some(rect(0, 0, 800, 600));
        session.observe(rebuild(vec![window]));
        assert_eq!(session.natural_size(id, (800, 600)), (800, 600));
    }
}
