// SPDX-License-Identifier: Elastic-2.0
// `list_outputs` answers the output names from the session cleaned and cut.

use tessera_control::{Response, SessionFacts, read_response};
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session};

struct Facts {
    state: Session,
    outputs: Vec<(OutputId, String)>,
}

impl SessionFacts for Facts {
    fn state(&self) -> &Session {
        &self.state
    }
    fn custom_layout_key(&self) -> Option<&str> {
        None
    }
    fn output_names(&self) -> Vec<(OutputId, String)> {
        self.outputs.clone()
    }
    fn missing_tiling_operations(&self) -> Vec<&'static str> {
        Vec::new()
    }
    fn available_custom_layouts(&self) -> Vec<String> {
        Vec::new()
    }
    fn operation_flags(&self) -> Vec<(&'static str, bool)> {
        Vec::new()
    }
    fn reconciliation(&self) -> tessera_core::conciliation::Reconciliation {
        tessera_core::conciliation::Reconciliation::default()
    }
    fn orders_view(&self) -> Vec<tessera_core::conciliation::OrderView> {
        Vec::new()
    }
    fn resync_required(&self) -> bool {
        false
    }
    fn floating_is_blacklist(&self) -> bool {
        false
    }
    fn floating_rules(&self) -> Vec<(&str, &[String])> {
        Vec::new()
    }
    fn preferences_json(&self) -> Option<serde_json::Value> {
        None
    }
}

/// An output name is set by the monitor or AirPlay receiver: `list_outputs`
/// strips control and bidi characters and caps it like window labels.
#[test]
fn list_outputs_sanitizes_and_caps_the_output_name() {
    let facts = Facts {
        state: Session::default(),
        outputs: vec![
            (OutputId::new(0), "B".into()),
            (
                OutputId::new(1),
                format!("\u{1b}[31m\u{202e}{}", "x".repeat(200)),
            ),
        ],
    };
    let Response::Json(outputs) = read_response(&facts, &tessera_control::ReadRequest::ReadOutputs)
    else {
        panic!("outputs answer as JSON");
    };
    let names: Vec<&str> = outputs
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["name"].as_str().unwrap())
        .collect();
    assert_eq!(names[0], "B");
    let hostile = names[1];
    assert!(!hostile.contains(['\u{1b}', '\u{202e}']), "{hostile:?}");
    assert_eq!(hostile.chars().count(), 64 + 1, "{hostile:?}");
    assert!(hostile.ends_with('…'));
    assert_eq!(outputs[1]["id"], 1);
}

#[test]
fn unconfirmed_workspace_move_does_not_hold() {
    use tessera_control::Expectation;
    use tessera_core::observed::{Intent, ObsSeq, Window, WindowMembership};
    use tessera_core::{OutputId, WorkspaceId};

    let win = WindowId::new(1);
    let target = WorkspaceId::new(2);
    let mut state = Session::default();
    let mut window = Window::new(win, OutputId::new(0), target);
    window.intent.workspace = Some(Intent {
        value: target,
        issued_after: ObsSeq::ZERO,
    });
    state.windows.insert(win, window);

    let expectation = Expectation::Workspace {
        window: win,
        workspace: target,
    };
    let facts = Facts {
        state: state.clone(),
        outputs: Vec::new(),
    };
    assert!(!expectation.holds(&facts));

    let mut confirmed_state = state;
    let w = confirmed_state.window_mut(win).unwrap();
    w.intent.workspace = None;
    w.observed.membership = WindowMembership::One(target);
    let confirmed_facts = Facts {
        state: confirmed_state,
        outputs: Vec::new(),
    };
    assert!(expectation.holds(&confirmed_facts));
}
