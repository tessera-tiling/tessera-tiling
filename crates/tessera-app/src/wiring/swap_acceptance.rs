// SPDX-License-Identifier: GPL-3.0-or-later
//! Rechecks, applies and confirms an explicit swap offer.

use std::collections::BTreeMap;
use std::time::Instant;

use tessera_core::commands::{Command, Effect, stage_swap};
use tessera_core::error::ExchangeRefusal;
use tessera_core::layout::{
    LayoutError, Placement, SwapChoice, SwapInverse, SwapSearchPlan, SwapSearchResult, SwapWitness,
    WindowId,
};
use tessera_core::{CoreError, OutputId, Session};
use tessera_ui::hud::HudNotice;
use tessera_ui::toolkit::component::Level;

use super::{App, EffectFailure};
use crate::{
    AppError,
    swap_search::{SwapSearch, SwapSearchOutcome},
};
mod notices;
pub(super) struct Pending {
    offer: SwapSearchOutcome,
    choice: SwapChoice,
    search: SwapSearch,
    inverse: Option<SwapInverse>,
}

pub(super) struct Confirmation {
    offer: SwapSearchOutcome,
    before: SwapWitness,
    after: SwapWitness,
    frames: BTreeMap<OutputId, Vec<Placement>>,
    pair: [WindowId; 2],
    started: u64,
    due: Instant,
    undo: bool,
}

pub(super) struct Undo {
    offer: SwapSearchOutcome,
    inverse: SwapInverse,
}

impl App {
    pub(super) fn swap_undo_offer(&self) -> Option<&SwapSearchOutcome> {
        let undo = self.swap_undo.as_ref()?;
        (undo.inverse.is_current(&self.state)
            && undo
                .offer
                .original_scripts
                .iter()
                .all(|script| script.is_current(self.layouts.as_ref(), &self.localizer)))
        .then_some(&undo.offer)
    }
    pub(super) fn accept_swap_offer(&mut self, id: &str) -> Result<(), AppError> {
        if self.swap_acceptance.is_some() || self.swap_confirmation.is_some() {
            tracing::debug!(offer_id = id, "swap apply ignored: already in progress");
            return Ok(());
        }
        let Some(offer) = self
            .swap_search_outcome
            .as_ref()
            .filter(|offer| offer.id == id)
            .cloned()
        else {
            tracing::debug!(offer_id = id, "swap apply has no matching offer");
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer
                    .text(tessera_i18n::ids::ERROR_LAYOUT_SUGGESTION_NONE),
            ));
            return Ok(());
        };
        if offer.requires_custom_access()
            && self
                .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
                .is_err()
        {
            self.swap_search_outcome = None;
            self.record_preferences_change(tessera_ui::SessionChange::Values);
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer.text(tessera_i18n::ids::UI_PRO_ENDED),
            ));
            return Ok(());
        }
        if !offer.is_current(&self.state, self.layouts.as_ref(), &self.localizer) {
            tracing::debug!(
                offer_id = id,
                changed = ?offer.witness.as_ref().map(|witness| witness.changed_facts(&self.state)),
                "swap apply found a stale offer"
            );
            self.refresh_stale_swap(&offer);
            return Ok(());
        }
        let SwapSearchResult::Found(choice) = &offer.result else {
            tracing::debug!(offer_id = id, result = ?offer.result, "swap offer has no choice");
            return Ok(());
        };
        let [left, right] = offer.refusal.destinations.as_slice() else {
            return Ok(());
        };
        self.admit(&Command::SwapWindows {
            left: left.window,
            right: right.window,
        })?;
        self.begin_swap_preflight(offer.clone(), choice.clone(), offer.refusal.clone(), None)
    }

    fn refresh_stale_swap(&mut self, offer: &SwapSearchOutcome) {
        self.swap_search_outcome = None;
        self.record_preferences_change(tessera_ui::SessionChange::Values);
        let [left, right] = offer.refusal.destinations.as_slice() else {
            return;
        };
        let mut candidate = self.state.clone();
        if let Err(CoreError::ExchangeRefused(refusal)) = self.extensions.run_command(
            &mut candidate,
            Command::SwapWindows {
                left: left.window,
                right: right.window,
            },
        ) {
            self.start_swap_search(&refusal);
        } else {
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer.text("ui-swap-offer-incomplete"),
            ));
        }
    }
    pub(super) fn undo_swap_offer(&mut self, id: &str) -> Result<(), AppError> {
        if self.swap_acceptance.is_some() || self.swap_confirmation.is_some() {
            return Ok(());
        }
        let Some(undo) = self.swap_undo.as_ref().filter(|undo| undo.offer.id == id) else {
            return Ok(());
        };
        if !undo
            .offer
            .original_scripts
            .iter()
            .all(|script| script.is_current(self.layouts.as_ref(), &self.localizer))
        {
            return Ok(());
        }
        let offer = undo.offer.clone();
        let inverse = undo.inverse.clone();
        let restored = inverse
            .restore(&self.state)
            .map_err(|error| AppError::command(&error))?;
        let [left, right] = offer.refusal.destinations.as_slice() else {
            return Ok(());
        };
        let pair = [left.window, right.window];
        let staged =
            stage_swap(&self.state, pair[0], pair[1]).map_err(|error| AppError::command(&error))?;
        let reason = CoreError::Layout(LayoutError::FloorsExceedArea)
            .exchange(&staged, offer.refusal.output, &pair)
            .with_exchange_origin(&self.state);
        let CoreError::ExchangeRefused(refusal) = reason else {
            return Ok(());
        };
        let choice = if !restored.policy.custom_layouts {
            SwapChoice::Builtin(restored.effective(Some(offer.refusal.output)).layout())
        } else {
            inverse.previous_choice(offer.refusal.output)
        };
        self.begin_swap_preflight(offer, choice, *refusal, Some(inverse))
    }

    fn begin_swap_preflight(
        &mut self,
        offer: SwapSearchOutcome,
        choice: SwapChoice,
        refusal: ExchangeRefusal,
        inverse: Option<SwapInverse>,
    ) -> Result<(), AppError> {
        self.store.allow_arrangement()?;
        let allow_custom = self
            .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
            .is_ok();
        self.swap_search_generation = self.swap_search_generation.wrapping_add(1);
        let search = if let Some(inverse) = &inverse {
            let restored = inverse
                .restore(&self.state)
                .map_err(|error| AppError::command(&error))?;
            SwapSearch::begin_for_restored_choice(
                self.layouts.as_mut(),
                &self.state,
                &refusal,
                &self.localizer,
                self.swap_search_generation,
                allow_custom,
                (&choice, restored),
            )?
        } else {
            SwapSearch::begin_for_choice(
                self.layouts.as_mut(),
                &self.state,
                &refusal,
                &self.localizer,
                self.swap_search_generation,
                allow_custom,
                &choice,
            )?
        };
        self.swap_acceptance = Some(Pending {
            offer,
            choice,
            search,
            inverse,
        });
        self.poll_swap_acceptance()
    }

    pub(super) fn poll_swap_acceptance(&mut self) -> Result<(), AppError> {
        let Some(mut pending) = self.swap_acceptance.take() else {
            return Ok(());
        };
        if pending.search.requires_custom_access()
            && self
                .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
                .is_err()
        {
            self.layouts.clear_swap_trials();
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer.text("ui-swap-offer-incomplete"),
            ));
            return Ok(());
        }
        if pending.inverse.is_none()
            && !pending
                .offer
                .is_current(&self.state, self.layouts.as_ref(), &self.localizer)
        {
            tracing::debug!(
                offer_id = %pending.offer.id,
                changed = ?pending.offer.witness.as_ref().map(|witness| witness.changed_facts(&self.state)),
                "swap preflight found a stale offer"
            );
            self.refresh_stale_swap(&pending.offer);
            return Ok(());
        }
        if let Some(inverse) = &pending.inverse
            && (!inverse.is_current(&self.state)
                || !pending
                    .offer
                    .original_scripts
                    .iter()
                    .all(|script| script.is_current(self.layouts.as_ref(), &self.localizer)))
        {
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer.text("ui-swap-offer-incomplete"),
            ));
            return Ok(());
        }
        let result = pending
            .search
            .poll(self.layouts.as_mut(), &self.state, &self.localizer);
        tracing::debug!(
            offer_id = %pending.offer.id,
            choice = ?pending.choice,
            ?result,
            "swap preflight result"
        );
        if result == SwapSearchResult::Waiting {
            self.swap_acceptance = Some(pending);
            return Ok(());
        }
        if result != SwapSearchResult::Found(pending.choice.clone()) {
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer.text("ui-swap-offer-incomplete"),
            ));
            return Ok(());
        }
        let Some(frames) = pending.search.selected_frames().cloned() else {
            return Ok(());
        };
        let allow_custom = self
            .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
            .is_ok();
        if pending.search.requires_custom_access() && !allow_custom {
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer.text("ui-swap-offer-incomplete"),
            ));
            return Ok(());
        }
        let keys = if allow_custom {
            self.layouts.keys()
        } else {
            Vec::new()
        };
        let plan = SwapSearchPlan::new(&self.state, pending.search.refusal(), keys)
            .map_err(|error| AppError::command(&error))?;
        let candidate = if let Some(inverse) = &pending.inverse {
            let restored = inverse
                .restore(&self.state)
                .map_err(|error| AppError::command(&error))?;
            if !pending.search.restored_candidate_matches(&restored) {
                return Ok(());
            }
            restored
        } else {
            let Some(staged) = plan.candidate(&pending.choice) else {
                return Ok(());
            };
            staged
        };
        let [left, right] = pending.offer.refusal.destinations.as_slice() else {
            return Ok(());
        };
        let pair = [left.window, right.window];
        let previous_outputs = pair.map(|id| self.state.window(id).map(|window| window.output()));
        tracing::debug!(offer_id = %pending.offer.id, ?frames, "swap commits frames");
        let before = plan.witness.clone();
        let after = before.rebase(&candidate);
        self.flush_effects()?;
        let selected = match &pending.choice {
            SwapChoice::Custom(key) if self.layouts.layout(key).is_none() => {
                Some(self.layouts.load(key, &self.localizer)?)
            }
            _ => None,
        };
        self.save_swap_candidate(candidate)?;
        if let Some(layout) = selected {
            self.layouts.activate(layout);
        }
        let confirmation = Confirmation {
            offer: pending.offer,
            before,
            after,
            frames: frames.clone(),
            pair,
            started: self.observation_count(),
            due: self.clock.now() + tessera_control::CONFIRM_DEADLINE,
            undo: pending.inverse.is_some(),
        };
        let execution = (|| -> Result<(), AppError> {
            for (id, previous) in pair.into_iter().zip(previous_outputs) {
                if let Some(window) = self.state.window(id)
                    && previous != Some(window.output())
                {
                    self.effects.push(Effect::MoveWindowToOutput {
                        window: id,
                        output: window.output(),
                    });
                }
            }
            self.frames.record_membership(&self.state);
            for (&output, placements) in &frames {
                let key = self
                    .state
                    .custom_layout_key(Some(output))
                    .map(str::to_owned);
                self.plan_output_frames(output, placements.clone(), key.as_deref())
                    .map_err(EffectFailure::into_app_error)?;
            }
            self.flush_effects()
        })();
        if let Err(error) = execution {
            tracing::debug!(offer_id = %confirmation.offer.id, %error, "swap execution failed");
            if let Err(rollback) = self.rollback_unconfirmed_swap(&confirmation, None) {
                self.push_feedback(HudNotice::told(
                    Level::Failure,
                    rollback.render(&self.localizer),
                ));
            }
            return Err(error);
        }
        if !confirmation.undo
            && self
                .swap_search_outcome
                .as_ref()
                .is_some_and(|offer| offer.id == confirmation.offer.id)
        {
            self.swap_search_outcome = None;
        }
        self.swap_confirmation = Some(confirmation);
        self.record_preferences_change(tessera_ui::SessionChange::Values);
        Ok(())
    }

    fn save_swap_candidate(&mut self, candidate: Session) -> Result<(), AppError> {
        let checkpoint = self.store.layout_checkpoint();
        let previous = std::mem::replace(&mut self.state, candidate);
        self.persist_workspace_layouts();
        if let Err(error) = self.store.save_layout_or_restore(checkpoint) {
            self.state = previous;
            return Err(error);
        }
        Ok(())
    }

    fn rollback_unconfirmed_swap(
        &mut self,
        confirmation: &Confirmation,
        preserve: Option<WindowId>,
    ) -> Result<(), AppError> {
        let (restored, complete) = confirmation.before.rollback_unconfirmed_except(
            &confirmation.after,
            &self.state,
            confirmation.pair,
            preserve,
        );
        let previous_outputs = confirmation
            .pair
            .map(|id| self.state.window(id).map(|window| window.output()));
        let outputs = confirmation.before.outputs().to_vec();
        self.effects.retain(|effect| match effect {
            Effect::Retile { output } | Effect::ApplyFrames { output, .. } => {
                !outputs.contains(output)
            }
            Effect::MoveWindowToOutput { window, .. } => !confirmation.pair.contains(window),
            _ => true,
        });
        for placement in confirmation.frames.values().flatten() {
            self.frames.conciliator.forget(placement.window);
        }
        self.state = restored;
        self.persist_workspace_layouts();
        let saved = self.store.save();
        self.resume_custom_layouts();
        for (id, previous) in confirmation.pair.into_iter().zip(previous_outputs) {
            if let Some(window) = self.state.window(id)
                && previous != Some(window.output())
            {
                self.effects.push(Effect::MoveWindowToOutput {
                    window: id,
                    output: window.output(),
                });
            }
        }
        self.frames.record_membership(&self.state);
        for output in outputs {
            if self.state.output(output).is_some() {
                self.push_retile(
                    output,
                    super::frame_conciliation::trace::RelayoutCause::WorkspaceLayout,
                );
            }
        }
        self.record_preferences_change(tessera_ui::SessionChange::Values);
        let flushed = if preserve.is_some() {
            Ok(())
        } else {
            self.flush_effects()
        };
        saved.and(flushed)?;
        if !complete {
            return Err(AppError::new(crate::message_ids::COMMAND_UNAVAILABLE));
        }
        Ok(())
    }
    pub(super) fn swap_confirmation_deadline(&self) -> Option<Instant> {
        self.swap_confirmation
            .as_ref()
            .map(|confirmation| confirmation.due)
    }
    pub(super) fn cancel_swap_for_user_drag(&mut self, window: WindowId) {
        if !self
            .swap_confirmation
            .as_ref()
            .is_some_and(|confirmation| confirmation.pair.contains(&window))
        {
            return;
        }
        tracing::debug!(window = ?window, "swap cancelled by a user drag");
        let confirmation = self
            .swap_confirmation
            .take()
            .expect("the confirmation was just checked");
        if let Err(error) = self.rollback_unconfirmed_swap(&confirmation, Some(window)) {
            self.push_feedback(HudNotice::told(
                Level::Failure,
                error.render(&self.localizer),
            ));
        }
        self.push_feedback(HudNotice::told(
            Level::Warning,
            self.localizer
                .text("error-app-operation-confirmation-timeout"),
        ));
    }
    pub(super) fn poll_swap_confirmation(&mut self) {
        let Some(confirmation) = self.swap_confirmation.take() else {
            return;
        };
        if !confirmation.after.is_current_after_motion(&self.state) {
            tracing::debug!(
                offer_id = %confirmation.offer.id,
                changed = ?confirmation.after.changed_facts(&self.state),
                "swap confirmation found another arrangement"
            );
            if let Err(error) = self.rollback_unconfirmed_swap(&confirmation, None) {
                self.push_feedback(HudNotice::told(
                    Level::Failure,
                    error.render(&self.localizer),
                ));
            }
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer
                    .text("error-app-operation-confirmation-timeout"),
            ));
            return;
        }
        let confirmed = self.observation_count() > confirmation.started
            && confirmation.frames.iter().all(|(output, placements)| {
                placements.iter().all(|placement| {
                    self.state.window(placement.window).is_some_and(|window| {
                        window.observed.output == *output
                            && window.observed.frame == Some(placement.frame)
                    })
                })
            });
        if confirmed {
            tracing::debug!(offer_id = %confirmation.offer.id, "swap frames confirmed");
            if confirmation.undo {
                self.swap_undo = None;
            } else {
                let inverse = confirmation.before.inverse(&self.state, confirmation.pair);
                self.swap_undo = Some(Undo {
                    offer: confirmation.offer,
                    inverse,
                });
                self.announce_swap_receipt();
            }
            self.record_preferences_change(tessera_ui::SessionChange::Values);
        } else if self.clock.now() < confirmation.due {
            self.swap_confirmation = Some(confirmation);
        } else {
            tracing::debug!(
                offer_id = %confirmation.offer.id,
                changed = ?confirmation.after.changed_facts(&self.state),
                "swap confirmation timed out"
            );
            if let Err(error) = self.rollback_unconfirmed_swap(&confirmation, None) {
                self.push_feedback(HudNotice::told(
                    Level::Failure,
                    error.render(&self.localizer),
                ));
            }
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer
                    .text("error-app-operation-confirmation-timeout"),
            ));
        }
    }
}
