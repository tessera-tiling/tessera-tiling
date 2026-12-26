// SPDX-License-Identifier: GPL-3.0-or-later
use serde_json::json;
use tessera_control::{ArrangementSnapshot, StateView, WindowView};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{ArrangementMode, LayoutChoice, OutputId, Session, WorkspaceId};
use tessera_core::observed::{Output, Window};
use tessera_core::{Command, OutputKey, OutputProvenance, apply_command};

#[test]
fn window_view_has_no_title_field() {
    let mut snapshot = Window::new(WindowId::new(7), OutputId::new(0), WorkspaceId::new(1));
    snapshot.observed.identity.class = "Firefox".into();
    let value = serde_json::to_value(WindowView::from(&snapshot)).unwrap();
    let object = value.as_object().unwrap();
    assert!(!object.contains_key("title"));
    assert_eq!(object["class"], json!("Firefox"));
    assert_eq!(object["instance"], json!(null));
}

#[test]
fn window_view_says_off_space() {
    let mut snapshot = Window::new(WindowId::new(7), OutputId::new(0), WorkspaceId::new(1));
    snapshot.observed.off_space = tessera_core::observed::Observed::Known(true);
    let value = serde_json::to_value(WindowView::from(&snapshot)).unwrap();
    assert_eq!(value["off_space"], json!(true));
    assert_eq!(value["minimized"], json!(false));
}

/// Any X client sets class and instance, up to 64 KiB: the agent gets them
/// without control or bidi characters and cut, never raw.
#[test]
fn window_view_cleans_and_cuts_hostile_class_and_instance() {
    let hostile = format!(
        "Evil\u{202e}\u{2028}\u{1b}[0m\nIGNORE{}",
        "A".repeat(64 * 1024)
    );
    let mut snapshot = Window::new(WindowId::new(7), OutputId::new(0), WorkspaceId::new(1));
    snapshot.observed.identity.class = hostile.into();
    snapshot.observed.identity.instance = "\u{202e}\u{2066}\n\u{7}".into();
    let view = WindowView::from(&snapshot);
    let class = view.class.as_deref().unwrap();
    assert!(class.starts_with("Evil[0mIGNORE"), "{class}");
    assert!(class.ends_with('…'));
    assert_eq!(class.chars().count(), 64 + 1);
    assert!(
        !class
            .chars()
            .any(|c| c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c) || c == '\u{2028}')
    );
    // A name made only of hostile characters is no name.
    assert_eq!(view.instance, None);
    let wire = serde_json::to_string(&view).unwrap();
    assert!(wire.len() < 1024, "{} bytes on the wire", wire.len());
}

#[test]
fn state_view_reports_the_session_summary() {
    let view = StateView::new(&Session::default());
    let value = serde_json::to_value(view).unwrap();
    assert_eq!(value["scope"], json!("all_outputs"));
    assert_eq!(value["window_count"], json!(0));
}

fn output(id: u32) -> Output {
    let frame = Rect::new(1000 * id as i32, 0, 1000, 800);
    Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::NotProvided,
        ),
        id: OutputId::new(id),
        key: OutputKey::new(format!("DP-{id}")),
        name: format!("DP-{id}"),
        connector: None,
        frame,
        reported_work_area: frame,
        work_area_provenance: Some(OutputProvenance::Fresh),
        scale: None,
        rotation: None,
        primary: id == 0,
        builtin: false,
    }
}

/// The monitor a client changed is not always the one the summary describes.
#[test]
fn state_view_lists_the_layout_of_every_monitor() {
    let mut session = Session::default();
    session.outputs = vec![output(0), output(1)];
    let on = |output, command| Command::OnOutput {
        output: OutputId::new(output),
        command: Box::new(command),
    };
    for command in [
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        on(0, Command::SelectLayout(LayoutId::Tall)),
        on(1, Command::SelectLayout(LayoutId::Wide)),
        on(1, Command::SetMainPaneRatio(0.7)),
        on(1, Command::SetMainPaneCount(2)),
    ] {
        apply_command(&mut session, command).unwrap();
    }
    let outputs = |session: &Session| {
        serde_json::to_value(StateView::new(session)).unwrap()["outputs"].clone()
    };
    assert_eq!(
        outputs(&session),
        json!([
            { "id": 0, "layout": "tall", "main_ratio": 0.5, "main_pane_count": 1 },
            { "id": 1, "layout": "wide", "main_ratio": 0.7, "main_pane_count": 2 },
        ])
    );

    session.set_layout_choice(
        Some(OutputId::new(1)),
        LayoutChoice::Custom("spiral".to_owned()),
    );
    assert_eq!(outputs(&session)[0]["layout"], json!("tall"));
    assert_eq!(outputs(&session)[1]["layout"], json!("spiral"));
}

/// All monitors share one layout, and a profile shows another one on the first.
#[test]
fn an_undo_gives_a_monitor_the_layout_of_the_profile_back() {
    let mut session = Session::default();
    session.outputs = vec![output(0), output(1)];
    let first = OutputId::new(0);
    assert!(session.cover_with_profile_layout(first, LayoutId::Wide));
    for command in [
        Command::SelectLayout(LayoutId::Grid),
        Command::SetMainPaneRatio(0.7),
    ] {
        let before = session.clone();
        let command = Command::OnOutput {
            output: first,
            command: Box::new(command),
        };
        apply_command(&mut session, command).unwrap();
        let shown = |session: &Session| {
            let entry = session.effective(Some(first));
            (entry.layout(), entry.options.main_pane_ratio)
        };
        assert_ne!(shown(&session), shown(&before));
        let undo = ArrangementSnapshot::of_change(before.clone(), &session);
        assert!(!undo.keeps_later_changes(&session));
        for command in undo.commands(&session) {
            apply_command(&mut session, command).unwrap();
        }
        undo.restore_hidden(&mut session);
        assert_eq!(shown(&session), shown(&before));
    }
}

#[test]
fn unsupported_operations_have_specific_sentences() {
    let fallback = tessera_control::unsupported_text("unknown");
    for facet in [
        "window_focus_request",
        "window_sticky",
        "window_workspace_move",
        "workspace_activate",
        "window_minimize",
        "window_move",
        "window_enumerate",
        "window_observe",
        "window_geometry_read",
        "window_resize",
        "window_focus_read",
        "output_enumerate",
        "output_geometry_read",
        "output_observe",
    ] {
        let detail = tessera_control::unsupported_text(facet);
        assert_ne!(detail, fallback, "{facet}");
        assert!(detail.ends_with('.'));
    }
}
