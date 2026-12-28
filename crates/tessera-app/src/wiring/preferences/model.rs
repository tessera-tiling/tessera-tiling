// SPDX-License-Identifier: GPL-3.0-or-later
//! The snapshot the preferences window renders, Debug tab rows included.

use super::*;
use crate::wiring::diagnostics::{CONFIG_RULE_SELECTOR_UNSUPPORTED, unsupported_selector_args};
use tessera_i18n::{Message, ids};
use tessera_ui::preferences::{DiagnosticRow, DivergenceRow, FileWarning, window_code};
use tessera_ui::view_model::UiStyleChoice;

/// The catalog id the Debug tab renders an observation failure of `stage`
/// with, for a host whose grant sits in the Accessibility pane.
pub fn observation_stage_message_id(stage: ObservationStage) -> Message {
    observation_stage_message_id_in(
        stage,
        tessera_ui::preferences::pages::permission::PermissionPane::default(),
    )
}

/// The catalog id the Debug tab renders an observation failure of `stage` with, naming `pane`
/// where the text sends the user to Settings.
pub fn observation_stage_message_id_in(
    stage: ObservationStage,
    pane: tessera_ui::preferences::pages::permission::PermissionPane,
) -> Message {
    match stage {
        ObservationStage::Snapshot => ids::UI_DEBUG_OBSERVATION_STAGE_SNAPSHOT,
        ObservationStage::EventDrain => ids::UI_DEBUG_OBSERVATION_STAGE_EVENT_DRAIN,
        ObservationStage::WorkspaceData => ids::UI_DEBUG_OBSERVATION_STAGE_WORKSPACE_DATA,
        ObservationStage::ActiveWindow => ids::UI_DEBUG_OBSERVATION_STAGE_ACTIVE_WINDOW,
        ObservationStage::LockModifierMasks => ids::UI_DEBUG_OBSERVATION_STAGE_LOCK_MODIFIER_MASKS,
        ObservationStage::WindowMetadata => ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_METADATA,
        ObservationStage::WorkArea => ids::UI_DEBUG_OBSERVATION_STAGE_WORK_AREA,
        ObservationStage::Settle => ids::UI_DEBUG_OBSERVATION_STAGE_SETTLE,
        ObservationStage::Integration => ids::UI_DEBUG_OBSERVATION_STAGE_INTEGRATION,
        ObservationStage::WindowList => pane.window_list_stage_id(),
        ObservationStage::WindowRead => ids::UI_DEBUG_OBSERVATION_STAGE_WINDOW_READ,
    }
}

fn observation_failure_row(
    failure: &ObservationFailure,
    pane: tessera_ui::preferences::pages::permission::PermissionPane,
) -> DiagnosticRow {
    DiagnosticRow {
        message_id: observation_stage_message_id_in(failure.stage, pane),
        args: vec![("detail", failure.detail.clone())],
    }
}

/// The Debug tab row for a tiling operation the backend lacks, naming it in words.
fn missing_operation_row(
    operation: tessera_backend::BackendOperation,
    localizer: &tessera_i18n::Localizer,
) -> DiagnosticRow {
    use tessera_backend::BackendOperation as Op;
    let name = match operation {
        Op::WindowEnumerate => Some(ids::UI_OPERATION_WINDOW_ENUMERATE),
        Op::WindowObserve => Some(ids::UI_OPERATION_WINDOW_OBSERVE),
        Op::WindowGeometryRead => Some(ids::UI_OPERATION_WINDOW_GEOMETRY_READ),
        Op::WindowMove => Some(ids::UI_OPERATION_WINDOW_MOVE),
        Op::WindowResize => Some(ids::UI_OPERATION_WINDOW_RESIZE),
        Op::WindowFocusRead => Some(ids::UI_OPERATION_WINDOW_FOCUS_READ),
        Op::OutputEnumerate => Some(ids::UI_OPERATION_OUTPUT_ENUMERATE),
        Op::OutputGeometryRead => Some(ids::UI_OPERATION_OUTPUT_GEOMETRY_READ),
        Op::OutputObserve => Some(ids::UI_OPERATION_OUTPUT_OBSERVE),
        // Only tiling-required operations reach this row; others keep their machine id.
        _ => None,
    };
    DiagnosticRow {
        message_id: ids::UI_DEBUG_OPERATION_ABSENT,
        args: vec![(
            "operation",
            name.map_or_else(|| operation.as_str().to_owned(), |id| localizer.text(id)),
        )],
    }
}

fn workspace_warning_row(warning: &WorkspaceWarning) -> DiagnosticRow {
    match *warning {
        WorkspaceWarning::LayoutIndexOutOfRange { index } => DiagnosticRow {
            message_id: ids::UI_DEBUG_WORKSPACE_INDEX_OUT_OF_RANGE,
            args: vec![("index", index.to_string())],
        },
        WorkspaceWarning::AssignmentOutOfRange { window, index } => DiagnosticRow {
            message_id: ids::UI_DEBUG_WORKSPACE_ASSIGNMENT_OUT_OF_RANGE,
            args: vec![
                ("window", window_code(window)),
                ("index", index.to_string()),
            ],
        },
        WorkspaceWarning::AssignmentWithoutWorkspaces { window } => DiagnosticRow {
            message_id: ids::UI_DEBUG_WORKSPACE_ASSIGNMENT_WITHOUT_WORKSPACES,
            args: vec![("window", window_code(window))],
        },
        WorkspaceWarning::AssignmentCapability { window, operation } => DiagnosticRow {
            message_id: if operation == tessera_backend::BackendOperation::WindowMove {
                ids::UI_DEBUG_RULE_MONITOR_UNAVAILABLE
            } else {
                ids::UI_DEBUG_RULE_WORKSPACE_UNAVAILABLE
            },
            args: vec![("window", window_code(window))],
        },
        WorkspaceWarning::AssignmentAmbiguousMonitor { window } => DiagnosticRow {
            message_id: ids::UI_DEBUG_RULE_MONITOR_AMBIGUOUS,
            args: vec![("window", window_code(window))],
        },
    }
}

/// The looks the Appearance row offers, from the providers that can open (a stand-in that only
/// reports a missing provider offers nothing; a stored look it names still resolves to it and is
/// refused, so the session runs `auto` and the file keeps the value). A process
/// fixes them once: a plugin library is loaded at most once.
fn ui_style_choices() -> Vec<UiStyleChoice> {
    static CHOICES: std::sync::LazyLock<Vec<UiStyleChoice>> = std::sync::LazyLock::new(|| {
        tessera_ui::view_model::ui_style_choices_for(
            &crate::platform::ui_registry().installed_ids(),
        )
    });
    CHOICES.clone()
}

/// Builds the preferences snapshot the UI renders from the session.
///
/// The snapshot is rebuilt on every preferences window opening, so it always
/// reflects the current configuration and core state.
pub fn preferences_model(session: &App) -> PreferencesModel {
    preferences_model_with(session, crate::platform::UiEnvironment::from_process())
}

/// [`preferences_model`] with the environment seam handed in. The `TESSERA_UI`
/// override is read from the seam, so the model logic never touches the process
/// environment itself.
fn preferences_model_with(
    session: &App,
    environment: &crate::platform::UiEnvironment,
) -> PreferencesModel {
    let config = session.config();
    let state = session.state();
    let mut model = PreferencesModel::from_config(config, session.localizer());
    super::overrides::mark(&session.store, &mut model, environment.forced().is_some());
    session.updates.project(&mut model.general.updates);
    model.configuration_fault = session
        .store
        .fault
        .as_ref()
        .map(|f| f.view(session.localizer()));
    model.stopped = session.store.stopped;
    // `TESSERA_UI` outranks the stored `ui-style`. Names match the way the
    // provider resolution matches them. A forced name this build has no look
    // for reads as `auto`, which is what the row shows for a look it cannot
    // offer.
    if let Some(forced) = environment.forced() {
        model.general.ui_style = tessera_ui::view_model::ui_style_for_name(forced)
            .unwrap_or(tessera_settings::UiStyle::AUTO);
    }
    model.drawn = session.drawn();
    model.welcome = session.welcome();
    // What the last registration reported, kept by the session: no new read
    // of the display server. A registration that did not happen is carried
    // as such, never as "no collisions". Each collision lands on the command
    // its binding was for; a collision for an id the window does not list
    // (`swap-screen-N`) has no combination to show.
    let registration = session.shortcuts.registration.as_deref();
    model.shortcuts.registration = if registration.is_some() {
        tessera_ui::ShortcutRegistration::Registered
    } else if session.shortcuts.disconnected {
        tessera_ui::ShortcutRegistration::Disconnected
    } else {
        tessera_ui::ShortcutRegistration::NotRegistered
    };
    // The throw rows are hidden without the workspace move; their collisions are not counted.
    let collision_row = |model: &PreferencesModel, command: &str, owner: String| {
        if command.starts_with("throw-space") && !session.workspace_assignments_supported() {
            return None;
        }
        let accelerator = model.shortcuts.command_accelerators.get(command)?.clone();
        Some(tessera_ui::ShortcutCollisionRow {
            command: command.to_owned(),
            accelerator,
            owner,
        })
    };
    let collisions: Vec<_> = registration
        .unwrap_or_default()
        .iter()
        .filter_map(|collision| {
            collision_row(
                &model,
                &collision.binding.action.as_str(),
                shortcut_collision_text(session.localizer(), collision),
            )
        })
        .collect();
    model.shortcuts.collisions = collisions;
    // Only a chord another owner really holds is a conflict; one the session cannot
    // register holds no one.
    model.shortcuts.collision_holders = registration
        .unwrap_or_default()
        .iter()
        .filter(|collision| {
            session.workspace_assignments_supported()
                || !collision.binding.action.as_str().starts_with("throw-space")
        })
        .map(|collision| {
            (
                collision.binding.action.as_str().to_owned(),
                shortcut_collision_holder(session.localizer(), collision),
            )
        })
        .collect();

    // The start-at-login state the session cached from the platform provider (the one
    // the tray toggles too); a state nobody could read is unavailable, not off.
    model.application.autostart = session.autostart_state().clone();

    // Whether windows are organized now (the header switch), not what the file asks for.
    model.tiling_enabled = state.policy.tiling_enabled;
    model.permission_pane = session.ui.permission_pane;
    model.window_lists_unreadable = session
        .diagnostics
        .observation_failures()
        .iter()
        .any(|failure| failure.stage == ObservationStage::WindowList);
    // The look is neither configuration nor the session's: the selected UI
    // provider draws every snapshot in its own (`tessera_ui::UiRegistry`).
    let shared = state.effective(None);
    // What the controls of the Layouts page change, so the page shows the entry they write.
    let in_use = state.effective(state.command_output());
    model.selected_layout = in_use.layout();
    // The choice the session started with, as `--debug-info` reports it.
    model.debug.ui_provider = session.ui.choice.clone();
    model.debug.runtime = runtime_facts(session);
    model.debug.last_write_failure = session.store.last_write_failure.clone();
    model.debug.window_sizes_unsaved = session.store.window_sizes_unsaved;
    model.debug.first_arrangement_failure = session.problems.first_failure.clone();
    model.debug.log_folder = crate::platform::dirs()
        .ok()
        .and_then(|d| d.log_file("tessera"))
        .and_then(|p| p.parent().map(|p| p.display().to_string()));
    model.debug.file_warnings = session
        .store
        .file_warnings
        .iter()
        .map(|d| {
            use tessera_ui::preferences::UnusedReason;
            let reason = d.text(&session.localizer);
            let (row, kind) = match &d.field {
                Some(key) => (
                    match session.store.line_number(key) {
                        Some(n) => format!("{n}  {key} — {reason}"),
                        None => format!("{key} — {reason}"),
                    },
                    if d.is_unsupported_key() {
                        UnusedReason::Unknown
                    } else {
                        UnusedReason::Value
                    },
                ),
                None => (reason, UnusedReason::Unnamed),
            };
            FileWarning {
                row,
                name: d.field.as_ref().unwrap_or(&d.code).clone(),
                kind,
            }
        })
        .collect();
    model
        .debug
        .file_warnings
        .extend(
            model
                .debug
                .config_decode_failures
                .iter()
                .map(|row| FileWarning {
                    row: session.localizer.text(row.message_id),
                    name: row.message_id.as_str().to_owned(),
                    kind: Default::default(),
                }),
        );
    // Read again on every build: the state is what is on disk now, not what the window opened with.
    model.debug.integration = session
        .ui
        .integration
        .as_ref()
        .map(|provider| tessera_ui::IntegrationHandle::new(std::sync::Arc::clone(provider)));
    model.debug.backend = Some(backend_facts(session));
    model.main_pane_count = u32::try_from(in_use.options.main_pane_count).unwrap_or(u32::MAX);
    model.main_pane_ratio_percent = (in_use.options.main_pane_ratio * 100.0).round() as u32;
    model.scope = match state.policy.scope {
        TilingScope::AllOutputs => ScopeChoice::AllOutputs,
        TilingScope::Output(output) => ScopeChoice::Output(
            session
                .translator
                .output_names()
                .get(&output)
                .cloned()
                .unwrap_or_else(|| output.raw().to_string()),
        ),
    };
    model.outputs = session
        .translator
        .output_names()
        .values()
        .cloned()
        .collect();
    use tessera_backend::BackendOperation;
    model.monitors = session
        .translator
        .output_names()
        .iter()
        .map(|(id, name)| (id.raw(), name.clone()))
        .collect();
    // The physical connector of each monitor, as the backend observed it; `None` where the
    // platform exposes none.
    model.monitor_connectors = session
        .translator
        .output_names()
        .keys()
        .map(|id| {
            (
                id.raw(),
                session.translator.output_connectors().get(id).cloned(),
            )
        })
        .collect();
    // Moving a window to a monitor needs the adapter's window move.
    model.monitor_move_targets = if session
        .backend
        .capabilities()
        .is_available(BackendOperation::WindowMove)
    {
        model.monitors.clone()
    } else {
        Vec::new()
    };
    // The size of each monitor (its whole frame, not the work area its panels
    // leave) and the monitor the focus is on: the areas page shows both.
    model.monitor_sizes = state
        .monitor_frames()
        .iter()
        .map(|(id, area)| (id.raw(), (area.width(), area.height())))
        .collect();
    model.focused_output = state.focused_output().map(|id| id.raw());
    model.layout_output = state
        .resolve_scope(None)
        .ok()
        .and_then(|scope| scope.slot.output)
        .map(|id| id.raw());
    model.workspace_identities = session.translator.identities.by_number();
    // Named by position: the ids of Windows desktops start at 1 and can have gaps.
    model.workspace_layout_rows = (0..)
        .zip(state.workspaces.iter().map(|known| known.id.raw()))
        .map(
            |(position, workspace)| tessera_ui::preferences::WorkspaceLayoutRow {
                workspace,
                // The name the window manager gave the workspace; a blank or
                // missing one takes the localized numbered fallback, in
                // the session language: the adapter leaves it empty.
                name: tessera_ui::preferences::workspace_display_name(
                    session.localizer(),
                    position,
                    session
                        .translator
                        .workspace_names()
                        .get(position as usize)
                        .map(String::as_str),
                ),
                layout: if workspace == state.workspace.raw() {
                    shared.layout()
                } else {
                    state
                        .workspace_layout(CoreWorkspaceId::new(workspace))
                        .map(|layouts| layouts.shared.layout)
                        .or_else(|| config.workspace_layouts().get(&workspace).copied())
                        .unwrap_or(shared.layout())
                },
            },
        )
        .collect();
    // On the workspace in use, the layout in force on each monitor.
    let live = session.translator.output_names().iter().map(|(id, label)| {
        let entry = state.effective(Some(*id));
        (state.workspace.raw(), label.clone(), entry.layout())
    });
    // The file keys a monitor by its storage key; the model names it by its label.
    let saved = model
        .workspace_layout_rows
        .iter()
        .filter(|row| row.workspace != state.workspace.raw())
        .flat_map(|row| {
            let stored = config.workspace_output_layout_entries(row.workspace);
            session
                .translator
                .output_names()
                .iter()
                .filter_map(move |(id, label)| {
                    let key = session
                        .translator
                        .output_keys()
                        .get(id)
                        .map_or(label.as_str(), |key| key.key.as_str());
                    stored
                        .get(key)
                        .map(|entry| (row.workspace, label.clone(), entry.layout))
                })
                .collect::<Vec<_>>()
        });
    model.workspace_output_layouts = live.chain(saved).collect();
    model.active_workspace = state.workspace.raw();
    model.layout_suggestions = session.layout_suggestion_rows();
    model.swap_offer = session.swap_search_outcome().and_then(|outcome| {
        let tessera_core::layout::SwapSearchResult::Found(choice) = &outcome.result else {
            return None;
        };
        let layout = match choice {
            tessera_core::layout::SwapChoice::Builtin(layout) => session
                .localizer()
                .text(tessera_ui::preferences::layout_message(*layout)),
            tessera_core::layout::SwapChoice::Custom(key) => {
                tessera_core::text::sanitize_text(key, tessera_core::text::WINDOW_LABEL_MAX_CHARS)
            }
        };
        Some(tessera_ui::preferences::SwapOfferRow {
            id: outcome.id.clone(),
            outside_cycle: match choice {
                tessera_core::layout::SwapChoice::Builtin(layout) => {
                    !state.configured_layouts().contains(layout)
                }
                tessera_core::layout::SwapChoice::Custom(_) => true,
            },
            layout,
            conflict: session
                .swap_error(&outcome.refusal)
                .render_cause(session.localizer())?,
        })
    });
    model.swap_undo = session.swap_undo_offer().and_then(|offer| {
        let [left, right] = offer.refusal.destinations.as_slice() else {
            return None;
        };
        let name = |id| {
            let identity = &session.state.window(id)?.observed.identity;
            let name = identity
                .app_names
                .first()
                .map(|name| name.as_ref())
                .or_else(|| (!identity.class.is_empty()).then_some(identity.class.as_ref()))?;
            let name =
                tessera_core::text::sanitize_text(name, tessera_core::text::WINDOW_LABEL_MAX_CHARS);
            (!name.is_empty()).then_some(name)
        };
        let anonymous = || session.localizer().text("swap-conflict-anonymous");
        let first = name(left.window).unwrap_or_else(anonymous);
        let second = name(right.window).unwrap_or_else(anonymous);
        let receipt = if first == second {
            session
                .localizer()
                .text_with_pairs("swap-offer-receipt-one", &[("app", first)])
        } else {
            session.localizer().text_with_pairs(
                "swap-offer-receipt",
                &[("first", first), ("second", second)],
            )
        };
        Some(tessera_ui::preferences::SwapUndoRow {
            id: offer.id.clone(),
            receipt,
        })
    });
    model.rule_monitor_choices = session
        .translator
        .output_keys()
        .iter()
        .filter_map(|(output, key)| {
            let name = session.translator.output_names().get(output)?;
            tessera_core::rules::StableMonitor::new(key.key.clone(), name.clone())
        })
        .collect();
    model.workspace_assignment_rows = config
        .window_workspaces()
        .into_iter()
        .map(|rule| tessera_ui::preferences::WorkspaceAssignmentRow {
            id: rule.id,
            window_titles: rule.window_titles,
            destination: rule.destination.clone(),
            enabled: rule.enabled,
        })
        .collect();
    let output_keys = session.translator.output_keys();
    model.rule_monitor_aliases = model
        .workspace_assignment_rows
        .iter()
        .filter_map(|row| {
            use tessera_backend::RuleMonitorResolution;
            let tessera_core::DestinationMonitor::Stable(saved) = &row.destination.monitor else {
                return None;
            };
            match tessera_backend::resolve_rule_monitor(&row.destination.monitor, output_keys) {
                RuleMonitorResolution::Ambiguous => Some((saved.key().to_owned(), None)),
                RuleMonitorResolution::Connected(id) if output_keys[&id].key != saved.key() => {
                    Some((saved.key().to_owned(), Some(output_keys[&id].key.clone())))
                }
                _ => None,
            }
        })
        .collect();
    model.arrangement = match state.policy.arrangement {
        ArrangementMode::Shared => ArrangementChoice::Shared,
        ArrangementMode::IndependentPerOutput => ArrangementChoice::IndependentPerOutput,
    };

    model.shortcuts.primary = crate::wiring::shortcuts::primary_modifier(session.platform);
    model.general.decorations_support = session.decorations_support();
    model.general.unavailable = unavailable_controls(
        &session.backend,
        session.localizer(),
        crate::platform::in_flatpak_sandbox(),
        session.platform,
    );
    if let Some(reason) = session.tray_availability.reason() {
        model.general.unavailable.insert(
            tessera_ui::preferences::edit::ControlId::ShowTrayIcon
                .id()
                .to_owned(),
            reason.text(session.localizer()),
        );
    }
    model.general.notification_access = crate::platform::notification_access();
    model.general.terms = tessera_ui::session_terms(session.platform);
    model.general.ui_styles = ui_style_choices();
    model.general.workspace_assignments_unsupported = (!session.workspace_assignments_supported())
        .then(|| {
            session
                .localizer()
                .text("ui-workspace-assignments-unsupported")
        });
    model.general.mcp_listener = session.mcp.listener;
    model.general.mcp_listener_failure = session.mcp.failure.clone();
    model.general.mcp_tools = session.extensions().mcp_tools().to_vec();
    model.general.agent_revision = session.mcp.revision;
    model.general.agent_activity = session.mcp.activity.clone();
    model.general.agent_undo = session.mcp.undo;
    model.layouts.active_cycle = config.layouts.clone();
    model.debug.diagnostic_summary = Some(tessera_ui::preferences::DiagnosticSummary {
        layout: model.selected_layout,
        scope: model.scope.clone(),
        arrangement: model.arrangement,
        main_pane_count: model.main_pane_count,
        main_pane_ratio: in_use.options.main_pane_ratio,
        outputs: model.outputs.clone(),
        window_count: state.windows.len(),
        managed_window_count: state.managed_window_count(),
        tiling_enabled: state.policy.tiling_enabled,
        divergences: session
            .last_reconciliation()
            .divergences
            .iter()
            .map(|divergence| DivergenceRow {
                divergence: *divergence,
                app: session.window_app(divergence.window),
            })
            .collect(),
        geometry_outcomes: session.last_reconciliation().explained.clone(),
        missing_operations: session
            .missing_tiling_operations()
            .into_iter()
            .map(|operation| missing_operation_row(operation, session.localizer()))
            .collect(),
        observation_failures: session
            .diagnostics
            .observation_failures()
            .iter()
            .map(|failure| observation_failure_row(failure, session.ui.permission_pane))
            .collect(),
        workspace_layout_warnings: session
            .diagnostics
            .workspace_layout_warnings()
            .iter()
            .map(workspace_warning_row)
            .collect(),
        workspace_assignment_diagnostics: session
            .diagnostics
            .assignment_warnings()
            .iter()
            .map(workspace_warning_row)
            .collect(),
        config_warnings: session
            .diagnostics
            .unsupported_selectors()
            .iter()
            .map(|selector| DiagnosticRow {
                message_id: CONFIG_RULE_SELECTOR_UNSUPPORTED,
                args: unsupported_selector_args(selector.field, session.backend.id()),
            })
            .chain(config.unknown_layout_shortcuts().map(|key| DiagnosticRow {
                message_id: ids::ERROR_CONFIG_UNKNOWN_LAYOUT_SHORTCUT,
                args: vec![("field", key.to_owned())],
            }))
            .collect(),
    });
    model.about = about_facts(session);
    model.program_license = session.extensions.program_license();
    model.layouts.custom_layouts = session.custom_layout_rows();
    model.extension = session.license_access().clone();
    model.features = session.extensions.license.granted(session.license_access());
    model.pages = session
        .extensions
        .sections
        .iter()
        .filter(|section| model.features.shows(section.requires))
        .filter_map(|section| {
            session
                .extensions
                .pages
                .state(section.id, session)
                .map(|state| (section.id.id().to_owned(), state))
        })
        .collect();
    model.fill_desktop_copy(session_desktop(session));

    model
}

mod about;
mod controls;
mod reasons;
use about::{about_facts, backend_facts, runtime_facts, session_desktop};
pub(crate) use controls::unavailable_controls;
pub use reasons::shortcut_collision_holder;
pub use reasons::shortcut_collision_text;
#[cfg(test)]
mod private_state;
#[cfg(test)]
mod tests;
