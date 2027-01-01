// SPDX-License-Identifier: Elastic-2.0
//! The AI agents page: the section in the Pro group, the permission and its mode, what the
//! agent sees of the tools, the row that names the scope in force, and the state machine
//! behind its inputs.

use std::{cell::RefCell, rc::Rc};
use tessera_core::mcp::activity::{Action, ActionResult, AgentUndo};
use tessera_i18n::Localizer;
use tessera_pro::access::{FeatureAccess, ProStatus};
use tessera_pro::preferences::agents::{self, SECTION};
use tessera_pro::preferences::agents_pane::AgentsPaneModel;
use tessera_pro::preferences::agents_state::AgentsPageState;
use tessera_settings::McpMode;
use tessera_ui::Platform;
use tessera_ui::extension::set_page_state;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::dialogs::{CANCEL_KEY, confirm_button_id};
use tessera_ui::preferences::pages::driver::{Follow, PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::pages::rows::is_form_list;
use tessera_ui::preferences::pages::unsaved::TakenBack;
use tessera_ui::preferences::window_controller::{
    WindowCommand, WindowController, WindowInput, restore_button, restore_help,
};
use tessera_ui::preferences::{
    ChangeFailure, McpListenerState, McpToolRow, PreferencesChange, PreferencesModel, SessionTerms,
    WindowSession,
};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, TextRef, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Compact;
use tessera_ui::view_model::SettingsRequest;

use crate::{pro_window::UnitProfile, registered};

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

/// A licensed model whose agent may see `allowed` of two tools in `mode`.
pub(super) fn model(locale: &str, mode: McpMode, allowed: &[&str]) -> PreferencesModel {
    tessera_pro::i18n::register();
    let mut model = PreferencesModel::new(&Localizer::with_locale(locale));
    tessera_pro::preferences::set_access(
        &mut model,
        &FeatureAccess::offered(ProStatus::Licensed { holder: None }),
    );
    let general = &mut model.general;
    general.mcp_enabled = true;
    general.mcp_listener = McpListenerState::Running;
    general.mcp_mode = mode;
    general.mcp_tools = [("list_windows", false), ("focus_window", true)]
        .into_iter()
        .map(|(name, mutates)| McpToolRow {
            name: name.to_owned(),
            mutates,
        })
        .collect();
    general.mcp_allowed_tools = allowed
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>()
        .into();
    model
}

fn state_of(model: PreferencesModel) -> AgentsPageState {
    AgentsPageState::new(content(), Rc::new(move || model.clone())).expect("the page builds")
}

fn tree_in(mode: McpMode, allowed: &[&str]) -> Tree {
    state_of(model("en", mode, allowed)).tree().clone()
}

fn agents_window(model: PreferencesModel) -> (WindowController, Rc<RefCell<PreferencesModel>>) {
    registered();
    let window = NodeId::root(Surface::Preferences).child("window");
    let localizer = Rc::new(model.localizer());
    let model = Rc::new(RefCell::new(model));
    let read = Rc::clone(&model);
    let session = WindowSession::new(
        Rc::clone(&localizer),
        Rc::new(|_| Ok(())),
        Rc::new(move || read.borrow().clone()),
        NoticesState::new(window.clone(), content(), true, false),
    )
    .with_sections(tessera_pro::preferences::pages());
    let mut controller =
        WindowController::sharing(session.shared_notices(), SessionTerms::default(), localizer)
            .with_pages(Box::new(PageSet::<UnitProfile>::new(
                session,
                window,
                content(),
            )));
    controller.handle(
        WindowInput::Open {
            page: Some(SECTION.id().into()),
        },
        &mut Vec::new(),
    );
    assert_eq!(controller.shown(), SECTION);
    (controller, model)
}

#[rstest::rstest]
#[case::defaults(false, McpMode::ReadOnly, &[], false)]
#[case::switch(true, McpMode::ReadOnly, &[], true)]
#[case::permission_mode(false, McpMode::Control, &[], true)]
#[case::permission_subject(false, McpMode::ReadOnly, &["list_windows"], true)]
fn the_agents_restore_footer_follows_the_saved_settings(
    #[case] enabled: bool,
    #[case] mode: McpMode,
    #[case] allowed: &[&str],
    #[case] can_restore: bool,
) {
    let mut snapshot = model("en", mode, allowed);
    snapshot.general.mcp_enabled = enabled;
    let (mut window, _) = agents_window(snapshot);
    let page = window.finished_page().expect("the Agents page is open");
    let root = page.root();
    let foot = root.children.last().expect("the page ends in its footer");
    let restore = restore_button(&root.id);
    let button = page
        .get(&restore)
        .expect("the Agents page declares Restore this page");
    let last: Vec<_> = foot.children.iter().map(|child| &child.id).collect();
    assert_eq!(last, [&restore_help(&root.id), &restore]);
    assert_eq!(button.enabled, can_restore);
    let mut host = Vec::new();
    window.handle(WindowInput::Edit(restore, Edit::Press), &mut host);
    assert_eq!(window.question().is_some(), can_restore);
}

#[test]
fn restoring_agents_names_the_changes_and_can_be_cancelled_or_undone() {
    use PreferencesChange::{SetMcpEnabled, SetMcpPermissions};

    let (mut window, snapshot) = agents_window(model("en", McpMode::Control, &["focus_window"]));
    let restore = restore_button(&agents::page_id(&content()));
    let mut host = Vec::new();
    window.handle(WindowInput::Edit(restore.clone(), Edit::Press), &mut host);
    let question = window
        .question()
        .expect("the restore question opens")
        .root();
    let text = question.children[0]
        .text
        .as_ref()
        .unwrap()
        .resolve(&snapshot.borrow().localizer());
    for words in [
        "Allow agents to connect",
        "Control",
        "Read only",
        "1 tool allowed",
    ] {
        assert!(text.contains(words), "missing {words:?} in {text:?}");
    }
    let cancel = question.id.child(CANCEL_KEY);
    let confirm = confirm_button_id(&question.id);
    window.handle(WindowInput::Edit(cancel, Edit::Press), &mut host);
    assert!(window.question().is_none());
    assert!(
        !host
            .iter()
            .any(|command| matches!(command, WindowCommand::Submit(_)))
    );
    window.handle(WindowInput::Edit(restore.clone(), Edit::Press), &mut host);
    window.handle(WindowInput::Edit(confirm, Edit::Press), &mut host);
    let answer = |window: &mut WindowController, host: &mut Vec<WindowCommand>| {
        let mut changes = Vec::new();
        loop {
            let change = host.drain(..).find_map(|command| match command {
                WindowCommand::Submit(change) => Some(change),
                _ => None,
            });
            let Some(change) = change else { break };
            let mut model = snapshot.borrow_mut();
            match &change {
                SetMcpEnabled(enabled) => model.general.mcp_enabled = *enabled,
                SetMcpPermissions { mode, tools } => {
                    model.general.mcp_mode = *mode;
                    model.general.mcp_allowed_tools = tools.clone().into();
                }
                other => panic!("restoring the Agents page changed {other:?}"),
            }
            drop(model);
            changes.push(change.clone());
            window.handle(WindowInput::ChangeAnswered(change, Ok(())), host);
        }
        assert_eq!(changes.len(), 2, "{changes:?}");
        changes
    };
    let restored = answer(&mut window, &mut host);
    assert!(restored.contains(&SetMcpEnabled(false)));
    assert!(restored.contains(&SetMcpPermissions {
        mode: McpMode::ReadOnly,
        tools: vec![]
    }));
    assert!(
        !window
            .finished_page()
            .unwrap()
            .get(&restore)
            .unwrap()
            .enabled
    );
    window.handle(WindowInput::Undo, &mut host);
    let undone = answer(&mut window, &mut host);
    assert!(undone.contains(&SetMcpEnabled(true)));
    assert!(undone.contains(&SetMcpPermissions {
        mode: McpMode::Control,
        tools: vec!["focus_window".into()]
    }));
}
#[test]
fn the_section_sits_in_the_pro_group_after_sync() {
    registered();
    assert_eq!(SECTION.id(), "agents");
    assert_eq!(SECTION.group(), tessera_pro::preferences::GROUP);
    assert_eq!(SectionId::by_slug("agents"), Some(SECTION));
    let all = SectionId::all();
    let sync = all
        .iter()
        .position(|s| *s == tessera_pro::preferences::sync::SECTION)
        .unwrap();
    assert_eq!(all[sync + 1], SECTION);
}

#[test]
fn the_page_follows_the_listener() {
    let state = state_of(model("en", McpMode::Control, &[]));
    assert_eq!(state.follows(), Follow::Listener);
    assert_eq!(PreferencesPage::section(&state), SECTION);
}

/// The MCP switch of the page and whether it shows on.
fn mcp_switch(tree: &Tree) -> (NodeId, bool) {
    tree.nodes()
        .find_map(|node| match node.state {
            NodeState::Checked(on) if node.id.key("row") == Some(ControlId::McpEnabled.id()) => {
                Some((node.id.clone(), on))
            }
            _ => None,
        })
        .expect("the switch is declared")
}

/// A listener that could not start keeps the switch where the user left it, so "off" is a
/// possible press, and the reason stands under its row until the listener runs or is off.
#[test]
fn a_failed_start_shows_the_stored_switch_and_the_reason_under_it() {
    let reason = "the MCP listener could not start: in use";
    let mut failed = model("en", McpMode::Control, &[]);
    failed.general.mcp_listener = McpListenerState::Failed;
    failed.general.mcp_listener_failure = Some(reason.to_owned());
    let shows_reason = |tree: &Tree| {
        tree.nodes().any(|node| {
            node.id.key("note") == Some("application.mcp-status")
                && node.text == Some(TextRef::verbatim(reason.to_owned()))
        })
    };
    let mut state = state_of(failed);
    let (switch, on) = mcp_switch(state.tree());
    assert!(on);
    assert!(shows_reason(state.tree()));
    let effects = state
        .handle_event(&switch, Edit::Toggle(false))
        .expect("a bound control");
    assert!(
        effects.contains(&PageEffect::Submit(PreferencesChange::SetMcpEnabled(false))),
        "{effects:?}"
    );

    let running = state_of(model("en", McpMode::Control, &[]));
    assert!(!shows_reason(running.tree()));
}

#[test]
fn the_switch_keeps_a_value_that_could_not_be_saved() {
    let mut state = state_of(model("en", McpMode::Control, &[]));
    let (switch, _) = mcp_switch(state.tree());
    state
        .handle_event(&switch, Edit::Toggle(false))
        .expect("a bound control");
    let not_saved = ChangeFailure::NotSaved {
        message: "disk full".to_owned(),
        detail: "no space left".to_owned(),
    };
    state.change_answered(&PreferencesChange::SetMcpEnabled(false), &Err(not_saved));
    state.session_changed();
    assert!(!mcp_switch(state.tree()).1);
}

/// The page with its switch turned off, which the session could not write.
fn unsaved_off() -> (AgentsPageState, NodeId) {
    let mut state = state_of(model("en", McpMode::Control, &[]));
    let (switch, _) = mcp_switch(state.tree());
    state
        .handle_event(&switch, Edit::Toggle(false))
        .expect("a bound control");
    let not_saved = ChangeFailure::NotSaved {
        message: "disk full".to_owned(),
        detail: "no space left".to_owned(),
    };
    state.change_answered(&PreferencesChange::SetMcpEnabled(false), &Err(not_saved));
    assert!(!mcp_switch(state.tree()).1);
    (state, switch)
}

#[test]
fn a_refused_retry_shows_the_value_of_the_session_again() {
    let (mut state, _) = unsaved_off();
    let refused = ChangeFailure::Rejected("no".to_owned());
    state.change_answered(&PreferencesChange::SetMcpEnabled(false), &Err(refused));
    assert!(mcp_switch(state.tree()).1);
}

#[test]
fn escape_drops_a_value_that_could_not_be_saved() {
    let (mut state, switch) = unsaved_off();
    let effects = state.handle_escape();
    assert_eq!(
        effects,
        [
            PageEffect::Realize,
            PageEffect::RefreshControl(switch),
            // The window does not ask for it again.
            PageEffect::TakenBack(TakenBack {
                change: PreferencesChange::SetMcpEnabled(false),
                left: None,
            }),
        ]
    );
    assert!(mcp_switch(state.tree()).1);
}

#[test]
fn a_new_language_keeps_a_value_that_could_not_be_saved() {
    let (mut state, _) = unsaved_off();
    assert!(state.retext(&Rc::new(Localizer::with_locale("de"))));
    assert!(!mcp_switch(state.tree()).1);
}

#[test]
fn connection_sheet() {
    let mut model = model("en", McpMode::Control, &[]);
    let pane = AgentsPaneModel {
        program: "/My Apps/tessera".into(),
    };
    set_page_state(&mut model, SECTION, &pane);
    let mut state = state_of(model);
    let button = agents::page_id(&content())
        .keyed("group", "ui-mcp-permission-title")
        .child("card")
        .keyed("row", "connect")
        .child("connect");
    state.handle_event(&button, Edit::Press).unwrap();
    assert_eq!(
        state.focus_return().unwrap().key("client"),
        Some("claude-code")
    );
    for key in ["claude-code", "codex", "claude-desktop", "other"] {
        let id = state
            .dialog()
            .unwrap()
            .nodes()
            .find(|n| n.id.key("client") == Some(key))
            .unwrap()
            .id
            .clone();
        state.handle_event(&id, Edit::Press).unwrap();
        let tree = state.dialog().unwrap();
        let wait = tree.nodes().find(|n| n.id.name() == Some("wait")).unwrap();
        let text = wait
            .text
            .as_ref()
            .unwrap()
            .resolve(&Localizer::with_locale("en"));
        assert_eq!(
            text.contains("mcp list"),
            matches!(key, "claude-code" | "codex")
        );
        assert!(!tree.nodes().any(|n| n.id.name() == Some("check")));
        let copy = tree
            .nodes()
            .find(|n| n.id.name() == Some("copy"))
            .unwrap()
            .id
            .clone();
        let command = tree
            .nodes()
            .find(|n| n.id.name() == Some("command"))
            .unwrap();
        assert!(command.selectable);
        let shown = command.state.clone();
        let effects = state.handle_event(&copy, Edit::Press).unwrap();
        assert!(effects.iter().any(|e|matches!(e,PageEffect::Settings(SettingsRequest::Copy(request)) if shown==NodeState::Text(request.text.clone()))));
    }
    state.handle_escape();
    assert!(state.dialog().is_none());
    assert_eq!(state.focus_return(), Some(button));
}

/// The program and the arguments an agent application reads from the copied JSON.
fn server_of(json: &str) -> (String, Vec<String>) {
    let json: serde_json::Value = serde_json::from_str(json).expect("the text is JSON");
    let server = &json["mcpServers"]["tessera"];
    (
        server["command"].as_str().unwrap().to_owned(),
        serde_json::from_value(server["args"].clone()).unwrap(),
    )
}

/// An application started from the desktop has the search path of the desktop, which on macOS
/// never holds Tessera; a Linux package keeps the bare name, which survives an update.
#[test]
fn the_command_is_the_bare_name_only_where_an_application_finds_it() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("tessera");
    std::fs::write(&program, "").unwrap();
    let full = program.to_str().unwrap();
    let here = Some(dir.path().as_os_str());
    for (platform, path, expected) in [
        (Platform::Linux, here, "tessera"),
        (
            Platform::Linux,
            Some(std::ffi::OsStr::new("/nowhere")),
            full,
        ),
        (Platform::Linux, None, full),
        (Platform::MacOs, here, full),
    ] {
        assert_eq!(
            AgentsPaneModel::of(Some(platform), Some(&program), path).program,
            expected,
            "{platform:?} {path:?}"
        );
    }
}

#[test]
fn a_program_path_is_escaped_in_both_texts() {
    let pane = AgentsPaneModel {
        program: r#"/My "Apps"/it's/tessera"#.to_owned(),
    };
    assert_eq!(server_of(&pane.json()).0, pane.program);
    assert_eq!(pane.cli(), r#"'/My "Apps"/it'\''s/tessera' mcp"#);
}

#[test]
fn the_revert_row_keeps_its_button_beside_its_copy() {
    let mut m = model("en", McpMode::ReadOnly, &[]);
    m.general.agent_undo = AgentUndo::Ready(None);
    let tree = state_of(m).tree().clone();
    let row = agents::page_id(&content())
        .keyed("group", "ui-mcp-activity-title")
        .child("card")
        .keyed("row", "undo");
    let row = tree.get(&row).expect("the revert row is declared");
    assert_eq!(row.kind, NodeKind::ListRow);
    assert_eq!(row.layout.compact, Compact::Keep);
    assert_eq!(
        row.children[0].layout.gap,
        Some(tessera_ui::toolkit::names::Spacing::RowDescription)
    );
}

#[test]
fn agents_connected_and_away() {
    for connected in [true, false] {
        let mut m = model("en", McpMode::ReadOnly, &[]);
        m.general
            .agent_activity
            .agents
            .push(tessera_core::mcp::activity::Agent {
                name: "<Agent>".into(),
                seen: std::time::Instant::now(),
                connected,
            });
        let state = state_of(m);
        let row = state
            .tree()
            .nodes()
            .find(|n| {
                n.id.key("row") == Some("connect")
                    && n.id.name() == Some(if connected { "title" } else { "description" })
            })
            .unwrap();
        assert!(
            row.text
                .as_ref()
                .unwrap()
                .resolve(&tessera_i18n::Localizer::with_locale("en"))
                .contains("<Agent>")
        );
    }
}

#[test]
fn agents_show_only_known_state() {
    let tree = tree_in(McpMode::ReadOnly, &[]);
    assert_eq!(
        tree.nodes()
            .filter(|n| n.id.key("level").is_some() && n.kind == NodeKind::Chip)
            .count(),
        12
    );
    let loc = Localizer::with_locale("en");
    for listener in [
        McpListenerState::Stopped,
        McpListenerState::Running,
        McpListenerState::Failed,
    ] {
        let mut m = model("en", McpMode::ReadOnly, &[]);
        m.general.mcp_enabled = listener != McpListenerState::Stopped;
        m.general.mcp_listener = listener;
        if listener == McpListenerState::Failed {
            m.general.mcp_listener_failure = Some("in use".into());
        }
        let state = state_of(m);
        let tree = state.tree();
        assert!(state.dialog().is_none(), "{listener:?}");
        for node in tree.nodes() {
            let id = &node.id;
            // No handshake dialog, undo details, counts or history in an empty session.
            assert!(
                id.key("group") != Some("ui-mcp-activity-title")
                    && !matches!(id.key("row"), Some("undo" | "activity"))
                    && !matches!(
                        id.name(),
                        Some("wait" | "undone" | "see-all" | "undo-last-agent-action")
                    )
                    && !matches!(id.key("sheet"), Some("connect-agent" | "agent-activity"))
                    && id.key("action").is_none(),
                "{listener:?} unexpectedly shows {id}"
            );
        }

        let row = agents::page_id(&content())
            .keyed("group", "ui-mcp-permission-title")
            .child("card")
            .keyed("row", "connect");
        if listener == McpListenerState::Running {
            // With no reports there is no name, last-seen time or attribution.
            for (id, key) in [
                (row.child("copy").child("title"), "ui-mcp-none-connected"),
                (row.child("copy").child("description"), "ui-mcp-choose"),
                (row.child("connect"), "ui-mcp-connect-button"),
            ] {
                let text = tree.get(&id).unwrap().text.as_ref().unwrap();
                assert_eq!(text.resolve(&loc), loc.text(key), "{id}");
            }
        } else {
            assert!(
                !tree.nodes().any(|n| n.id.key("row") == Some("connect")),
                "{listener:?}"
            );
        }
    }
}

#[test]
fn agents_level_keeps_unknown_names_and_enables_batch() {
    let mut state = state_of(model("en", McpMode::ReadOnly, &["list_windows", "old"]));
    let row = agents::page_id(&content())
        .keyed("group", "ui-mcp-tools-title")
        .child("card")
        .keyed("row", "windows");
    let level = |key: &str| row.child("level").keyed("level", key);
    let effects = state.handle_event(&level("none"), Edit::Press).unwrap();
    assert!(!effects.iter().any(|e| matches!(e, PageEffect::Submit(_))));
    let effects = state.handle_event(&level("change"), Edit::Press).unwrap();
    assert!(effects.iter().any(|e|matches!(e,PageEffect::Submit(PreferencesChange::SetMcpPermissions{mode:McpMode::Control,tools}) if tools.iter().any(|t|t=="old")&&tools.iter().any(|t|t=="apply_batch"))));
    state
        .handle_event(&row.child("copy").child("title"), Edit::Press)
        .unwrap();
    assert!(
        state
            .tree()
            .nodes()
            .any(|n| n.id.key("tool") == Some("focus_window"))
    );
    let toggle = agents::page_id(&content())
        .keyed("group", "ui-mcp-tools-title")
        .child("card")
        .keyed("actions", "windows")
        .keyed("row", "focus_window")
        .keyed("tool", "focus_window");
    assert_eq!(
        state
            .tree()
            .get(&row.child("copy").child("title"))
            .unwrap()
            .state,
        NodeState::Checked(true)
    );
    let effects = state.handle_event(&toggle, Edit::Toggle(false)).unwrap();
    assert!(!effects.iter().any(|e| matches!(e, PageEffect::Submit(_))));
}

#[test]
fn agents_approved_permissions() {
    let loc = Localizer::with_locale("en");
    let mut m = model("en", McpMode::ReadOnly, &[]);
    m.general.mcp_enabled = false;
    m.general.mcp_listener = McpListenerState::Stopped;
    let state = state_of(m);
    let tree = state.tree();
    let group = agents::page_id(&content()).keyed("group", "ui-mcp-tools-title");
    let text = |id: &NodeId| tree.get(id).unwrap().text.as_ref().unwrap().resolve(&loc);
    assert_eq!(tree.get(&group).unwrap().look, Look::Headed);
    assert_eq!(text(&group), "What an agent may do");
    assert_eq!(
        text(&group.child("result")),
        "Once on, an agent sees these subjects and changes nothing."
    );
    for (key, detail) in [
        ("windows", "Sees which ones are open, without titles."),
        ("layouts", "Sees the current layout and the presets."),
        ("places", "Sees which ones exist."),
        ("settings", "Sees your rules and preferences."),
    ] {
        let copy = group.child("card").keyed("row", key).child("copy");
        assert_eq!(
            tree.get(&copy.child("title")).unwrap().look,
            Look::Borderless
        );
        assert_eq!(text(&copy.child("description")), detail);
    }
    let words = tree
        .nodes()
        .filter_map(|n| n.text.as_ref().map(|t| t.resolve(&loc)))
        .collect::<Vec<_>>();
    for expected in [
        "Allow agents to connect",
        "Off: no agent can reach Tessera.",
    ] {
        assert!(words.iter().any(|w| w == expected), "{expected}");
    }
    let mixed = tree_in(McpMode::Control, &["focus_window"]);
    let summary = mixed
        .get(&group.child("result"))
        .unwrap()
        .text
        .as_ref()
        .unwrap()
        .resolve(&loc);
    assert!(summary.starts_with("An agent sees and changes: windows."));
    assert!(summary.ends_with("With exceptions: windows."));
}

#[test]
fn agents_layout_invariants() {
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::layout::{Direction, Size, TranslationTable, Viewport, solve};
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui_test_support::test_support::TestTable;
    let tree = tree_in(McpMode::Control, &[]);
    for (width, dark) in [(430, false), (430, true), (1120, false), (1120, true)] {
        let drawn = DrawnValues::DEFAULT;
        let (track, fill, _) = drawn.levels();
        assert!(
            tessera_ui::wcag::contrast_ratio(
                track.srgb(dark).map(f64::from),
                fill.srgb(dark).map(f64::from)
            ) >= 3.0
        );
        let viewport = Viewport {
            size: Size {
                width,
                height: 4000,
            },
            compact: width == 430,
        };
        let frames = solve(
            &tree,
            &TestTable,
            viewport,
            Direction::Ltr,
            &drawn,
            |_, room| Size {
                width: room.min(84),
                height: 24,
            },
        );
        let chips = frames
            .iter()
            .filter(|f| f.id.key("level").is_some())
            .collect::<Vec<_>>();
        assert_eq!(chips.len(), 12);
        for (i, chip) in chips.iter().enumerate() {
            let a = chip.rect;
            assert!(
                a.width > 0 && a.height > 0 && a.x + a.width <= width,
                "{a:?}"
            );
            for other in &chips[i + 1..] {
                let b = other.rect;
                assert!(
                    a.x + a.width <= b.x
                        || b.x + b.width <= a.x
                        || a.y + a.height <= b.y
                        || b.y + b.height <= a.y,
                    "{a:?} overlaps {b:?}"
                );
            }
        }
        let result = frames
            .iter()
            .find(|f| f.id.name() == Some("result"))
            .unwrap()
            .rect;
        let rect = |id: &NodeId| frames.iter().find(|f| &f.id == id).unwrap().rect;
        let card = agents::page_id(&content())
            .keyed("group", "ui-mcp-tools-title")
            .child("card");
        assert_eq!(
            rect(&card).y,
            result.y + result.height + TestTable.spacing(Spacing::Related)
        );
        for subject in ["windows", "layouts", "places", "settings"] {
            let copy = card.keyed("row", subject).child("copy");
            let title = copy.child("title");
            assert!(
                tree.get(&title).unwrap().layout.flush,
                "{subject} title inherits native button padding"
            );
            assert_eq!(
                rect(&title).x,
                rect(&copy.child("description")).x,
                "{subject}"
            );
        }
        assert!(result.width > 0 && result.x + result.width <= width);
        assert!(chips.iter().all(|f| result.y + result.height <= f.rect.y));
    }
}

#[test]
fn agents_active_badge_follows_listener() {
    use tessera_ui::preferences::pages::shell::section_badges;
    registered();
    let mut model = model("en", McpMode::ReadOnly, &[]);
    assert!(section_badges(&model).contains_key(&SECTION));
    model.general.mcp_listener = McpListenerState::Failed;
    assert!(!section_badges(&model).contains_key(&SECTION));
}

#[test]
fn agents_undo_follows_session_even_when_off() {
    use std::cell::RefCell;
    let mut m = model("en", McpMode::ReadOnly, &[]);
    m.general.agent_undo = AgentUndo::Ready(None);
    m.general.mcp_listener = McpListenerState::Stopped;
    m.general.mcp_enabled = false;
    let snapshot = Rc::new(RefCell::new(m));
    let read = Rc::clone(&snapshot);
    let mut state =
        AgentsPageState::new(content(), Rc::new(move || read.borrow().clone())).unwrap();
    let undo = agents::undo_id(&content());
    state.handle_event(&undo, Edit::Press).unwrap();

    state.change_answered(&PreferencesChange::UndoLastAgentAction, &Ok(()));
    assert!(state.tree().get(&undo).is_some());
    snapshot.borrow_mut().general.agent_undo = AgentUndo::Undone(None);
    state.session_changed();
    assert_eq!(state.focus_return().unwrap().name(), Some("undone"));
    snapshot.borrow_mut().general.agent_undo = AgentUndo::Ready(Some(7));
    state.session_changed();
    assert!(state.tree().get(&undo).is_some());
}

#[test]
fn agents_no_heading_without_rows() {
    use tessera_ui::toolkit::component::HeadingLevel;
    for listener in [
        McpListenerState::Stopped,
        McpListenerState::Running,
        McpListenerState::Failed,
    ] {
        for undo in [
            AgentUndo::Empty,
            AgentUndo::Ready(Some(7)),
            AgentUndo::Undone(Some(7)),
        ] {
            for connected in [true, false] {
                for recent in [true, false] {
                    for unknown in [false, true] {
                        let names: &[&str] = if unknown {
                            &["list_windows", "obsolete"]
                        } else {
                            &["list_windows"]
                        };
                        let mut m = model("en", McpMode::ReadOnly, names);
                        m.general.mcp_enabled = listener != McpListenerState::Stopped;
                        m.general.mcp_listener = listener;
                        m.general.agent_undo = undo;
                        if recent {
                            m.general.agent_activity.actions.push(action());
                        }
                        if connected {
                            m.general.agent_activity.agents.push(
                                tessera_core::mcp::activity::Agent {
                                    name: "Client".into(),
                                    connected: true,
                                    seen: std::time::Instant::now(),
                                },
                            );
                        }
                        let state = state_of(m);
                        let tree = state.tree();
                        let has_group =
                            |key: &str| tree.nodes().any(|n| n.id.key("group") == Some(key));
                        assert_eq!(
                            has_group("ui-mcp-activity-title"),
                            undo != AgentUndo::Empty || recent
                        );
                        assert_eq!(has_group("ui-mcp-unknown-title"), unknown);
                        for card in tree.nodes().filter(|n| n.kind == NodeKind::Card) {
                            assert!(!is_form_list(card), "{}", card.id);
                        }
                        assert!(has_group("ui-mcp-tools-title"));
                        for heading in tree
                            .nodes()
                            .filter(|n| n.heading == Some(HeadingLevel::Two))
                        {
                            assert!(
                                tree.nodes().any(|row| row.id.is_under(&heading.id)
                                    && row.kind == NodeKind::ListRow),
                                "empty group {} with {listener:?}",
                                heading.id
                            );
                        }
                    }
                }
            }
        }
    }
}
fn action() -> Action {
    Action {
        agent: "Client".into(),
        permission: "list_windows",
        number: 7,
        result: ActionResult::Refused,
        at: std::time::Instant::now(),
    }
}
#[test]
fn agents_activity_sheet_stays_open() {
    let mut m = model("en", McpMode::ReadOnly, &[]);
    m.general.agent_activity.actions.push(action());
    let snapshot = Rc::new(std::cell::RefCell::new(m));
    let read = Rc::clone(&snapshot);
    let mut state =
        AgentsPageState::new(content(), Rc::new(move || read.borrow().clone())).unwrap();
    let see = state
        .tree()
        .nodes()
        .find(|n| n.id.name() == Some("see-all"))
        .unwrap()
        .id
        .clone();
    state.handle_event(&see, Edit::Press).unwrap();
    snapshot
        .borrow_mut()
        .general
        .agent_activity
        .actions
        .push(Action {
            number: 8,
            ..action()
        });
    assert!(!state.session_changed().is_empty());
    assert!(
        state
            .dialog()
            .unwrap()
            .nodes()
            .any(|n| n.id.key("action") == Some("8"))
    );
    assert!(
        state
            .dialog()
            .unwrap()
            .nodes()
            .any(|n| n.id.key("action") == Some("7"))
    );
    state.handle_escape();
    assert_eq!(state.focus_return(), Some(see));
}

#[test]
fn agents_open_guide_follows_a_new_handshake_once() {
    use std::cell::RefCell;
    let snapshot = Rc::new(RefCell::new(model("en", McpMode::ReadOnly, &[])));
    let read = Rc::clone(&snapshot);
    let mut state =
        AgentsPageState::new(content(), Rc::new(move || read.borrow().clone())).unwrap();
    let connect = state
        .tree()
        .nodes()
        .find(|n| n.id.key("row") == Some("connect") && n.kind == NodeKind::Button)
        .unwrap()
        .id
        .clone();
    state.handle_event(&connect, Edit::Press).unwrap();
    assert!(state.session_changed().is_empty());
    snapshot.borrow_mut().general.agent_activity.joins = 1;
    snapshot.borrow_mut().general.agent_activity.latest = "Client".into();
    snapshot
        .borrow_mut()
        .general
        .agent_activity
        .agents
        .push(tessera_core::mcp::activity::Agent {
            name: "Client".into(),
            connected: true,
            seen: std::time::Instant::now(),
        });
    assert!(!state.session_changed().is_empty());
    let wait = state
        .dialog()
        .unwrap()
        .nodes()
        .find(|n| n.id.name() == Some("wait"))
        .unwrap();
    assert!(
        wait.text
            .as_ref()
            .unwrap()
            .resolve(&Localizer::with_locale("en"))
            .contains("Client")
    );
    assert!(state.focus_return().is_none());
    snapshot.borrow_mut().general.agent_activity.agents[0].connected = false;
    assert!(!state.session_changed().is_empty());
    assert!(
        !state
            .dialog()
            .unwrap()
            .nodes()
            .find(|n| n.id.name() == Some("wait"))
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .resolve(&Localizer::with_locale("en"))
            .contains("Client")
    );
}

#[test]
fn agents_undo_names_only_the_matching_call() {
    for undo in [
        AgentUndo::Ready(None),
        AgentUndo::Ready(Some(8)),
        AgentUndo::Ready(Some(7)),
        AgentUndo::Undone(Some(7)),
    ] {
        let mut m = model("en", McpMode::ReadOnly, &[]);
        m.general.agent_activity.actions.push(action());
        m.general.agent_undo = undo;
        let state = state_of(m);
        let text = |row: &str| {
            state
                .tree()
                .nodes()
                .filter(|n| n.id.key("row") == Some(row))
                .filter_map(|n| n.text.as_ref())
                .map(|t| t.resolve(&Localizer::with_locale("en")))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let row = text("undo");
        assert!(row.contains("Last layout change"));
        assert_eq!(
            row.contains("See windows"),
            matches!(undo, AgentUndo::Ready(Some(7)) | AgentUndo::Undone(Some(7)))
        );
        assert_eq!(row.contains("Client"), undo == AgentUndo::Ready(Some(7)));
        assert_eq!(
            row.contains("changed later"),
            undo == AgentUndo::Undone(Some(7))
        );
        assert!(text("activity").contains("refused"));
    }
}

#[cfg(unix)]
#[test]
fn agents_failed_save_never_grants_control_and_still_revokes_it() {
    use tessera_app::wiring::Input;
    use tessera_app_test_support::harness::session::session_with_config;
    use tessera_pro::mcp::listener::policy_from_config;

    for (before, after) in [
        ("control", McpMode::ReadOnly),
        ("read-only", McpMode::Control),
    ] {
        let (dir, mut session) =
            session_with_config(&format!("mcp-enabled: true\nmcp-mode: {before}\n"));
        let loc = Localizer::with_locale("en");
        assert_eq!(
            policy_from_config(session.config(), &loc).permits_name("focus_window"),
            before == "control"
        );
        let path = dir.path().join("tessera.yml");
        std::fs::rename(&path, dir.path().join("backup")).unwrap();
        std::fs::create_dir(&path).unwrap();
        let change = PreferencesChange::SetMcpPermissions {
            mode: after,
            tools: vec![],
        };
        session
            .handle(Input::Preferences(change))
            .result
            .unwrap_err();
        assert!(!policy_from_config(session.config(), &loc).permits_name("focus_window"));
    }
}

#[test]
fn agents_refresh_preserves_open_subject_and_its_controls() {
    let snapshot = Rc::new(std::cell::RefCell::new(model("en", McpMode::ReadOnly, &[])));
    let read = Rc::clone(&snapshot);
    let mut state =
        AgentsPageState::new(content(), Rc::new(move || read.borrow().clone())).unwrap();
    let title = agents::page_id(&content())
        .keyed("group", "ui-mcp-tools-title")
        .child("card")
        .keyed("row", "windows")
        .child("copy")
        .child("title");
    state.handle_event(&title, Edit::Press).unwrap();
    let controls = |s: &AgentsPageState| {
        s.tree()
            .nodes()
            .filter(|n| n.id.key("tool").is_some())
            .map(|n| n.id.clone())
            .collect::<Vec<_>>()
    };
    let before = controls(&state);
    assert!(!before.is_empty());
    assert!(!state.follow_due());
    snapshot
        .borrow_mut()
        .general
        .agent_activity
        .actions
        .push(action());
    assert!(state.follow_due());
    assert_eq!(state.session_changed(), vec![PageEffect::Realize]);
    assert_eq!(controls(&state), before);
    assert!(state.focus_return().is_none());
    assert!(!state.follow_due());
}

#[test]
fn agents_hidden_workspace_changes_do_not_raise_monitors() {
    let grant = tessera_mcp::policy::grants()
        .find(|g| g.needs_workspaces && g.class == tessera_core::mcp::ToolClass::Mutate)
        .unwrap();
    let mut m = model("en", McpMode::Control, &[grant.name, "list_windows"]);
    m.general.workspace_assignments_unsupported = Some("Unavailable".into());
    let state = state_of(m);
    let selected = state
        .tree()
        .nodes()
        .find(|n| n.id.key("row") == Some("places") && n.id.key("level") == Some("change"))
        .unwrap();
    assert_eq!(selected.state, NodeState::Checked(false));
}

#[test]
fn agents_failed_raise_keeps_the_effective_summary() {
    let mut state = state_of(model("en", McpMode::ReadOnly, &[]));
    let row = agents::page_id(&content())
        .keyed("group", "ui-mcp-tools-title")
        .child("card")
        .keyed("row", "windows");
    let change = row.child("level").keyed("level", "change");
    let effects = state.handle_event(&change, Edit::Press).unwrap();
    let asked = effects
        .iter()
        .find_map(|e| {
            if let PageEffect::Submit(c) = e {
                Some(c)
            } else {
                None
            }
        })
        .unwrap();
    state.change_answered(
        asked,
        &Err(ChangeFailure::NotSaved {
            message: "full".into(),
            detail: "full".into(),
        }),
    );
    assert_eq!(
        state.tree().get(&change).unwrap().state,
        NodeState::Checked(false)
    );
    let result = state
        .tree()
        .nodes()
        .find(|n| n.id.name() == Some("result") && n.id.key("group") == Some("ui-mcp-tools-title"))
        .unwrap();
    assert!(
        result
            .text
            .as_ref()
            .unwrap()
            .resolve(&Localizer::with_locale("en"))
            .contains("An agent sees these subjects and changes nothing.")
    );
}

/// The strip follows the notices of the other pages: only a failure is a box, and no strip has a bar.
#[test]
fn only_a_failed_listener_is_a_boxed_notice() {
    for (listener, look) in [
        (McpListenerState::Stopped, Look::StatusLine),
        (McpListenerState::Running, Look::StatusLine),
        (McpListenerState::Failed, Look::StatusBanner),
    ] {
        let mut model = model("en", McpMode::Control, &[]);
        model.general.mcp_listener = listener;
        let state = state_of(model);
        let page = state.tree().get(&agents::page_id(&content())).unwrap();
        let strip = page
            .children
            .iter()
            .find(|node| node.kind == NodeKind::Banner);
        if listener != McpListenerState::Failed {
            assert!(strip.is_none());
            continue;
        }
        let strip = strip.expect("status banner");
        assert_eq!(strip.look, look, "{listener:?}");
        assert_eq!(strip.layout.bar, None);
        assert_eq!(
            strip
                .children
                .iter()
                .any(|node| node.id.name() == Some("retry")),
            listener == McpListenerState::Failed
        );

        assert_eq!(strip.layout.pad.is_some(), look == Look::StatusBanner);
    }
}

#[test]
fn agents_monitors_only_offer_actions_available_without_workspaces() {
    let mut m = model("en", McpMode::Control, &[]);
    m.general.workspace_assignments_unsupported = Some("Unavailable".into());
    let mut state = state_of(m);
    let title = agents::page_id(&content())
        .keyed("group", "ui-mcp-tools-title")
        .child("card")
        .keyed("row", "places")
        .child("copy")
        .child("title");
    assert_eq!(
        state
            .tree()
            .get(&title)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .resolve(&Localizer::with_locale("en")),
        "Monitors"
    );
    state.handle_event(&title, Edit::Press).unwrap();
    for grant in tessera_mcp::policy::grants().filter(|g| g.subject == "places") {
        assert_eq!(
            state
                .tree()
                .nodes()
                .any(|n| n.id.key("tool") == Some(grant.name)),
            !grant.needs_workspaces,
            "{}",
            grant.name
        );
    }
}

#[test]
fn agent_switch_and_permissions_declare_card_faces() {
    let tree = tree_in(McpMode::ReadOnly, &[]);
    let page = agents::page_id(&content());
    for key in ["ui-mcp-permission-title", "ui-mcp-tools-title"] {
        let id = page.keyed("group", key).child("card");
        let card = tree.nodes().find(|node| node.id == id).expect("the card");
        assert_eq!((card.kind, card.look), (NodeKind::Card, Look::Boxed));
    }
    // The Activity card carries the same face once there is an activity to report.
    let mut m = model("en", McpMode::ReadOnly, &[]);
    m.general.agent_undo = AgentUndo::Ready(Some(7));
    let state = state_of(m);
    let id = page.keyed("group", "ui-mcp-activity-title").child("card");
    let card = state
        .tree()
        .nodes()
        .find(|node| node.id == id)
        .expect("the activity card");
    assert_eq!((card.kind, card.look), (NodeKind::Card, Look::Boxed));
}
