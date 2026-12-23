// SPDX-License-Identifier: GPL-3.0-or-later
//! Margin, padding and minimum-size changes from the preferences window.

use super::*;
use crate::wiring::frame_conciliation::trace::RelayoutCause;

/// Applies a margin, padding, minimum-size or work-area change.
pub(super) fn apply(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    match change {
        PreferencesChange::SetMargins(margins) => set_margins(session, margins),
        PreferencesChange::SetWindowMargins(val) => set_window_margins(session, val),
        PreferencesChange::SetPadding(padding) => set_padding(session, padding),
        PreferencesChange::SetPaddingSides {
            top,
            right,
            bottom,
            left,
        } => set_padding_sides(session, top, right, bottom, left),
        PreferencesChange::SetSmartWindowMargins(val) => set_smart_margins(session, val),
        PreferencesChange::SetWindowMinimumWidth(val) => set_minimum_width(session, val),
        PreferencesChange::SetWindowMinimumHeight(val) => set_minimum_height(session, val),
        PreferencesChange::SetDisablePaddingOnBuiltinDisplay(val) => {
            session
                .store
                .edit_prefs(|p| p.disable_padding_on_builtin_display = val)?;
            apply_sizes(session)
        }
        PreferencesChange::SetIgnoreMenuBar(val) => {
            session.update_prefs(|p| p.ignore_menu_bar = val)?;
            // The area each output tiles into follows the preference, either way: read it
            // again and re-tile the outputs whose area changed.
            let before = session.state.work_areas().clone();
            session.observe_backend()?;
            if session.state.work_areas() != before {
                session.retile_all(RelayoutCause::Preferences)?;
            }
            Ok(None)
        }
        _ => Err(misrouted()),
    }
}

fn set_margins(session: &mut App, margins: Margins) -> Result<Option<Announcement>, AppError> {
    if !uniform(margins) {
        return Err(unsupported("window-margin-size"));
    }
    session.store.config.window_margins = margins.top > 0;
    session.store.config.window_margin_size = margins.top;
    apply_sizes(session)
}

fn set_padding(session: &mut App, padding: u32) -> Result<Option<Announcement>, AppError> {
    set_padding_sides(session, padding, padding, padding, padding)
}

fn set_padding_sides(
    session: &mut App,
    top: u32,
    right: u32,
    bottom: u32,
    left: u32,
) -> Result<Option<Announcement>, AppError> {
    session.store.config.screen_padding_top = top;
    session.store.config.screen_padding_right = right;
    session.store.config.screen_padding_bottom = bottom;
    session.store.config.screen_padding_left = left;
    apply_sizes(session)
}

fn set_smart_margins(session: &mut App, val: bool) -> Result<Option<Announcement>, AppError> {
    session.store.config.smart_window_margins = val;
    apply_sizes(session)
}

/// Sets the window-margins switch alone. The size is untouched: a margin
/// size of `0` with the switch on is a state the configuration can hold, so
/// the switch intent must survive a `Margins`-based encoding.
fn set_window_margins(session: &mut App, val: bool) -> Result<Option<Announcement>, AppError> {
    session.store.config.window_margins = val;
    apply_sizes(session)
}

fn set_minimum_width(session: &mut App, val: u32) -> Result<Option<Announcement>, AppError> {
    session.store.config.window_minimum_width = val;
    apply_sizes(session)
}

fn set_minimum_height(session: &mut App, val: u32) -> Result<Option<Announcement>, AppError> {
    session.store.config.window_minimum_height = val;
    apply_sizes(session)
}

/// Saves a size only after checking the projected policy, then retiles where it fits.
pub(super) fn apply_sizes(session: &mut App) -> Result<Option<Announcement>, AppError> {
    // apply_change restores the staged policy and config on refusal.
    let before = session.state.clone();
    session.project_preferences()?;
    let outputs = tessera_core::commands::size_change_outputs(&before, &session.state).map_err(
        |(output, error)| {
            session.announce_windows_do_not_fit(output);
            AppError::command(&error)
        },
    )?;
    session.save_or_keep()?;
    if before.policy != session.state.policy {
        for output in outputs {
            session.push_retile(output, RelayoutCause::Preferences);
        }
        session.flush_effects()?;
    }
    Ok(None)
}

/// Whether all four window margins are equal.
///
/// The configuration has one `window-margin-size`, so per-side margins cannot be stored.
fn uniform(margins: Margins) -> bool {
    margins.top == margins.right && margins.top == margins.bottom && margins.top == margins.left
}
