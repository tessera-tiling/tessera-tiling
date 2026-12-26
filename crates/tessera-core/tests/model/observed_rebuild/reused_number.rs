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

#[test]
fn a_class_change_preserves_only_the_same_executables_window() {
    let ws = WorkspaceId::new(0);
    let id = WindowId::new(1);
    let other = WindowId::new(2);
    let rebuild = |class: &str, exe: &str, width| {
        let mut first = sample_window(1, 1, WindowMembership::One(ws));
        first.observed.identity.class = Arc::from(class);
        first.observed.identity.executable = Arc::from(exe);
        first.observed.client = Some(rect(0, 0, width, 300));
        ObservedChange::Rebuild(base_snapshot(
            vec![sample_output(1, rect(0, 0, 1920, 1080), None)],
            vec![first, sample_window(2, 1, WindowMembership::One(ws))],
            0,
        ))
    };
    for (before, after, same) in [
        ("soffice", "soffice", true),
        ("soffice", "editor", false),
        ("soffice", "", false),
        ("", "editor", false),
    ] {
        let mut session = Session::default();
        session.observe(rebuild("Start", before, 400));
        session.record_first_frame(id);
        session.window_mut(id).unwrap().model.set_user_float(true);
        session.zoomed_window = Some(id);
        session.freeze_natural_size(id);
        session.observe(rebuild("", "", 600));
        session.observe(rebuild("Writer", after, 800));
        let model = &session.window(id).unwrap().model;
        assert_eq!(model.initial.is_some(), same);
        assert_eq!(model.user_float(), same.then_some(true));
        assert_eq!(session.zoomed_window, same.then_some(id));
        assert_eq!(
            session.area_members(ws, OutputId::new(1)),
            if same {
                vec![id, other]
            } else {
                vec![other, id]
            }
        );
        assert_eq!(
            session.natural_size(id, (800, 300)),
            (if same { 400 } else { 800 }, 300)
        );
    }
}
