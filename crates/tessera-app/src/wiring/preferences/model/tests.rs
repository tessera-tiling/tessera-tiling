// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::wiring::session_helpers::session_with_config;
use tessera_ui::preferences::{workspace_reason_with, workspace_rows};

/// `auto` comes first, then the looks of the listed providers in registry order,
/// each with the catalog id naming it. A provider with no look is left to `TESSERA_UI`.
#[test]
fn the_choices_are_auto_then_the_labelled_providers() {
    use tessera_ui::UiProviderId;
    let choices = tessera_ui::view_model::ui_style_choices_for(&[
        UiProviderId::ADWAITA,
        UiProviderId::new("unlabelled"),
        UiProviderId::GTK,
    ]);
    let seen: Vec<(&str, &str)> = choices
        .iter()
        .map(|choice| (choice.style.as_str(), choice.label_id.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            ("auto", "ui-ui-style-auto"),
            ("adwaita", "ui-ui-style-adwaita"),
            ("gtk", "ui-ui-style-gtk"),
        ]
    );
}

/// `win32` is no longer the WinUI provider (9c44fc1f8); only the actual `winui`
/// provider offers that look.
#[test]
fn the_win32_provider_offers_no_winui_look() {
    use tessera_ui::UiProviderId;
    let choices = tessera_ui::view_model::ui_style_choices_for(&[UiProviderId::new("win32")]);
    let seen: Vec<&str> = choices.iter().map(|choice| choice.style.as_str()).collect();
    assert_eq!(seen, ["auto"]);
}

/// `TESSERA_UI` outranks the stored `ui-style`. The model shows the look the
/// session was told to use, with the name the provider resolution gives it.
/// A forced name this build has no look for reads as `auto`.
#[test]
fn the_environment_override_wins_over_the_stored_ui_style() {
    let (_dir, session) = session_with_config("ui-style: gtk\n");
    let forced = |value: &'static str| {
        crate::platform::UiEnvironment::read(move |name| {
            (name == tessera_ui::UI_OVERRIDE_VARIABLE).then(|| value.to_owned())
        })
    };
    assert_eq!(
        preferences_model_with(&session, &forced("winui"))
            .general
            .ui_style,
        tessera_settings::UiStyle::new("winui")
    );
    assert_eq!(
        preferences_model_with(&session, &forced("WinUI"))
            .general
            .ui_style,
        tessera_settings::UiStyle::new("winui"),
        "the brand casing names the same look"
    );
    assert_eq!(
        preferences_model_with(&session, &forced("unknown-look"))
            .general
            .ui_style,
        tessera_settings::UiStyle::AUTO
    );
    let unforced = crate::platform::UiEnvironment::read(|_| None);
    assert_eq!(
        preferences_model_with(&session, &unforced).general.ui_style,
        tessera_settings::UiStyle::new("gtk"),
        "without the override the stored look stays"
    );
}

/// Each offered look is a value the configuration accepts and has a catalog label.
#[test]
fn every_offered_ui_style_is_a_stored_value_with_a_catalog_label() {
    let &tessera_config::ValueType::Enum(stored) = &tessera_config::CONFIG_KEYS
        .iter()
        .find(|key| key.key == "ui-style")
        .expect("CONFIG_KEYS declares ui-style")
        .value
    else {
        panic!("ui-style is a choice");
    };
    let catalog = tessera_i18n::manifest::catalog_ids();
    for choice in ui_style_choices() {
        let name = choice.style.as_str();
        assert!(
            stored.contains(&name),
            "`{name}` is offered but the configuration does not accept it"
        );
        assert!(
            catalog.contains(choice.label_id.as_str()),
            "`{name}`: {} is not in the catalog",
            choice.label_id
        );
    }
}

#[test]
fn a_missing_operation_row_names_it_in_words_with_a_title() {
    use tessera_backend::BackendOperation;
    for locale in tessera_i18n::shipped_locales() {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        for operation in BackendOperation::TILING_REQUIRED {
            let row = missing_operation_row(operation, &localizer);
            let text = tessera_ui::preferences::diagnostic_text(&row, &localizer);
            assert!(!text.contains(operation.as_str()), "{locale:?}: {text}");
            assert!(!text.contains('{'), "{locale:?}: {text}");
        }
    }
}

#[test]
fn a_session_without_a_tray_host_omits_the_icon_switch() {
    use tessera_ui::preferences::edit::ControlId;
    use tessera_ui::tray::{TrayAvailability, TrayError};

    let (_dir, mut session) = session_with_config("");
    let id = ControlId::ShowTrayIcon.id();
    assert!(preferences_model(&session).general.control_offered(id));

    session.tray_availability = TrayAvailability::Unavailable {
        reason: TrayError::Unsupported("no tray host"),
    };
    let model = preferences_model(&session);
    assert!(!model.general.control_offered(id));
    assert!(!model.general.unavailable[id].is_empty());
    assert!(!model.general.hide_menu_bar_icon);

    session.tray_availability = TrayAvailability::Available;
    assert!(preferences_model(&session).general.control_offered(id));
}

#[test]
fn a_session_without_workspaces_omits_the_rows_that_need_them() {
    let rows: Vec<String> = workspace_rows().collect();
    assert_eq!(
        rows,
        [
            "workspaces.follow-thrown",
            "workspaces.auto-back-and-forth",
            "workspaces.per-workspace-layouts"
        ]
    );
}

/// A session that enumerates its workspaces (KWin, GNOME, X11) keeps the
/// per-workspace switches, the "on workspace change" HUD row and the workspace rules
/// offered on every platform's page; only a session that cannot enumerate hides them.
#[test]
fn a_session_that_enumerates_workspaces_offers_the_rows_that_need_them() {
    use tessera_ui::Platform;
    use tessera_ui::preferences::edit::ControlId;
    let (_dir, session) = session_with_config("");
    assert!(session.backend.workspace_enumeration().is_ok());
    let en = tessera_i18n::Localizer::with_locale("en");
    let mut ids: Vec<String> = workspace_rows().collect();
    ids.push(ControlId::LayoutHudSpace.id().to_owned());
    ids.push("workspaces.assignments".to_owned());
    for platform in [None, Some(Platform::Linux)] {
        let hidden = unavailable_controls(&session.backend, &en, false, platform);
        for id in &ids {
            assert!(!hidden.contains_key(id), "{platform:?}: {id} is hidden");
        }
    }
    let model = preferences_model(&session);
    for id in workspace_rows() {
        assert!(model.general.control_offered(&id), "{id} is not offered");
    }
}

/// On Windows and on macOS every workspace row gives the
/// one reason of the system, in every catalog; elsewhere each row keeps its own.
#[test]
fn windows_and_macos_give_one_reason_for_every_workspace_row() {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        for one_id in [
            tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACES_WINDOWS,
            tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACES_MACOS,
        ] {
            let one = localizer.text(one_id);
            assert_ne!(one, one_id.as_str(), "{locale}");
            for id in [
                tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACE_MOVE,
                tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACE_SWITCHES,
                tessera_i18n::ids::UI_UNAVAILABLE_WORKSPACES,
            ] {
                assert_eq!(
                    workspace_reason_with(&localizer, id, Some(one_id)),
                    one,
                    "{locale} {id}"
                );
                assert_eq!(
                    workspace_reason_with(&localizer, id, None),
                    localizer.text(id),
                    "{locale} {id}"
                );
                assert_ne!(one, localizer.text(id), "{locale} {id}");
            }
        }
    }
}

/// The offered looks are exactly the looks of the installed providers the registry holds.
/// A registered provider with no look here, or a look whose provider the registry
/// lacks, fails this test.
#[test]
fn every_look_whose_provider_registers_is_offered_as_a_ui_style() {
    let choices = ui_style_choices();
    let offered: Vec<&str> = choices.iter().map(|choice| choice.style.as_str()).collect();
    assert_eq!(offered.first(), Some(&"auto"), "`auto` comes first");
    let registered: Vec<tessera_ui::UiProviderId> = crate::platform::ui_registry().installed_ids();
    let expected: Vec<&str> = registered
        .iter()
        .flat_map(|id| {
            tessera_ui::UI_LOOKS
                .iter()
                .filter_map(move |look| (look.provider == *id).then_some(look.name))
        })
        .collect();
    assert_eq!(offered[1..], expected[..]);
    for provider in &registered {
        assert!(
            tessera_ui::UI_LOOKS
                .iter()
                .any(|look| look.provider == *provider),
            "registered provider `{provider}` has no look here"
        );
    }
}

/// Without `ui-iced`, macOS and Windows register iced only as a stand-in that reports why it
/// cannot open; a look whose provider cannot run is not offered.
#[cfg(all(
    not(feature = "ui-iced"),
    any(target_os = "macos", target_os = "windows")
))]
#[test]
fn a_look_whose_provider_is_not_installed_is_not_offered() {
    let offered: Vec<String> = ui_style_choices()
        .iter()
        .map(|choice| choice.style.as_str().to_owned())
        .collect();
    assert!(
        !offered.iter().any(|style| style == "iced"),
        "offered: {offered:?}"
    );
}

/// Inside the Flatpak sandbox the autostart control is unavailable, with a catalog
/// reason in every locale; outside it the control stays offered.
#[test]
fn the_autostart_control_is_unavailable_only_inside_the_flatpak_sandbox() {
    let (_dir, session) = session_with_config("");
    let id = "application.autostart";
    let en = tessera_i18n::Localizer::with_locale("en");
    let sandboxed = unavailable_controls(
        &session.backend,
        &en,
        true,
        tessera_ui::Platform::from_os(std::env::consts::OS),
    );
    assert!(sandboxed[id].contains("Flatpak"), "{}", sandboxed[id]);
    assert!(
        !unavailable_controls(
            &session.backend,
            &en,
            false,
            tessera_ui::Platform::from_os(std::env::consts::OS)
        )
        .contains_key(id)
    );
    for locale in tessera_i18n::shipped_locales() {
        let text =
            tessera_i18n::Localizer::with_locale(locale).text("ui-unavailable-autostart-flatpak");
        assert_ne!(text, "ui-unavailable-autostart-flatpak", "{locale}");
    }
}

/// The Agents page is hidden on Windows only, whatever host runs the test.
#[test]
fn the_agents_rows_are_unavailable_on_windows_only() {
    use tessera_ui::Platform;
    let (_dir, session) = session_with_config("");
    let en = tessera_i18n::Localizer::with_locale("en");
    let agents = ["application.mcp-enabled", "application.mcp-mode"];
    let on = |platform| unavailable_controls(&session.backend, &en, false, platform);
    let windows = on(Some(Platform::Windows));
    assert!(agents.iter().all(|&id| windows.contains_key(id)));
    for platform in [None, Some(Platform::Linux), Some(Platform::MacOs)] {
        let rows = on(platform);
        assert!(
            agents.iter().all(|&id| !rows.contains_key(id)),
            "{platform:?}"
        );
    }
}

/// Only an unsupported desktop overrides the observed listener state.
#[test]
fn windows_mcp_status_overrides_the_observed_listener() {
    use tessera_ui::preferences::McpListenerState;

    for observed in [McpListenerState::Stopped, McpListenerState::Running] {
        assert_eq!(
            super::mcp_listener_for_desktop(true, observed),
            McpListenerState::Unsupported,
        );
        assert_eq!(super::mcp_listener_for_desktop(false, observed), observed);
    }
}

/// About names why Windows has no MCP bridge; where MCP is licensed its switch is offered.
#[test]
fn about_names_the_missing_windows_bridge_and_licensed_mcp_offers_its_switch() {
    use tessera_ui::Platform;
    let (_dir, session) = session_with_config("");
    let en = tessera_i18n::Localizer::with_locale("en");
    let mut model = preferences_model(&session);
    model.general.unavailable =
        unavailable_controls(&session.backend, &en, false, Some(Platform::Windows));
    model.general.mcp_listener = super::mcp_listener_for_desktop(true, session.mcp.listener);
    let rows = tessera_ui::preferences::hidden_controls(&model, &en);
    let row = rows
        .iter()
        .find(|row| row.ids.iter().any(|id| id == "application.mcp-enabled"))
        .expect("About lists the MCP bridge");
    assert!(row.reason.contains("tessera mcp"), "{}", row.reason);
    model.general.unavailable =
        unavailable_controls(&session.backend, &en, false, Some(Platform::Linux));
    model.general.mcp_listener = super::mcp_listener_for_desktop(false, session.mcp.listener);
    model.custom_layouts = tessera_ui::extension::FeatureGate::Available;
    assert!(model.general.control_offered("application.mcp-enabled"));
}
/// A start-at-login state the platform could not read is "unavailable", never
/// "off": the switch must not claim a state nobody verified.
#[test]
fn an_unreadable_autostart_shows_as_unavailable_not_off() {
    use tessera_ui::autostart::{AutostartError, AutostartState};
    let (_dir, mut session) = session_with_config("");

    let reason = AutostartError::IoFailure("systemctl missing".to_owned());
    session.set_autostart_state(AutostartState::Unavailable {
        reason: reason.clone(),
    });
    assert_eq!(
        preferences_model(&session).application.autostart,
        AutostartState::Unavailable { reason }
    );

    session.set_autostart_enabled(false);
    assert_eq!(
        preferences_model(&session).application.autostart,
        AutostartState::Disabled
    );
    session.set_autostart_enabled(true);
    assert_eq!(
        preferences_model(&session).application.autostart,
        AutostartState::Enabled
    );
}

/// The autostart state the loader receives reaches the preferences model:
/// the session never asks the host platform for it.
#[test]
fn the_autostart_state_given_to_the_loader_reaches_the_model() {
    use crate::wiring::session_helpers::ISOLATED_FACTORY;
    use tessera_ui::autostart::AutostartState;
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (session, _) = App::load_with_registry_and_env(
        path,
        "en",
        &registry,
        Box::new(crate::wiring::SystemClock),
        crate::wiring::StartupEnv {
            autostart: AutostartState::Enabled,
            ..crate::wiring::StartupEnv::hermetic()
        },
    )
    .expect("session loads");
    assert_eq!(
        preferences_model(&session).application.autostart,
        AutostartState::Enabled
    );
}

/// A saved off survives restart: the loader passes Disabled through and the session never
/// re-enables it on its own.
#[test]
fn a_saved_off_autostart_survives_restart() {
    use crate::wiring::session_helpers::ISOLATED_FACTORY;
    use tessera_ui::autostart::AutostartState;
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (session, _) = App::load_with_registry_and_env(
        path,
        "en",
        &registry,
        Box::new(crate::wiring::SystemClock),
        crate::wiring::StartupEnv {
            autostart: AutostartState::Disabled,
            ..crate::wiring::StartupEnv::hermetic()
        },
    )
    .expect("session loads");
    assert_eq!(
        preferences_model(&session).application.autostart,
        AutostartState::Disabled
    );
    assert!(!session.autostart_enabled());
}

/// Approving the login item in System Settings reaches the cache without a
/// restart; a state that is not waiting for approval is never re-read.
#[test]
fn a_pending_approval_follows_the_system_and_other_states_are_not_polled() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tessera_ui::autostart::{AutostartError, AutostartProvider, AutostartState};
    struct Approved(AtomicUsize);
    impl AutostartProvider for Approved {
        fn state(&self) -> AutostartState {
            self.0.fetch_add(1, Ordering::SeqCst);
            AutostartState::Enabled
        }
        fn try_enable(&self) -> Result<AutostartState, AutostartError> {
            unreachable!()
        }
        fn try_disable(&self) -> Result<AutostartState, AutostartError> {
            unreachable!()
        }
    }
    let (_dir, mut session) = session_with_config("");
    let provider = Approved(AtomicUsize::new(0));

    session.set_autostart_enabled(false);
    session.recheck_pending_autostart(&provider);
    assert_eq!(provider.0.load(Ordering::SeqCst), 0, "off is not polled");
    assert_eq!(*session.autostart_state(), AutostartState::Disabled);

    session.set_autostart_state(AutostartState::Unavailable {
        reason: AutostartError::ApprovalRequired,
    });
    session.recheck_pending_autostart(&provider);
    assert_eq!(*session.autostart_state(), AutostartState::Enabled);
    assert_eq!(provider.0.load(Ordering::SeqCst), 1);
}

/// The open preferences window re-reads this snapshot every second (the macOS poll):
/// a read with nothing changed reuses the session's localizer and loads no catalog.
#[test]
fn a_snapshot_with_nothing_changed_loads_no_catalog() {
    let (_dir, session) = session_with_config("");
    let _ = preferences_model(&session);
    let loads = tessera_i18n::catalog_loads_on_this_thread();
    let _ = preferences_model(&session);
    assert_eq!(tessera_i18n::catalog_loads_on_this_thread(), loads);
}

/// The Mac the preview example draws (`macos_preferences_model`) states the facts the app wires
/// for a Mac session: the backend id, the area rules it does not offer and the reason the
/// workspace move is unavailable.
#[test]
fn macos_model_matches_the_example_fixture_facts() {
    use crate::wiring::session_helpers::{NO_WORKSPACE_MOVE_FACTORY, scripted_session};
    use tessera_ui_test_support::test_support::mac_preferences::macos_preferences_model;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let session = scripted_session(path, &NO_WORKSPACE_MOVE_FACTORY);
    let app = preferences_model(&session);
    let mac = macos_preferences_model(session.localizer());

    assert_eq!(
        app.debug.backend.as_ref().map(|backend| &backend.id),
        mac.debug.backend.as_ref().map(|backend| &backend.id)
    );
    assert_eq!(
        app.general.workspace_assignments_unsupported,
        mac.general.workspace_assignments_unsupported
    );
    // The fake enumerates workspaces and has no display geometry, so only the row of the area
    // rules, which the lacking workspace move alone causes, is shared with a real Mac.
    let on_a_mac = unavailable_controls(
        &session.backend,
        session.localizer(),
        false,
        Some(tessera_ui::Platform::MacOs),
    );
    assert_eq!(
        on_a_mac.get("workspaces.assignments"),
        mac.general.unavailable.get("workspaces.assignments")
    );
    assert!(on_a_mac.contains_key("workspaces.assignments"));
}

/// The MCP tools the preferences list are the ones the extensions of the build
/// contribute; the core build contributes none.
#[test]
fn the_mcp_tools_are_the_ones_the_extensions_contribute() {
    use tessera_ui::preferences::McpToolRow;
    let row = |name: &str, mutates| McpToolRow {
        name: name.to_owned(),
        mutates,
    };
    let (_dir, mut session) = session_with_config("");
    session.extensions = crate::Extensions::none();
    assert_eq!(preferences_model(&session).general.mcp_tools, []);

    session.extensions = crate::Extensions::none()
        .with_mcp_tools([row("list_windows", false), row("focus_window", true)]);
    assert_eq!(
        preferences_model(&session).general.mcp_tools,
        [row("list_windows", false), row("focus_window", true)]
    );
}

/// The preferences window is drawn with the block of the design the UI was bound with.
#[test]
fn the_model_is_drawn_in_the_bound_design() {
    use tessera_ui::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;
    let (_dir, mut session) = session_with_config("");
    session.bind_ui(UiBinding::new(Design::MacOs));
    assert_eq!(
        preferences_model(&session).drawn,
        DrawnValues::for_design(Design::MacOs)
    );
}
