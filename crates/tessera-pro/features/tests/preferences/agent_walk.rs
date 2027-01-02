// SPDX-License-Identifier: Elastic-2.0
//! A real preferences session with an in-memory listener, client and clipboard.
use super::{Bench, Desk, Edit, NodeId, content, desk, press};
use std::time::Instant;
use tessera_core::mcp::activity::{Action, ActionResult, Agent, AgentUndo};
use tessera_pro::preferences::agents::{SECTION, undo_id};
use tessera_ui::preferences::{McpListenerState, edit::ControlId};
use tessera_ui::toolkit::component::{NodeKind, NodeState};

fn running() -> Desk {
    let mut d = desk(true);
    d.configuration = "layouts: [tall, wide]\nmcp-enabled: true\nmcp-mode: control\nmcp-allowed-tools: [list_windows, select_layout, obsolete]\n";
    d
}

fn ids(b: &Bench, key: &str) -> Vec<NodeId> {
    let tree = b.tree();
    for n in tree.nodes().filter(|n| n.enabled) {
        match n.kind {
            NodeKind::Button => assert!(
                matches!(
                    n.id.name(),
                    Some(
                        "title"
                            | "connect"
                            | "copy"
                            | "done"
                            | "close"
                            | "see-all"
                            | "undo-last-agent-action"
                            | "remove"
                            | "retry"
                            | "restore-page"
                    )
                ),
                "undriven {}",
                n.id
            ),
            NodeKind::Radio => assert!(n.id.key("client").is_some(), "undriven {}", n.id),
            NodeKind::Chip => assert!(
                n.id.key("level").is_some() || n.id.key("format").is_some(),
                "undriven {}",
                n.id
            ),
            NodeKind::Switch => assert!(
                n.id.key("tool").is_some() || n.id.key("row") == Some(ControlId::McpEnabled.id()),
                "undriven {}",
                n.id
            ),
            // These cards group rows. The walk drives their children, including Undo.
            NodeKind::Card
                if n.opens.is_none()
                    && n.id.name() == Some("card")
                    && matches!(
                        n.id.key("group"),
                        Some(
                            "ui-mcp-permission-title"
                                | "ui-mcp-tools-title"
                                | "ui-mcp-unknown-title"
                                | "ui-mcp-activity-title"
                        )
                    ) => {}
            // Subject and activity rows group their own switches, chips and buttons.
            NodeKind::ListRow if n.opens.is_none() => {}
            _ => assert!(
                tessera_app_test_support::control_walk::skip_reason(n).is_some(),
                "undriven {} {:?}",
                n.id,
                n.kind
            ),
        }
    }
    tree.nodes()
        .filter(|n| n.enabled && n.id.name() == Some(key))
        .map(|n| n.id.clone())
        .collect()
}

fn one(b: &Bench, key: &str) -> NodeId {
    let found = ids(b, key);
    assert_eq!(found.len(), 1, "{key}: {found:?}");
    found[0].clone()
}

fn checked(b: &Bench, id: &NodeId) -> bool {
    let tree = b.tree();
    let node = tree.get(id).unwrap_or_else(|| panic!("missing {id}"));
    assert!(node.enabled);
    let NodeState::Checked(on) = node.state else {
        panic!("no state for {id}")
    };
    on
}

fn restart(b: &Bench, open: &dyn Fn() -> Bench) -> Bench {
    let bytes = b.saved();
    let fresh = open();
    assert_eq!(fresh.saved(), bytes);
    let live = b.model().general;
    let saved = fresh.model().general;
    assert_eq!(saved.mcp_enabled, live.mcp_enabled);
    assert_eq!(saved.mcp_mode, live.mcp_mode);
    assert_eq!(saved.mcp_allowed_tools, live.mcp_allowed_tools);
    assert_eq!(saved.agent_undo, AgentUndo::Empty);
    assert!(saved.agent_activity.actions.is_empty());
    fresh
}

fn change(b: &mut Bench, open: &dyn Fn() -> Bench, id: &NodeId, edit: Edit) -> Bench {
    let before = b.saved();
    let count = b.sent.len();
    b.edit(&(id.clone(), edit));
    assert_eq!(b.sent.len(), count + 1, "{id}");
    assert!(b.sent[count].1.is_ok(), "{id}");
    b.observe(|_| {});
    assert_ne!(b.saved(), before, "{id}");
    restart(b, open)
}

fn refused_permissions(b: &mut Bench, open: &dyn Fn() -> Bench) {
    use tessera_pro::mcp::listener::wanted_policy;
    use tessera_ui::PreferencesChange;

    let title = ids(b, "title")
        .into_iter()
        .find(|id| id.key("row") == Some("layouts"))
        .unwrap();
    press(b, title);
    let tool = ids(b, "tool")
        .into_iter()
        .find(|id| id.key("tool") == Some("select_layout"))
        .unwrap();
    let before = b.saved();
    let loc = tessera_i18n::Localizer::with_locale("en");
    assert!(checked(b, &tool));
    b.observe(|app| {
        assert!(
            wanted_policy(app.config(), &loc)
                .unwrap()
                .permits_name("select_layout")
        )
    });

    // A failed grant cannot restore the right lost on the failed revocation.
    for grant in [false, true] {
        b.with_blocked_saves(|b| {
            let start = b.sent.len();
            b.edit(&(tool.clone(), Edit::Toggle(grant)));
            let [(PreferencesChange::SetMcpPermissions { tools, .. }, Err(error))] =
                &b.sent[start..]
            else {
                panic!(
                    "expected one refused permission edit: {:?}",
                    &b.sent[start..]
                );
            };
            assert!(error.is_not_saved());
            assert_eq!(tools.iter().any(|name| name == "select_layout"), grant);
            assert!(
                b.tree().nodes().any(
                    |n| n.kind == NodeKind::Banner && n.id.key("banner") == Some("save-failed")
                )
            );
            assert!(!checked(b, &tool));
            let model = b.model().general;
            assert!(!model.mcp_tool_is_allowed("select_layout"));
            assert!(model.mcp_tool_is_allowed("list_windows"));
            b.observe(|app| {
                let policy = wanted_policy(app.config(), &loc).unwrap();
                assert!(!policy.permits_name("select_layout"));
                assert!(policy.permits_name("list_windows"));
            });
            assert!(!checked(b, &tool));
        });
        assert_eq!(b.saved(), before);
        let fresh = open();
        assert_eq!(fresh.saved(), before);
        assert!(fresh.model().general.mcp_tool_is_allowed("select_layout"));
    }
}

#[test]
fn restoring_agents_saves_only_agent_defaults() {
    use tessera_settings::McpMode;
    use tessera_ui::preferences::pages::dialogs::confirm_button_id;

    running().with_restart(SECTION, |b, open| {
        let restore = one(b, "restore-page");
        let layout_cycle = b.model().layouts.active_cycle;
        press(b, restore.clone());
        let confirm = confirm_button_id(&b.tree().root().id);
        press(b, confirm);
        let fresh = restart(b, open);
        let model = fresh.model();
        assert!(!model.general.mcp_enabled);
        assert_eq!(model.general.mcp_mode, McpMode::ReadOnly);
        assert!(model.general.mcp_allows_every_tool());
        assert_eq!(model.layouts.active_cycle, layout_cycle);
        assert!(!fresh.tree().get(&restore).unwrap().enabled);
    });
}

#[test]
fn agents() {
    running().exercise(SECTION, Bench::check_window_states);
    running().with_restart(SECTION, refused_permissions);
    running().with_restart(SECTION, |b, open| {
        let switch = b
            .tree()
            .nodes()
            .find(|n| {
                n.kind == NodeKind::Switch && n.id.key("row") == Some(ControlId::McpEnabled.id())
            })
            .unwrap()
            .id
            .clone();
        for on in [false, true] {
            let fresh = change(b, open, &switch, Edit::Toggle(on));
            assert_eq!(checked(b, &switch), on);
            assert_eq!(checked(&fresh, &switch), on);
        }
        let unknown = one(b, "remove");
        assert_eq!(unknown.key("remove"), Some("obsolete"));
        let mut driven = std::collections::BTreeSet::new();
        for subject in ["windows", "layouts", "places", "settings"] {
            let levels: Vec<_> = ids(b, "level")
                .into_iter()
                .filter(|id| id.key("row") == Some(subject) && id.key("level").is_some())
                .collect();
            assert_eq!(levels.len(), 3);
            // End at full access so the next subject can safely lose all its grants.
            for key in ["change", "none", "see", "change"] {
                let id = levels
                    .iter()
                    .find(|id| id.key("level") == Some(key))
                    .unwrap();
                if checked(b, id) {
                    continue;
                }
                let fresh = change(b, open, id, Edit::Press);
                assert!(checked(b, id) && checked(&fresh, id), "{id}");
                assert!(fresh.tree().get(&unknown).is_some());
            }
            let title = ids(b, "title")
                .into_iter()
                .find(|id| id.key("row") == Some(subject))
                .unwrap();
            press(b, title.clone());
            assert!(checked(b, &title));
            for id in ids(b, "tool") {
                let name = id.key("tool").unwrap().to_owned();
                if !driven.insert(name) {
                    continue;
                }
                let initial = checked(b, &id);
                for on in [!initial, initial] {
                    let fresh = change(b, open, &id, Edit::Toggle(on));
                    assert_eq!(checked(b, &id), on, "{id}");
                    assert_eq!(
                        fresh
                            .model()
                            .general
                            .mcp_tool_is_allowed(id.key("tool").unwrap()),
                        on,
                        "{id}"
                    );
                }
            }
            press(b, title.clone());
            assert!(!checked(b, &title));
        }
        let workspaces = b
            .model()
            .general
            .workspace_assignments_unsupported
            .is_none();
        let expected: std::collections::BTreeSet<_> = tessera_mcp::policy::grants()
            .filter(|g| workspaces || !g.needs_workspaces)
            .map(|g| g.name.to_owned())
            .collect();
        assert_eq!(driven, expected);
        let fresh = change(b, open, &unknown, Edit::Press);
        assert!(ids(b, "remove").is_empty() && ids(&fresh, "remove").is_empty());
    });
}

fn copy(b: &mut Bench) {
    let command = one(b, "command");
    let shown = b.tree().get(&command).unwrap().state.clone();
    click(b, "copy");
    let text = b.take_copy();
    assert!(!text.is_empty());
    assert_eq!(shown, NodeState::Text(text));
}

#[test]
fn connection() {
    running().with_restart(SECTION, |b, open| {
        let before = b.saved();
        click(b, "connect");
        click(b, "close");
        one(b, "connect");
        click(b, "connect");
        let clients = ids(b, "client");
        let mut formats = std::collections::BTreeSet::new();
        assert_eq!(clients.len(), 4);
        for client in clients {
            press(b, client.clone());
            assert!(checked(b, &client));
            copy(b);
            for format in ids(b, "format")
                .into_iter()
                .filter(|id| id.key("format").is_some())
            {
                formats.insert(format.key("format").unwrap().to_owned());
                press(b, format.clone());
                assert!(checked(b, &format));
                copy(b);
                assert_eq!(b.saved(), before);
                restart(b, open);
            }
            assert_eq!(b.saved(), before);
            assert!(ids(&restart(b, open), "client").is_empty());
        }
        b.observe(|app| {
            assert_eq!(formats.len(), 2);
            let mut log = tessera_app::wiring::preferences_model(app)
                .general
                .agent_activity;
            log.joins += 1;
            log.latest = "Fixture".into();
            log.agents.push(Agent {
                name: "Fixture".into(),
                connected: true,
                seen: Instant::now(),
            });
            app.set_agent_activity(log);
        });
        let wait = one(b, "wait");
        assert!(
            b.tree()
                .get(&wait)
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .resolve(&tessera_i18n::Localizer::with_locale("en"))
                .contains("Fixture")
        );
        click(b, "done");
        one(b, "connect");
        assert_eq!(before, b.saved());
        assert!(
            restart(b, open)
                .model()
                .general
                .agent_activity
                .agents
                .is_empty()
        );
    });
}

fn click(b: &mut Bench, key: &str) {
    let id = one(b, key);
    press(b, id);
}

#[test]
fn listener_retry() {
    running().with_restart(SECTION, |b, open| {
        b.observe(|app| {
            app.set_mcp_listener(McpListenerState::Failed, Some("fixture failed".into()))
        });
        assert!(ids(b, "connect").is_empty());
        assert!(b.tree().nodes().any(|n| n.text
            == Some(tessera_ui::toolkit::component::TextRef::verbatim(
                "fixture failed".to_owned()
            ))));
        let fresh = restart(b, open);
        assert!(fresh.model().general.mcp_enabled);
        assert!(ids(&fresh, "retry").is_empty());
        click(b, "retry");
        b.observe(|app| {
            assert!(app.take_mcp_retry_request());
            app.set_mcp_listener(McpListenerState::Running, None);
        });
        assert!(ids(b, "retry").is_empty());
        one(b, "connect");
        one(&restart(b, open), "connect");
    });
}

#[test]
fn history_and_undo() {
    use tessera_app::control::{ControlJob, PendingOps};
    use tessera_control::{AgentRequest, CONFIRM_DEADLINE, Request};
    use tessera_core::{Command, layout::LayoutId};
    running().with_restart(SECTION, |b, open| {
        let mut ops = PendingOps::default();
        let before = b.model().selected_layout;
        assert_ne!(before, LayoutId::Wide);
        let (reply, _receiver) = tokio::sync::oneshot::channel();
        b.observe(|app| {
            ops.submit(
                app,
                &|tool| tool == "select_layout",
                ControlJob {
                    number: Some(7),
                    request: Request::Agent(AgentRequest::Mutate {
                        tool: "select_layout",
                        command: Command::SelectLayout(LayoutId::Wide),
                    }),
                    deadline: CONFIRM_DEADLINE,
                    reply,
                },
                Instant::now(),
            );
            let mut log = tessera_core::mcp::activity::AgentActivity::default();
            for (number, result) in [(7, ActionResult::Done), (8, ActionResult::Refused)] {
                log.actions.push(Action {
                    number,
                    agent: "Fixture".into(),
                    permission: "select_layout",
                    result,
                    at: Instant::now(),
                });
            }
            app.set_agent_activity(log);
        });
        assert_eq!(b.model().selected_layout, LayoutId::Wide);
        assert_eq!(b.model().general.agent_undo, AgentUndo::Ready(Some(7)));
        let undo = undo_id(&content());
        for undone in [false, true] {
            if undone {
                press(b, undo.clone());
                b.observe(|app| {
                    assert!(app.take_undo_agent_request());
                    ops.undo_last_arrangement(app);
                });
                assert_eq!(b.model().general.agent_undo, AgentUndo::Undone(Some(7)));
                assert!(b.tree().get(&undo).is_none());
                one(b, "undone");
                assert_eq!(b.model().selected_layout, before);
            }
            let bytes = b.saved();
            click(b, "see-all");
            let rows = ids(b, "result");
            assert_eq!(rows.len(), 2);
            for id in rows {
                let key = match id.key("action") {
                    Some("7") if undone => "ui-mcp-undone",
                    Some("7") => "ui-mcp-done",
                    Some("8") => "ui-mcp-refused",
                    _ => panic!("unexpected row {id}"),
                };
                assert_eq!(
                    b.tree().get(&id).unwrap().text,
                    Some(tessera_ui::toolkit::component::TextRef::new(
                        tessera_i18n::Message::from_bundle(key)
                    ))
                );
            }
            click(b, "close");
            assert_eq!(bytes, b.saved());
            let fresh = restart(b, open);
            assert!(ids(&fresh, "see-all").is_empty());
            assert!(fresh.tree().get(&undo).is_none());
            if undone {
                assert_eq!(fresh.model().selected_layout, before);
            }
        }
    });
}
