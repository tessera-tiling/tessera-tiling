// SPDX-License-Identifier: GPL-3.0-or-later
//! Model checks that set private session state (`shortcuts`, `translator`,
//! `tray_availability`); the rest of the model is checked through the public API in
//! `tests/preferences/preferences_model_*.rs`.

use super::*;
use crate::wiring::session_helpers::{
    NO_WINDOW_MOVE_FACTORY, NO_WORKSPACE_MOVE_FACTORY, scripted_session, session_with_config,
};
use tessera_backend::{
    BindingCollision, BindingOwner, KeyBinding, KeyChord, Modifiers, ShortcutAction,
};

/// When the tray service is absent, the model omits the icon switch, the About page's
/// warnings explain the absence and point to the applications menu, and Recovery keeps Quit.
#[test]
fn an_unavailable_tray_warns_on_about_and_keeps_recovery_quit() {
    use tessera_ui::preferences::edit::ControlId;
    use tessera_ui::preferences::{AboutState, pages};
    use tessera_ui::toolkit::component::TreeNode;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::tray::{TrayAvailability, TrayError, TrayFailure};

    fn find_node<'a>(node: &'a TreeNode, suffix: &str) -> Option<&'a TreeNode> {
        if node.id.to_string().ends_with(suffix) {
            return Some(node);
        }
        node.children
            .iter()
            .find_map(|child| find_node(child, suffix))
    }

    let (_dir, mut session) = session_with_config("");
    session.tray_availability = TrayAvailability::Unavailable {
        reason: TrayError::ServiceUnavailable(TrayFailure::Host(
            "StatusNotifierWatcher missing".to_owned(),
        )),
    };
    let model = preferences_model(&session);
    assert!(!model.general.control_offered(ControlId::ShowTrayIcon.id()));

    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let localizer = std::rc::Rc::new(tessera_i18n::Localizer::with_locale(
        session.localizer().locale(),
    ));
    let state = AboutState::new(model.clone(), localizer);
    let page = pages::about::page(&content, &state, &model);

    let row =
        find_node(&page, "/group:warnings/card/row:tray-absent").expect("tray-absent warning row");
    assert_eq!(
        row.text.as_ref().map(|text| text.id.as_str()),
        Some("error-app-tray")
    );
    let body = find_node(row, "/description").expect("tray-absent description");
    assert_eq!(
        body.text.as_ref().map(|text| text.id.as_str()),
        Some("ui-tooltip-show-tray-icon")
    );
    let quit =
        find_node(&page, "/help/card/recovery/body/buttons/quit").expect("Quit button in Recovery");
    assert_eq!(
        quit.text.as_ref().map(|text| text.id.as_str()),
        Some("ui-tray-quit")
    );
}

/// Hiding the throw rows is a view: the stored bindings stay in the model and the file,
/// and a collision on a throw command the session cannot run is not counted.
#[test]
fn unsupported_throw_commands_keep_their_binding_but_leave_the_collisions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let mut session = scripted_session(path.clone(), &NO_WORKSPACE_MOVE_FACTORY);
    let collision = |command: &str| BindingCollision {
        binding: KeyBinding {
            chord: KeyChord {
                key: "Return".to_owned(),
                modifiers: Modifiers::NONE,
            },
            action: ShortcutAction::from_key(command).expect("an action"),
        },
        owner: BindingOwner::Occupied {
            owner: Some("xfce4-terminal".to_owned()),
        },
    };
    session.shortcuts.registration =
        Some(vec![collision("throw-space-1"), collision("focus-main")]);
    let model = preferences_model(&session);
    let commands: Vec<&str> = model
        .shortcuts
        .collisions
        .iter()
        .map(|row| row.command.as_str())
        .collect();
    assert_eq!(commands, ["focus-main"]);
    assert!(
        !model
            .shortcuts
            .collision_holders
            .contains_key("throw-space-1")
    );
    assert!(!model.shortcuts.command_accelerators["throw-space-1"].is_empty());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "layouts:\n  - tall\n"
    );
}

/// Every connected monitor is in the model; only an adapter with the window move offers
/// them as the destination of a move.
#[test]
fn the_model_lists_every_monitor_and_offers_a_move_only_with_the_window_move() {
    let monitors = vec![(1, "Monitor 1".to_owned()), (2, "Monitor 2".to_owned())];
    for (factory, targets) in [
        (
            &NO_WINDOW_MOVE_FACTORY as &dyn tessera_backend::BackendFactory,
            Vec::new(),
        ),
        (&NO_WORKSPACE_MOVE_FACTORY, monitors.clone()),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
        let mut session = scripted_session(path, factory);
        for (id, name) in &monitors {
            session
                .translator
                .output_names_mut()
                .insert(OutputId::new(*id), name.clone());
        }
        let model = preferences_model(&session);
        assert_eq!(model.monitors, monitors);
        assert_eq!(model.monitor_move_targets, targets);
    }
}
