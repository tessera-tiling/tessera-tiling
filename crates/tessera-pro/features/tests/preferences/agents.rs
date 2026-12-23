// SPDX-License-Identifier: Elastic-2.0
//! The AI agents page: the section in the Pro group, the permission and its mode, what the
//! agent sees of the tools, the row that names the scope in force, and the state machine
//! behind its inputs.

use std::rc::Rc;

use tessera_app::Extensions;
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock, preferences_model};
use tessera_app_test_support::ISOLATED_FACTORY;
use tessera_app_test_support::extension::FakeLicense;
use tessera_app_test_support::harness::pro;
use tessera_app_test_support::harness::session::session_with_config;
use tessera_backend::BackendRegistry;
use tessera_core::mcp::Mode;
use tessera_i18n::{Localizer, ids, shipped_locales};
use tessera_mcp::policy::Policy;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::i18n::ids as pro_ids;
use tessera_pro::preferences::agents::{self, SECTION};
use tessera_pro::preferences::agents_pane::AgentsPaneModel;
use tessera_pro::preferences::agents_state::AgentsPageState;
use tessera_settings::McpMode;
use tessera_ui::Platform;
use tessera_ui::extension::set_page_state;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::{Follow, PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::unsaved::TakenBack;
use tessera_ui::preferences::{
    ChangeFailure, McpListenerState, McpToolRow, PreferencesChange, PreferencesModel,
};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, TextArg, TextRef, Tree};
use tessera_ui::toolkit::factory::described_text;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Compact;
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::view_model::SettingsRequest;

use crate::registered;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

/// A licensed model whose agent may see `allowed` of two tools in `mode`.
fn model(locale: &str, mode: McpMode, allowed: &[&str]) -> PreferencesModel {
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

fn tool_chip(group: &str, tool: &str) -> NodeId {
    agents::tools_id(&content())
        .keyed("group", group)
        .keyed("tool", tool)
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

/// The mode and the scope follow the switch: they are listed only while the listener takes
/// connections. The strip above the groups says what the listener does now.
#[test]
fn the_mode_and_the_scope_follow_the_switch_and_the_strip_says_what_it_does() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (enabled, listener, mode) in [
            (false, McpListenerState::Stopped, McpMode::ReadOnly),
            (true, McpListenerState::Stopped, McpMode::ReadOnly),
            (true, McpListenerState::Running, McpMode::Control),
            (true, McpListenerState::Failed, McpMode::ReadOnly),
            (true, McpListenerState::Unsupported, McpMode::ReadOnly),
            (true, McpListenerState::Locked, McpMode::Control),
        ] {
            let mut model = model(locale, mode, &[]);
            model.general.mcp_enabled = enabled;
            model.general.mcp_listener = listener;
            let controls = agents::neutral_page(&model, &localizer).controls;
            let listed: Vec<&str> = controls.iter().map(|c| c.id.as_str()).collect();
            let on = enabled
                && matches!(
                    listener,
                    McpListenerState::Stopped | McpListenerState::Running
                );
            let mut expected = vec!["application.mcp-status", "application.mcp-enabled"];
            if on {
                expected.push("application.mcp-mode");
                expected.push("application.mcp-tools-scope");
            }
            expected.push("application.mcp-command");
            assert_eq!(listed, expected, "{locale} {enabled} {listener:?} {mode:?}");

            let strip = &controls[0];
            let (status_id, help_id) = if on {
                (
                    ids::UI_PREFERENCES_MCP_STATUS_ON,
                    match mode {
                        McpMode::Control => ids::UI_PREFERENCES_MCP_STATUS_CONTROL,
                        McpMode::ReadOnly => ids::UI_PREFERENCES_MCP_STATUS_READ_ONLY,
                    },
                )
            } else {
                (
                    match listener {
                        McpListenerState::Failed => ids::UI_PREFERENCES_MCP_STATUS_FAILED,
                        McpListenerState::Unsupported => ids::UI_PREFERENCES_MCP_STATUS_UNSUPPORTED,
                        McpListenerState::Locked => ids::UI_PREFERENCES_MCP_STATUS_LOCKED,
                        _ => ids::UI_PREFERENCES_MCP_STATUS_OFF,
                    },
                    ids::UI_PREFERENCES_MCP_OFF_HINT,
                )
            };
            assert_eq!(strip.label_id, Some(status_id), "{locale} {listener:?}");
            assert_eq!(strip.description_id, Some(help_id), "{locale} {listener:?}");
        }
    }
}

/// Without Pro the switch shows what the user allowed: a stored "on" can be withdrawn, a
/// stored "off" cannot be turned on and says why.
#[test]
fn without_pro_a_stored_on_can_be_turned_off_and_a_stored_off_stays_locked() {
    for stored in [true, false] {
        let mut model = model("en", McpMode::Control, &[]);
        tessera_pro::preferences::set_access(
            &mut model,
            &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
        );
        model.general.mcp_enabled = stored;
        model.general.mcp_listener = if stored {
            McpListenerState::Locked
        } else {
            McpListenerState::Stopped
        };
        let localizer = Localizer::with_locale("en");
        let controls = agents::neutral_page(&model, &localizer).controls;
        let switch = controls
            .iter()
            .find(|control| control.id == ControlId::McpEnabled.id())
            .unwrap();
        assert_eq!(switch.enabled, stored);
        assert_eq!(switch.value, stored.to_string());
        assert_eq!(
            switch.disabled_reason,
            (!stored).then(|| TextRef::new(ids::UI_FEATURE_GATE_REQUIRES_PRO))
        );
    }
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
            node.id.key("row") == Some(ControlId::McpEnabled.id())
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

/// The press on the switch of a locked page reaches the file.
#[test]
fn turning_off_a_stored_on_without_pro_is_saved() {
    let (_dir, mut session) = session_with_config("mcp-enabled: true\n");
    let mut model = preferences_model(&session);
    // Windows leaves the rows of the page out; the press does not depend on the system.
    model.general.unavailable.clear();
    tessera_pro::preferences::set_access(
        &mut model,
        &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
    );
    model.general.mcp_listener = McpListenerState::Locked;
    let mut state = state_of(model);
    let (switch, on) = mcp_switch(state.tree());
    assert!(on);
    let effects = state
        .handle_event(&switch, Edit::Toggle(false))
        .expect("a bound control");
    let Some(PageEffect::Submit(change)) = effects
        .into_iter()
        .find(|effect| matches!(effect, PageEffect::Submit(_)))
    else {
        panic!("the switch asks the session");
    };
    session.handle(Input::Preferences(change)).result.unwrap();
    assert!(!session.config().mcp_enabled());
}

#[test]
fn the_tools_scope_row_shows_the_option_in_force() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (allowed, option) in [
            (&[][..], "ui-preferences-mcp-tools-all"),
            (&["list_windows"][..], "ui-preferences-mcp-tools-chosen"),
        ] {
            let model = model(locale, McpMode::Control, allowed);
            let controls = agents::neutral_page(&model, &localizer).controls;
            let row = controls
                .iter()
                .find(|c| c.id == "application.mcp-tools-scope")
                .unwrap();
            assert_eq!(row.kind, tessera_ui::view_model::ControlKind::Radio);
            assert!(row.enabled);
            assert_eq!(row.value, localizer.text(option), "{locale}");
        }
    }
}

#[test]
fn the_permission_group_follows_the_banner_with_the_banner_gap() {
    let tree = tree_in(McpMode::Control, &[]);
    let page = tree.get(&agents::page_id(&content())).expect("agents page");
    let banner = page
        .children
        .iter()
        .position(|node| node.kind == NodeKind::Banner)
        .expect("status banner");
    assert_eq!(page.children[banner + 1].layout.lead, Some(Spacing::Banner));
}

/// The strip follows the notices of the other pages: only a failure is a box, and no strip has a bar.
#[test]
fn only_a_failed_listener_is_a_boxed_notice() {
    for (listener, look) in [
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
            .find(|node| node.kind == NodeKind::Banner)
            .expect("status banner");
        assert_eq!(strip.look, look, "{listener:?}");
        assert_eq!(strip.layout.bar, None);
        assert_eq!(strip.layout.pad.is_some(), look == Look::StatusBanner);
    }
}

/// The tool boxes carry the tool's own name as their text and as their accessible name.
#[test]
fn each_tool_box_carries_the_tool_name_as_its_text_and_accessible_name() {
    let tree = tree_in(McpMode::Control, &["list_windows"]);
    for (group, tool) in [
        ("ui-preferences-mcp-tools-read", "list_windows"),
        ("ui-preferences-mcp-tools-control", "focus_window"),
    ] {
        let id = tool_chip(group, tool);
        let chip = tree.get(&id).unwrap_or_else(|| panic!("{id} is declared"));
        assert_eq!(chip.kind, NodeKind::Chip);
        let text = chip.text.as_ref().expect("the chip has visible text");
        assert_eq!(text.id, "ui-verbatim", "{tool}");
        assert_eq!(text.args, [("value", TextArg::Data(tool.to_owned()))]);
        assert_eq!(chip.accessible_name.as_ref(), Some(text));
    }
}

/// One rule counts the tools: the line under the tools scope and the model say the same
/// numbers, also in read-only mode, and the line shows only while the reader chose.
#[test]
fn the_tree_count_is_the_model_count_in_every_mode() {
    for (mode, allowed, chosen, total) in [
        (McpMode::Control, vec!["list_windows"], 1, 2),
        (McpMode::ReadOnly, vec!["list_windows"], 1, 1),
        (McpMode::ReadOnly, vec!["focus_window"], 0, 1),
    ] {
        let model = model("en", mode, &allowed);
        let tree = state_of(model.clone()).tree().clone();
        let id = agents::tools_id(&content()).child("count");
        let expected = TextRef::new(ids::UI_PREFERENCES_MCP_TOOLS_COUNT)
            .arg("chosen", TextArg::Count(chosen))
            .arg("total", TextArg::Count(total));
        assert_eq!(model.general.mcp_tools_count(), expected, "{mode:?}");
        let line = tree.get(&id).expect("the count line is declared");
        assert_eq!(line.kind, NodeKind::Note);
        assert_eq!(line.text, Some(expected), "{mode:?} {allowed:?}");
    }
    for mode in [McpMode::Control, McpMode::ReadOnly] {
        let tree = tree_in(mode, &[]);
        assert!(
            tree.get(&agents::tools_id(&content()).child("count"))
                .is_none(),
            "{mode:?}"
        );
    }
}

/// The group that offers the tools is headed once.
#[test]
fn the_tools_heading_is_not_drawn_twice() {
    for allowed in [&["list_windows"][..], &[][..]] {
        let tree = tree_in(McpMode::Control, allowed);
        let headed: Vec<_> = tree
            .nodes()
            .filter(|node| {
                node.text
                    .as_ref()
                    .is_some_and(|text| text.id == "ui-preferences-mcp-tools-title")
            })
            .map(|node| node.id.clone())
            .collect();
        let group = agents::page_id(&content()).keyed("group", "ui-preferences-mcp-tools-title");
        assert_eq!(headed, [group], "{allowed:?}");
    }
}

/// A press on a chip saves the list with the tool added or removed.
#[test]
fn a_tool_chip_saves_the_list_with_the_tool_toggled() {
    let mut state = state_of(model("en", McpMode::Control, &["list_windows"]));
    let effects = state
        .handle_event(
            &tool_chip("ui-preferences-mcp-tools-control", "focus_window"),
            Edit::Press,
        )
        .expect("a bound control");
    assert!(
        effects.contains(&PageEffect::Submit(PreferencesChange::SetMcpAllowedTools(
            vec!["list_windows".to_owned(), "focus_window".to_owned()]
        ))),
        "{effects:?}"
    );
}

/// The chip of `name` on the page, whatever its group.
fn chip_of(tree: &Tree, name: &str) -> NodeId {
    tree.nodes()
        .find(|node| node.kind == NodeKind::Chip && node.id.key("tool") == Some(name))
        .map(|node| node.id.clone())
        .unwrap_or_else(|| panic!("{name} has a box"))
}

/// The list the press on `node` asks the session to save.
fn asked_list(state: &mut AgentsPageState, node: &NodeId) -> Vec<String> {
    state
        .handle_event(node, Edit::Press)
        .expect("a bound control")
        .into_iter()
        .find_map(|effect| match effect {
            PageEffect::Submit(PreferencesChange::SetMcpAllowedTools(list)) => Some(list),
            _ => None,
        })
        .expect("the press asks for a list")
}

/// A licensed page over a session with the tools of the Pro server that stores `list`.
fn stored_list(list: &str) -> (tempfile::TempDir, App, AgentsPageState) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        format!(
            "layouts:\n  - tall\nmcp-enabled: true\nmcp-mode: control\nmcp-allowed-tools: {list}\n"
        ),
    )
    .unwrap();
    let (session, _) = App::load_with_registry_and_env(
        path,
        "en",
        &BackendRegistry::new().register(&ISOLATED_FACTORY),
        Box::new(SystemClock),
        StartupEnv {
            extensions: Extensions::none()
                .with_mcp_tools(tessera_pro::mcp::tool_rows())
                .with_license(FakeLicense(pro())),
            ..StartupEnv::hermetic()
        },
    )
    .expect("fake backend session");
    let mut model = preferences_model(&session);
    tessera_pro::preferences::set_access(
        &mut model,
        &FeatureAccess::offered(ProStatus::Licensed { holder: None }),
    );
    model.general.mcp_listener = McpListenerState::Running;
    let state = state_of(model);
    (dir, session, state)
}

/// The server grants a resource by its own address, so the page lists it and a list that names
/// one can be edited.
#[test]
fn a_list_that_names_a_resource_is_edited_box_by_box() {
    let (_dir, mut session, mut state) = stored_list("[list_windows, 'tessera://session/rules']");
    chip_of(state.tree(), "tessera://session/rules");
    let chip = chip_of(state.tree(), "get_tiling_state");
    let list = asked_list(&mut state, &chip);
    session
        .handle(Input::Preferences(PreferencesChange::SetMcpAllowedTools(
            list,
        )))
        .result
        .unwrap();
    assert_eq!(
        session.config().mcp_allowed_tools(),
        [
            "list_windows",
            "tessera://session/rules",
            "get_tiling_state"
        ]
    );
}

/// A name no version of the server grants is shown and stays while another box is edited; its
/// own box takes it out.
#[test]
fn a_stored_name_that_grants_nothing_is_shown_and_can_be_removed() {
    for (press, expected) in [
        (
            "get_tiling_state",
            vec!["list_windows", "removed_tool", "get_tiling_state"],
        ),
        ("removed_tool", vec!["list_windows"]),
    ] {
        let (_dir, mut session, mut state) = stored_list("[list_windows, removed_tool]");
        let unknown = chip_of(state.tree(), "removed_tool");
        assert_eq!(unknown.key("group"), Some("ui-mcp-tools-unknown"));
        let chip = chip_of(state.tree(), press);
        let list = asked_list(&mut state, &chip);
        session
            .handle(Input::Preferences(PreferencesChange::SetMcpAllowedTools(
                list,
            )))
            .result
            .unwrap();
        assert_eq!(session.config().mcp_allowed_tools(), expected);
    }
    let (_dir, _session, known) = stored_list("[list_windows]");
    assert!(
        !known
            .tree()
            .nodes()
            .any(|node| node.id.key("group") == Some("ui-mcp-tools-unknown"))
    );
}

/// "Select all" and "Every tool" allow the same names in Control mode.
#[test]
fn select_all_grants_what_every_tool_grants_in_control_mode() {
    let (_dir, _session, mut state) = stored_list("[list_windows]");
    let all = agents::tools_id(&content())
        .child("actions")
        .child("select-all");
    let chosen = Policy {
        mode: Mode::Control,
        allow: Some(asked_list(&mut state, &all).into_iter().collect()),
    };
    let every = Policy::control();
    for tool in tessera_mcp::tools::registry() {
        assert_eq!(chosen.permits(tool), every.permits(tool), "{}", tool.name);
    }
    for resource in &tessera_mcp::resources::RESOURCES {
        assert_eq!(
            chosen.permits_resource(resource.uri),
            every.permits_resource(resource.uri),
            "{}",
            resource.uri
        );
    }
}

/// Removing the last tool is refused: nothing is sent and the reason stands in the page.
#[test]
fn the_last_tool_stays_and_the_refusal_says_why() {
    let mut state = state_of(model("en", McpMode::Control, &["list_windows"]));
    let effects = state
        .handle_event(
            &tool_chip("ui-preferences-mcp-tools-read", "list_windows"),
            Edit::Press,
        )
        .expect("a bound control");
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, PageEffect::Submit(_))),
        "{effects:?}"
    );
    assert!(
        state.tree().nodes().any(|node| node
            .text
            .as_ref()
            .is_some_and(|text| text.id == ids::ERROR_UI_PREFERENCES_MCP_TOOLS_EMPTY.as_str())),
        "the refusal is in the page"
    );
}

/// The copy button puts the command in the format shown on the clipboard.
#[test]
fn the_copy_button_copies_the_command_in_the_format_shown() {
    let mut model = model("en", McpMode::Control, &[]);
    let pane = AgentsPaneModel {
        program: "/Applications/Tessera.app/Contents/MacOS/tessera".to_owned(),
    };
    set_page_state(&mut model, SECTION, &pane);
    let mut state = state_of(model);
    let copy = agents::command_line_id(&content()).child("copy");
    let shown = |state: &AgentsPageState| {
        let command = agents::command_line_id(&content()).child("command");
        state.tree().get(&command).map(|node| node.state.clone())
    };
    let copied = |effects: Vec<PageEffect>| {
        effects.into_iter().find_map(|effect| match effect {
            PageEffect::Settings(SettingsRequest::Copy(request)) => Some(request.text),
            _ => None,
        })
    };
    let cli = "/Applications/Tessera.app/Contents/MacOS/tessera mcp";
    assert_eq!(shown(&state), Some(NodeState::Text(cli.to_owned())));
    assert_eq!(
        copied(
            state
                .handle_event(&copy, Edit::Press)
                .expect("a bound control")
        ),
        Some(cli.to_owned())
    );
    let json = state
        .tree()
        .nodes()
        .find(|node| node.id.key("format") == Some("json"))
        .map(|node| node.id.clone())
        .expect("the JSON format is offered");
    state
        .handle_event(&json, Edit::Press)
        .expect("a bound control");
    let json = copied(
        state
            .handle_event(&copy, Edit::Press)
            .expect("a bound control"),
    )
    .expect("the copy is asked for");
    assert_eq!(shown(&state), Some(NodeState::Text(json.clone())));
    assert_eq!(server_of(&json), (pane.program, vec!["mcp".to_owned()]));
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

/// Undoing is an action of the user: it stays possible after agents are limited or stopped, and
/// needs only something to undo.
#[test]
fn the_undo_needs_a_state_to_undo_and_not_a_permission_of_agents() {
    for (enabled, mode, count) in [
        (true, McpMode::Control, 1),
        (true, McpMode::ReadOnly, 1),
        (false, McpMode::Control, 1),
        (true, McpMode::Control, 0),
    ] {
        let mut model = model("en", mode, &[]);
        model.general.mcp_enabled = enabled;
        model.general.mcp_undo_count = count;
        let state = state_of(model);
        let button = state
            .tree()
            .get(&agents::undo_id(&content()))
            .expect("the undo button is declared");
        assert_eq!(button.enabled, count > 0, "{enabled} {mode:?} {count}");
    }
}

/// The revert row keeps its button beside its copy in the narrow window: the prototype
/// draws it as one horizontal row, not a stacked one.
#[test]
fn the_revert_row_keeps_its_button_beside_its_copy() {
    let tree = tree_in(McpMode::Control, &["list_windows"]);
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

/// The name of the format tabs is for a screen reader: the page draws the tabs alone.
#[test]
fn the_format_tabs_are_named_without_a_drawn_label() {
    let tree = tree_in(McpMode::Control, &["list_windows"]);
    let tabs = tree
        .nodes()
        .find(|node| {
            node.children
                .iter()
                .any(|tab| tab.id.key("format") == Some("cli"))
        })
        .expect("the format tabs are declared");
    assert_eq!(tabs.text, None);
    assert_eq!(tabs.heading, None);
    assert!(tabs.accessible_name.is_some());
}

/// "Undo last agent action" is off only while there is nothing to undo, and says so in a line of
/// its row and once to a reader. What agents may do now does not matter.
#[test]
fn the_undo_button_says_why_it_is_off() {
    registered();
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let nothing = pro_ids::UI_MCP_UNDO_NOTHING.text(&localizer);
        for (enabled, mode, actions, reason) in [
            (true, McpMode::Control, 0, Some(nothing)),
            (true, McpMode::Control, 1, None),
            (true, McpMode::ReadOnly, 1, None),
            (false, McpMode::Control, 1, None),
        ] {
            let mut model = model(locale, mode, &["list_windows"]);
            model.general.mcp_enabled = enabled;
            model.general.mcp_undo_count = actions;
            let page = state_of(model);
            let undo = agents::undo_id(&content());
            let button = page.tree().get(&undo).expect("the undo button");
            assert_eq!(button.enabled, reason.is_none(), "{locale}");
            assert_eq!(
                described_text(page.tree(), button, &localizer),
                reason,
                "{locale}: what a reader hears"
            );
            let line = agents::page_id(&content())
                .keyed("group", "ui-mcp-activity-title")
                .child("card")
                .keyed("row", "undo")
                .child("copy")
                .child("reason");
            assert_eq!(
                page.tree()
                    .get(&line)
                    .and_then(|line| line.text.as_ref())
                    .map(|text| text.resolve(&localizer)),
                reason,
                "{locale}: the line of the row"
            );
        }
    }
}
