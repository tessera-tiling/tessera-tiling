// SPDX-License-Identifier: GPL-3.0-or-later
//! Projects a decoded configuration onto the core state.

use std::sync::Arc;

use tessera_config::{AppConfig, CoreSettings};
use tessera_core::geometry::Insets;
use tessera_core::layout::LayoutOptions;
use tessera_core::{Command, Effect, Policy, Session, apply_command};

use crate::AppError;

/// Why the configuration in effect is projected onto the session. Each cause
/// runs the same ordered steps; the steps a cause skips are named by a `match`
/// on it, and the relayout it ends with carries its own trace cause.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectionCause {
    /// The session starts: the windows are tiled once the controller starts.
    Start,
    /// The file was read again (`SIGHUP`, the tray, a sync import).
    Reload,
    /// Another configuration profile became active.
    ProfileSwitch,
    /// The user restored the layouts from the file.
    ResetLayouts,
    /// The preferences window saved a change: the policy follows the file,
    /// the layout the user sees and the runtime tiling switch stay.
    PreferenceChange,
}

/// The policy `settings` describe, starting from `current` for what the
/// configuration does not own.
///
/// The core setters validate the resize step and the layout cycle; a refusal
/// is reported as the configuration error of that key.
pub(super) fn settings_policy(
    current: &Policy,
    settings: &CoreSettings,
) -> Result<Policy, AppError> {
    checked_policy(current, settings).map_err(|error| AppError::config_error(&error))
}

pub(super) fn checked_policy(
    current: &Policy,
    settings: &CoreSettings,
) -> Result<Policy, tessera_config::ConfigError> {
    let invalid = |reason: tessera_config::InvalidReason, field: &str| reason.at(field);
    let mut policy = current.clone();
    policy.window_frame_margins = settings.window_frame_margins;
    policy.window_minimum_size = settings.window_minimum_size;
    policy.tiling_enabled = settings.tiling_enabled;
    policy.window_max_count = settings.window_max_count;
    policy.new_windows_to_main = settings.new_windows_to_main;
    policy.follow_space_thrown_windows = settings.follow_space_thrown_windows;
    policy.follow_monitor_thrown_windows = settings.follow_monitor_thrown_windows;
    policy.screen_padding.insets = settings.options.margins;
    policy.screen_padding.disabled_on_builtin = settings.disable_padding_on_builtin_display;
    policy.focus_follows_mouse = settings.focus_follows_mouse;
    policy.layout_hud = settings.layout_hud;
    policy.layout_hud_on_space_change = settings.layout_hud_on_space_change;
    policy.window_count_hud = settings.window_count_hud;
    policy.smart_gaps = settings.smart_gaps;
    policy.workspace_auto_back_and_forth = settings.workspace_auto_back_and_forth;
    policy.width_limits = settings.width_limits;
    policy.set_resize_step(settings.resize_step).map_err(|_| {
        invalid(
            tessera_config::InvalidReason::ResizeStepRefused,
            tessera_settings::WINDOW_RESIZE_STEP_KEY,
        )
    })?;
    policy
        .set_configured_layouts(settings.layouts.clone())
        .map_err(|_| invalid(tessera_config::InvalidReason::LayoutsRefused, "layouts"))?;
    Ok(policy)
}

/// Writes the projected configuration settings into the core state.
fn apply_settings(state: &mut Session, settings: CoreSettings) -> Result<(), AppError> {
    let policy = settings_policy(&state.policy, &settings)?;
    let slot = state.layout_slot(None);
    // The policy holds the screen padding: a slot stores no copy of it.
    let options = LayoutOptions {
        margins: Insets::default(),
        ..settings.options
    };
    apply_command(
        state,
        Command::RestoreSlotOptions {
            workspace: slot.workspace,
            output: slot.output,
            options,
        },
    )
    .map_err(|error| AppError::command(&error))?;
    state.policy = Arc::new(policy);
    state.presets = settings.presets;
    Ok(())
}

/// Projects a decoded configuration onto the core state and selects the
/// layout in use (`active-layout`, else the first configured layout).
///
/// Start, reload, profile switch and layout reset all go through it, so they
/// can never disagree. Returns the effects of the selection, without the
/// layout HUD: a restored selection is not announced. Without `can_tile`
/// (diagnostic mode) tiling stays off whatever the file asks, before the
/// selection computes its frames. At [`ProjectionCause::Start`] a layout
/// whose floors exceed the work area is selected untiled and the second
/// value is `true`: the windows are tiled once the area grows.
pub(super) fn apply_config(
    state: &mut Session,
    config: &AppConfig,
    can_tile: bool,
    cause: ProjectionCause,
) -> Result<(Vec<Effect>, bool), AppError> {
    let settings = config
        .project()
        .map_err(|error| AppError::config_error(&error))?;
    apply_settings(state, settings)?;
    state.update_policy(|policy| policy.tiling_enabled &= can_tile);

    // The layout in use when the configuration names one this build knows
    // (inside the cycle or not), the first configured layout otherwise.
    let Some(initial) = config
        .active_layout()
        .or_else(|| config.layouts.first().copied())
    else {
        // An empty cycle stays at the core defaults rather than aborting; the
        // configuration crate already reported the empty key.
        return Ok((Vec::new(), false));
    };

    let mut effects = apply_command(state, Command::SelectLayout(initial))
        .map_err(|error| AppError::command(&error))?
        .effects;
    // The start restores the layout of each output after this: no window leaves an output for
    // the shared layout, which may not be the one it shows.
    let refused = |effect: &Effect| matches!(effect, Effect::Retile { .. });
    let deferred = cause == ProjectionCause::Start && effects.iter().any(refused);
    if deferred {
        effects.retain(|effect| !refused(effect));
    }
    let effects = effects
        .into_iter()
        .filter(|effect| *effect != Effect::ShowLayoutHud)
        .collect();
    Ok((effects, deferred))
}

#[cfg(test)]
mod tests {
    #[test]
    fn initial_layout_defers_unfit_windows_until_work_area_grows() {
        use tessera_core::layout::{LayoutError, LayoutId, WindowId};
        use tessera_core::model::WorkspaceId;
        use tessera_core::observed::Window;
        use tessera_core::overflow::LearnedMinimum;

        let mut state = Session::default();
        let output = OutputId::new(0);
        let id = WindowId::new(1);
        state.set_work_area(output, rect(0, 0, 430, 800));
        let window = Window::new(id, output, WorkspaceId::new(0));
        state.windows.insert(id, window);
        state.record_learned_minimum(
            id,
            LearnedMinimum {
                width: 600,
                height: 100,
            },
        );
        let config = AppConfig {
            layouts: vec![LayoutId::Tall],
            tiling_enabled: true,
            ..AppConfig::default()
        };

        let (_, deferred) =
            apply_config(&mut state, &config, true, ProjectionCause::Start).unwrap();
        assert!(deferred);
        assert!(state.policy.tiling_enabled);
        assert_eq!(state.effective(None).layout(), LayoutId::Tall);
        assert!(matches!(
            state.placements_for_output(output),
            Err(tessera_core::CoreError::Layout(
                LayoutError::FloorsExceedArea
            ))
        ));
        state.set_work_area(output, rect(0, 0, 1000, 800));
        assert_eq!(state.placements_for_output(output).unwrap()[0].window, id);
    }

    use super::*;
    use tessera_core::OutputId;
    use tessera_core::geometry::Rect;

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect::new(x, y, width, height).unwrap()
    }

    #[test]
    fn apply_config_projects_runtime_options_and_selects_first_layout() {
        let mut state = Session::default();
        state.set_work_area(OutputId::new(0), rect(0, 0, 800, 600));
        let config = AppConfig {
            layouts: vec![
                tessera_core::layout::LayoutId::Wide,
                tessera_core::layout::LayoutId::Tall,
            ],
            tiling_enabled: false,
            window_max_count: 3,
            window_margins: true,
            window_margin_size: 4,
            ..AppConfig::default()
        };
        let mut config = config;
        let mut preferences = config.preferences().unwrap();
        preferences.focus_follows_mouse = true;
        preferences.centered_max_width_percent = 45;
        config.set_preferences(&preferences).unwrap();
        apply_config(&mut state, &config, true, ProjectionCause::Reload).unwrap();
        assert_eq!(
            state.effective(None).layout(),
            tessera_core::layout::LayoutId::Wide
        );
        assert!(!state.policy.tiling_enabled);
        assert_eq!(state.policy.window_max_count, 3);
        assert_eq!(
            state.policy.window_frame_margins,
            config.window_frame_margins()
        );
        assert!(state.policy.focus_follows_mouse);
        assert_eq!(state.policy.width_limits.centered_max_percent, 45);
    }

    #[test]
    fn the_builtin_padding_preference_never_picks_the_builtin_output() {
        let mut state = Session::default();
        let mut config = AppConfig::default();
        let mut preferences = config.preferences().unwrap();
        preferences.disable_padding_on_builtin_display = true;
        config.set_preferences(&preferences).unwrap();

        apply_config(&mut state, &config, true, ProjectionCause::Reload).unwrap();

        assert!(state.policy.screen_padding.disabled_on_builtin);
        // The backend identifies the built-in output; the projection never guesses.
        assert!(state.outputs.iter().all(|output| !output.builtin));
    }
}
