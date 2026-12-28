// SPDX-License-Identifier: GPL-3.0-or-later
//! User feedback for window size refusals and the resulting overflow actions.

use tessera_core::overflow::{OverflowPolicy, configured_minimum_exceeds};
use tessera_core::text::{WINDOW_LABEL_MAX_CHARS, sanitize_text};

use super::{
    App, AppError, CoreError, HudMessage, HudNotice, ObservationStage, OutputId, WindowId,
};

impl App {
    /// What a notice calls `window`: its title, or its id when it has none or cannot be read.
    pub(in crate::wiring) fn window_label(&mut self, window: WindowId) -> String {
        let title = match self.backend.window_metadata(window) {
            Ok(Some(metadata)) => metadata.title,
            Ok(None) => String::new(),
            Err(error) => {
                let mut args = tessera_i18n::FluentArgs::new();
                args.set("id", window.raw().to_string());
                args.set("error", error.to_string());
                let detail = self
                    .localizer
                    .text_with(crate::message_ids::OBSERVATION_WINDOW_FAILED, &args);
                self.record_observation_failure(ObservationStage::WindowMetadata, detail);
                String::new()
            }
        };
        hud_window_label(&title, window)
    }

    /// Announces the applied overflow policy in the HUD.
    ///
    /// The warning is off by default: the policy is visible in the layout
    /// itself, so the HUD only speaks up when the user asked for it.
    pub(in crate::wiring) fn announce_overflow(
        &mut self,
        window: WindowId,
        policy: OverflowPolicy,
    ) {
        if self.state.presentation_mode {
            return;
        }
        // A float or a move caused by size limits is never silent; the
        // preference only gates the quieter shrink of the neighbours.
        let always = policy != OverflowPolicy::ShrinkNeighbors;
        let enabled = always
            || self
                .store
                .config
                .preferences()
                .is_ok_and(|preferences| preferences.overflow_hud_warning);
        if !enabled {
            return;
        }

        let window_label = self.window_label(window);

        let message = if policy == OverflowPolicy::Float {
            HudMessage::SizeLimitFloated {
                window: &window_label,
            }
        } else {
            HudMessage::OverflowApplied {
                policy,
                window: &window_label,
            }
        };
        let message = HudNotice::new(message, &self.localizer);
        self.push_feedback(message);
    }

    /// Capture the cause before Preferences rolls back the proposed size.
    pub(in crate::wiring) fn room_error(&self, output: OutputId, error: &CoreError) -> AppError {
        let failure = AppError::command(error);
        if !error.is_size_refusal() {
            return failure;
        }
        let name = self
            .translator
            .output_names()
            .get(&output)
            .cloned()
            .unwrap_or_default();
        failure.with_room(name, configured_minimum_exceeds(&self.state, output))
    }

    pub(crate) fn swap_error(&self, refusal: &tessera_core::error::ExchangeRefusal) -> AppError {
        let applications = refusal
            .members
            .iter()
            .filter_map(|(id, _, _)| {
                let identity = &self.state.window(*id)?.observed.identity;
                let name = identity
                    .app_names
                    .first()
                    .map(|name| name.as_ref())
                    .or_else(|| (!identity.class.is_empty()).then_some(identity.class.as_ref()))?;
                Some((*id, name.to_owned()))
            })
            .collect();
        AppError::command(&CoreError::ExchangeRefused(Box::new(refusal.clone())))
            .with_swap(refusal, applications)
    }
    /// A command outside the Preferences window reports a refusal through the notifier.
    pub(crate) fn notify_room_error(&mut self, error: &AppError) {
        if error.is_swap()
            && self.swap_search_outcome().is_some_and(|offer| {
                matches!(
                    offer.result,
                    tessera_core::layout::SwapSearchResult::Found(_)
                )
            })
        {
            return;
        }
        if let Some(notice) = error.room_notice(&self.localizer) {
            self.push_feedback(notice);
        }
    }

    /// Tells the user that the windows of `output` do not fit and none of them can leave, or
    /// that the minimum size of the preferences is what does not fit.
    pub(super) fn announce_windows_do_not_fit(&mut self, output: OutputId) {
        if self.state.presentation_mode {
            return;
        }
        let names = self.translator.output_names();
        let name = names.get(&output).map_or("", String::as_str);
        let message = if configured_minimum_exceeds(&self.state, output) {
            HudMessage::MinimumSizeDoesNotFit { output: name }
        } else {
            HudMessage::WindowsDoNotFit { output: name }
        };
        let notice = HudNotice::new(message, &self.localizer);
        self.push_feedback(notice);
    }
}

/// What the overflow warning calls a window: its title, stripped of control
/// and bidi characters and cut (any X client sets it, up to 64 KiB), or its id
/// when the title is empty.
pub(in crate::wiring) fn hud_window_label(title: &str, window: WindowId) -> String {
    let label = sanitize_text(title, WINDOW_LABEL_MAX_CHARS);
    if label.is_empty() {
        window.raw().to_string()
    } else {
        label
    }
}

#[cfg(test)]
mod tests;
