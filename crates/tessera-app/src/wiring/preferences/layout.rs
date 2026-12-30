// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout changes from the preferences window: the selection, the cycle,
//! the scope, the arrangement and the per-workspace layout.

use super::*;

/// Applies a layout change: the selection, the scope, the arrangement, the area
/// memory and the layout folder.
pub(super) fn apply(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    match change {
        PreferencesChange::SelectLayout(layout) => select(session, layout),
        PreferencesChange::OnOutput { output, change } => on_output(session, output, *change),
        PreferencesChange::CycleLayout { forward } => cycle(session, forward),
        PreferencesChange::SelectScope(choice) => select_scope(session, choice),
        PreferencesChange::SetArrangement(choice) => set_arrangement(session, choice),
        PreferencesChange::SetWorkspaceLayout { workspace, layout } => {
            set_workspace_layout(session, workspace, layout)
        }
        PreferencesChange::SetWorkspaceOutputLayout {
            workspace,
            output,
            layout,
        } => set_workspace_output_layout(session, workspace, &output, layout),
        PreferencesChange::SetWindowResizeStep(percent) => set_resize_step(session, percent),
        PreferencesChange::SetLayoutCycle(cycle) => set_cycle(session, cycle),
        // No configuration key of their own: like the shortcuts that change
        // them, they are saved with the area while the area memory is on.
        PreferencesChange::SetMainPaneCount(count) => {
            dispatch_layout(session, Command::SetMainPaneCount(count as usize))?;
            Ok(None)
        }
        PreferencesChange::SetMainPaneRatio(percent) => {
            dispatch_layout(session, main_pane_ratio(percent))?;
            Ok(None)
        }
        PreferencesChange::SetRestoreLayoutsOnLaunch(val) => {
            session.update_prefs(|p| p.restore_layouts_on_launch = val)?;
            Ok(None)
        }
        PreferencesChange::SetPerWorkspaceLayouts(val) => {
            // Capture the shared choice before the reducer switches to workspace slots.
            let shared = (val
                && session.state.policy.layout_memory == tessera_core::LayoutMemory::Global)
                .then(|| session.state.effective(None).layout());
            session.update_prefs(|prefs| {
                prefs.per_workspace_layouts = val;
                if let Some(layout) = shared {
                    layout.key().clone_into(&mut prefs.active_layout);
                }
            })?;
            session.sync_layout_memory()?;
            // Enabling already saves the live workspace in sync_layout_memory.
            if !val {
                session.persist_workspace_layouts();
            }
            Ok(None)
        }
        // A one-shot recovery, the window's equivalent of the tray's "Restore layouts from
        // the configuration": it rereads the file, after a save that is still open.
        PreferencesChange::ResetLayouts => {
            session.reset_layouts()?;
            Ok(None)
        }
        PreferencesChange::SetLayoutSuggestions(enabled) => {
            session.update_prefs(|p| p.layout_suggestions = enabled)?;
            session.refresh_layout_suggestions();
            Ok(None)
        }
        PreferencesChange::SetCenteredMaxWidth(percent) => {
            session
                .store
                .edit_prefs(|p| p.centered_max_width_percent = percent)?;
            super::margins::apply_sizes(session)
        }
        PreferencesChange::SetAdaptiveColumnMinWidth(mm) => {
            session
                .store
                .edit_prefs(|p| p.adaptive_column_min_width_mm = mm)?;
            super::margins::apply_sizes(session)
        }
        PreferencesChange::ApplyLayoutSuggestion { output } => {
            if !session.accept_layout_suggestion(&output)? {
                return Err(AppError::with_detail(
                    message_ids::LAYOUT_SUGGESTION_NONE,
                    output,
                ));
            }
            Ok(None)
        }
        PreferencesChange::DismissLayoutSuggestion { output } => {
            if !session.dismiss_layout_suggestion(&output)? {
                return Err(AppError::with_detail(
                    message_ids::LAYOUT_SUGGESTION_NONE,
                    output,
                ));
            }
            Ok(None)
        }
        PreferencesChange::AnswerSwap { id, answer } => {
            let answered = match answer {
                tessera_ui::preferences::SwapAnswer::Apply => session.accept_swap_offer(&id),
                tessera_ui::preferences::SwapAnswer::Dismiss => {
                    session.dismiss_swap_offer(&id);
                    Ok(())
                }
                tessera_ui::preferences::SwapAnswer::Undo => session.undo_swap_offer(&id),
            };
            tracing::debug!(offer_id = %id, ?answer, ?answered, "swap answer handled");
            answered?;
            Ok(None)
        }
        PreferencesChange::OpenCustomLayoutsFolder => {
            let directory = session
                .custom_layouts_directory()
                .ok_or_else(|| unsupported("custom-layouts"))?;
            open_directory(session, &directory)?;
            Ok(None)
        }
        _ => Err(misrouted()),
    }
}

/// A shared layout can also leave a monitor other than the command target
/// without room. Check those fallback retiles before the command can save.
fn dispatch_layout(session: &mut App, command: Command) -> Result<(), AppError> {
    session.admit(&command)?;
    if session.state.policy.arrangement == ArrangementMode::Shared {
        let mut candidate = session.state.clone();
        if let Ok(effects) = session.run_command(&mut candidate, command.clone()) {
            for effect in effects {
                if let Effect::Retile { output } = effect
                    && let Err(error) = tessera_core::commands::retile_after_change(
                        &session.state,
                        &candidate,
                        output,
                    )
                {
                    return Err(session.room_error(output, &error));
                }
            }
        }
    }
    dispatch(session, command)
}

fn main_pane_ratio(percent: u32) -> Command {
    Command::SetMainPaneRatio((f64::from(percent) / 100.0).clamp(MIN_MAIN_RATIO, MAX_MAIN_RATIO))
}

/// Applies `change` to the monitor the page showed. A monitor that is gone is refused: the
/// change never goes to another one.
fn on_output(
    session: &mut App,
    output: u32,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    let output = OutputId::new(output);
    if session.state.output(output).is_none() {
        return Err(unsupported("output"));
    }
    let (command, selected) = match change {
        PreferencesChange::SelectLayout(layout) => (Command::SelectLayout(layout), Some(layout)),
        PreferencesChange::SetMainPaneCount(count) => {
            (Command::SetMainPaneCount(count as usize), None)
        }
        PreferencesChange::SetMainPaneRatio(percent) => (main_pane_ratio(percent), None),
        _ => return Err(misrouted()),
    };
    dispatch_layout(
        session,
        Command::OnOutput {
            output,
            command: Box::new(command),
        },
    )?;
    let Some(layout) = selected else {
        return Ok(None);
    };
    persist_layout_selection(session, layout)?;
    Ok(layout_announcement(session, layout))
}

fn select(session: &mut App, layout: LayoutId) -> Result<Option<Announcement>, AppError> {
    dispatch_layout(session, Command::SelectLayout(layout))?;
    persist_layout_selection(session, layout)?;
    Ok(layout_announcement(session, layout))
}

fn cycle(session: &mut App, forward: bool) -> Result<Option<Announcement>, AppError> {
    dispatch_layout(session, Command::CycleLayout { forward })?;
    let layout = session
        .state
        .effective(session.state.command_output())
        .layout();
    persist_layout_selection(session, layout)?;
    Ok(layout_announcement(session, layout))
}

fn select_scope(session: &mut App, choice: ScopeChoice) -> Result<Option<Announcement>, AppError> {
    match choice {
        ScopeChoice::AllOutputs => {
            dispatch(session, Command::SelectScope(TilingScope::AllOutputs))?;
            Ok(Some(Announcement::Scope(None)))
        }
        // `OutputId` is numeric and the core owns no name index; only the
        // backend snapshot can map a RandR name to an id.
        ScopeChoice::Output(output_name) => {
            let output = session
                .translator
                .output_names()
                .iter()
                .find_map(|(id, name)| (name == &output_name).then_some(*id))
                .ok_or_else(|| unsupported(&output_name))?;
            dispatch(session, Command::SelectScope(TilingScope::Output(output)))?;
            Ok(Some(Announcement::Scope(Some(output_name))))
        }
    }
}

fn set_arrangement(
    session: &mut App,
    choice: ArrangementChoice,
) -> Result<Option<Announcement>, AppError> {
    let mode = match choice {
        ArrangementChoice::Shared => ArrangementMode::Shared,
        ArrangementChoice::IndependentPerOutput => ArrangementMode::IndependentPerOutput,
    };

    dispatch(session, Command::SelectArrangement(mode))?;
    Ok(Some(Announcement::Arrangement(choice)))
}

fn set_workspace_layout(
    session: &mut App,
    workspace: u32,
    layout: LayoutId,
) -> Result<Option<Announcement>, AppError> {
    let id = CoreWorkspaceId::new(workspace);
    session.apply(Command::SetWorkspaceLayout {
        workspace: id,
        layout,
    })?;
    // What the core remembers for the workspace is what the file
    // keeps: with the memory global it remembers nothing, so the key
    // is never written. A value the file cannot hold is not saved
    // and not reported as applied: the layout is in force for this run, but
    // the user is told it will not survive.
    let mut unsaved = None;
    if let Some(saved) = session.state.workspace_layout(id) {
        match session
            .store
            .config
            .set_workspace_layout(workspace, saved.shared.layout)
        {
            Ok(_) => session.save_or_keep()?,
            Err(malformed) => unsaved = Some(AppError::malformed_layout(&malformed)),
        }
    }
    session.flush_effects()?;
    unsaved.map_or(Ok(None), Err)
}

/// Stage the implicit switch without persisting it or applying intermediate
/// frames. The picked output will be checked and retiled by its own command.
fn stage_independent_layouts(session: &mut App, picked: Option<OutputId>) -> Result<(), AppError> {
    let switch = Command::SelectArrangement(ArrangementMode::IndependentPerOutput);
    session.admit(&switch)?;
    let before = session.state.clone();
    tessera_core::apply_command(&mut session.state, switch)
        .map_err(|error| AppError::command(&error))?;
    session.restore_monitors_after(ArrangementMode::Shared)?;
    for output in session.state.tiled_outputs() {
        if Some(output) != picked {
            let effect =
                tessera_core::commands::retile_after_change(&before, &session.state, output)
                    .map_err(|error| session.room_error(output, &error))?;
            session.effects.push(effect);
        }
    }
    session
        .store
        .edit_prefs(|prefs| prefs.independent_layouts_per_output = true)
}

/// Saves the layout of `workspace` on the monitor `output` (its label in the window).
///
/// The file keys a monitor by its storage key, which is the label unless the backend gives
/// a stabler one. With the per-area memory off the layout is the monitor's own, as with
/// the arrangement; with it on, the area's entry grows an output entry. The session follows
/// only when `workspace` is the one it is on.
pub(in crate::wiring) fn set_workspace_output_layout(
    session: &mut App,
    workspace: u32,
    output: &str,
    layout: LayoutId,
) -> Result<Option<Announcement>, AppError> {
    let id = session
        .translator
        .output_names()
        .iter()
        .find_map(|(id, name)| (name == output).then_some(*id))
        .ok_or_else(|| unsupported(output))?;
    let key = session
        .translator
        .output_keys()
        .get(&id)
        .map_or_else(|| output.to_owned(), |key| key.key.clone());
    let area = CoreWorkspaceId::new(workspace);
    let switching = session.state.policy.arrangement == tessera_core::ArrangementMode::Shared;
    if switching {
        let visible = !session.per_workspace_layouts_enabled()
            || area == session.state.workspace
            || area == session.state.live_workspace(Some(id));
        stage_independent_layouts(session, visible.then_some(id))?;
    }
    session.apply(Command::SetWorkspaceOutputLayout {
        workspace: area,
        output: id,
        layout,
    })?;
    let saved = if session.per_workspace_layouts_enabled() {
        // On the active workspace the pick is for what the monitor shows.
        let area = if area == session.state.workspace {
            session.state.live_workspace(Some(id))
        } else {
            area
        };
        let workspace = area.raw();
        let entry = tessera_config::WorkspaceLayoutEntry::plain(layout);
        // The output entry needs the area's own entry first; it takes the layout
        // the area shows now.
        let own = session
            .state
            .stored_layout(Some(area), None)
            .map(tessera_core::model::SlotLayout::layout)
            .or_else(|| {
                session
                    .store
                    .config
                    .workspace_layouts()
                    .get(&workspace)
                    .copied()
            })
            .unwrap_or_else(|| session.state.effective(None).user().layout());
        session
            .store
            .config
            .set_workspace_output_layout_entry(workspace, &key, entry.clone())
            .and_then(|stored| {
                if stored {
                    return Ok(true);
                }
                session.store.config.set_workspace_layout(workspace, own)?;
                session
                    .store
                    .config
                    .set_workspace_output_layout_entry(workspace, &key, entry)
            })
    } else {
        session.store.config.set_output_layout(&key, layout, None)
    };
    saved.map_err(|malformed| AppError::malformed_layout(&malformed))?;
    // The session keeps the pick when this save fails, so the monitor follows it all the same.
    let written = session.save();
    session.layout_suggestions.mark_explicit(&key);
    let follows = session.state.workspace == area || !session.per_workspace_layouts_enabled();
    if switching {
        session.resume_custom_layouts();
    }
    session.flush_effects()?;
    // The entry above names the layout only, and a pick of the layout in force changes no
    // slot, so the command saves nothing: the main pane goes back into the file here.
    session.persist_workspace_layout(area);
    written?;
    if follows {
        return Ok(layout_announcement(session, layout));
    }
    Ok(None)
}

fn set_cycle(session: &mut App, cycle: Vec<LayoutId>) -> Result<Option<Announcement>, AppError> {
    session.store.config.layouts = cycle;
    // A new order does not change the layout in use: it is stored as such, or
    // the next start would select the cycle's new first entry instead.
    let in_use = session.state.effective(None).user().layout();
    persist_layout_selection(session, in_use)?;
    // The cycle shortcut walks the core's copy, so it follows the save at once.
    session.project(ProjectionCause::PreferenceChange)?;
    Ok(None)
}

fn set_resize_step(session: &mut App, percent: f64) -> Result<Option<Announcement>, AppError> {
    session.update_prefs(|p| p.window_resize_step = percent)?;
    session.project(ProjectionCause::PreferenceChange)?;
    Ok(None)
}

/// Whether the HUD announces a layout change.
///
/// The flag is read from the running configuration, so a change the user just
/// made in the preferences window takes effect immediately.
fn layout_hud_enabled(session: &App) -> bool {
    !session.state.layout_hud_silenced()
        && session
            .store
            .config
            .preferences()
            .is_ok_and(|preferences| preferences.enables_layout_hud)
}

/// The layout announcement for a layout change, when the HUD wants it.
///
/// The announcement is produced only when the user asked for the layout HUD:
/// a HUD that stays silent is the point of `enables-layout-hud`, so the
/// announcement never reaches the notifier while the flag is off.
fn layout_announcement(session: &App, layout: LayoutId) -> Option<Announcement> {
    layout_hud_enabled(session).then_some(Announcement::Layout(layout))
}

/// Persists the selected layout as the layout in use (`active-layout`).
///
/// The cycle order is the user's: only `SetLayoutCycle` changes it, so the
/// selection is stored apart from it and restored at the next start.
///
/// With one layout for every area it names the shared one, which a pick for one monitor
/// leaves as it is.
fn persist_layout_selection(session: &mut App, layout: LayoutId) -> Result<(), AppError> {
    let layout = if session.per_workspace_layouts_enabled() {
        layout
    } else {
        session.state.effective(None).user().layout()
    };
    session.update_prefs(|prefs| prefs.active_layout = layout.key().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wiring::session_helpers::session_with_config;

    /// A Layouts gallery move writes the moved cycle as `layouts` in `tessera.yml`.
    #[test]
    fn a_gallery_move_writes_the_layouts_cycle() {
        let (dir, mut session) = session_with_config("");
        apply(
            &mut session,
            PreferencesChange::SetLayoutCycle(vec![LayoutId::Wide, LayoutId::Tall]),
        )
        .expect("the gallery move applies");

        let path = dir.path().join("tessera.yml");
        let (saved, diagnostics) = tessera_config::load_config(&path).expect("the file reads back");
        assert!(
            diagnostics.is_empty(),
            "the saved file is clean: {diagnostics:?}"
        );
        assert_eq!(saved.layouts, [LayoutId::Wide, LayoutId::Tall]);
    }
}
