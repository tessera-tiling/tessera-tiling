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
    pub(super) fn announce_swap_explanation(&mut self) {
        let Some(outcome) = self.swap_search_outcome() else {
            return;
        };
        let detail = match outcome.result {
            SwapSearchResult::NoFit => {
                let count = self.state.tiled_window_ids(outcome.refusal.output).len();
                let mut args = tessera_i18n::FluentArgs::new();
                args.set("count", u32::try_from(count).unwrap_or(u32::MAX));
                self.localizer.text_with("swap-offer-no-fit", &args)
            }
            SwapSearchResult::Incomplete => self.localizer.text("swap-offer-incomplete"),
            _ => return,
        };
        let conflict = self
            .swap_error(&outcome.refusal)
            .render_cause(&self.localizer)
            .unwrap_or_else(|| self.localizer.text("swap-conflict-unknown"));
        let text = format!(
            "{}\n{}\n{}",
            self.localizer.text("swap-offer-title"),
            conflict,
            detail
        );
        let mut notice = HudNotice::told(Level::Info, text);
        notice.unasked = true;
        notice.hold_longer = true;
        self.push_feedback(notice);
    }
    pub(super) fn announce_swap_offer(&mut self) {
        use tessera_ui::hud::HudPictureSource;
        let comparison = self.swap_search_outcome().and_then(|outcome| {
            let SwapSearchResult::Found(choice) = &outcome.result else {
                return None;
            };
            let current_custom = self.state.custom_layout_key(Some(outcome.refusal.output));
            if let (None, SwapChoice::Builtin(suggested)) = (current_custom, choice) {
                return Some((
                    HudPictureSource::BuiltIn(outcome.refusal.layout),
                    HudPictureSource::BuiltIn(*suggested),
                ));
            }
            let area = *self.state.work_areas().get(&outcome.refusal.output)?;
            let before = outcome.before_frames.get(&outcome.refusal.output)?.clone();
            let after = outcome.after_frames.get(&outcome.refusal.output)?.clone();
            let before_name = current_custom.map(str::to_owned).unwrap_or_else(|| {
                self.localizer.text(tessera_ui::preferences::layout_message(
                    outcome.refusal.layout,
                ))
            });
            let after_name = match choice {
                SwapChoice::Builtin(layout) => self
                    .localizer
                    .text(tessera_ui::preferences::layout_message(*layout)),
                SwapChoice::Custom(name) => name.clone(),
            };
            Some((
                HudPictureSource::Evaluated {
                    name: before_name,
                    area,
                    placements: before,
                },
                HudPictureSource::Evaluated {
                    name: after_name,
                    area,
                    placements: after,
                },
            ))
        });
        use tessera_ui::preferences::SwapAnswer;
        let Some(offer) = super::preferences_model(self).swap_offer else {
            return;
        };
        let mut text = format!(
            "{}\n{}\n{}\n{}",
            self.localizer.text("swap-offer-title"),
            offer.conflict,
            self.localizer.text_with_pairs(
                "swap-offer-description-suggested",
                &[("layout", offer.layout)]
            ),
            self.localizer.text("swap-offer-fits")
        );
        if offer.outside_cycle {
            text.push('\n');
            text.push_str(&self.localizer.text("swap-offer-outside"));
        }
        let button = |key, answer| tessera_ui::hud::NoticeAction {
            label: tessera_ui::toolkit::component::TextRef::new(
                tessera_i18n::Message::from_bundle(key),
            ),
            action: tessera_ui::tray::TrayAction::AnswerSwap {
                id: offer.id.clone(),
                answer,
            },
        };
        let mut notice = HudNotice::told(Level::Info, text).with_actions(
            button("swap-offer-apply", SwapAnswer::Apply),
            Some(button("swap-offer-dismiss", SwapAnswer::Dismiss)),
            &self.localizer,
        );
        notice.unasked = true;
        notice.hold_longer = true;
        notice.comparison = comparison;
        notice.body_action = false;
        self.push_feedback(notice);
    }

    fn announce_swap_receipt(&mut self) {
        let Some(undo) = super::preferences_model(self).swap_undo else {
            return;
        };
        let action = tessera_ui::hud::NoticeAction {
            label: tessera_ui::toolkit::component::TextRef::new(
                tessera_i18n::Message::from_bundle("swap-offer-undo"),
            ),
            action: tessera_ui::tray::TrayAction::AnswerSwap {
                id: undo.id,
                answer: tessera_ui::preferences::SwapAnswer::Undo,
            },
        };
        let mut notice = HudNotice::told(Level::Success, undo.receipt).with_actions(
            action,
            None,
            &self.localizer,
        );
        notice.unasked = true;
        notice.hold_longer = true;
        notice.body_action = false;
        if let Some(outcome) = self.swap_undo_offer() {
            let picture = match &outcome.result {
                SwapSearchResult::Found(SwapChoice::Builtin(layout)) => {
                    Some(tessera_ui::hud::HudPictureSource::BuiltIn(*layout))
                }
                SwapSearchResult::Found(SwapChoice::Custom(name)) => {
                    let output = outcome.refusal.output;
                    self.state.work_areas().get(&output).and_then(|area| {
                        outcome.after_frames.get(&output).map(|placements| {
                            tessera_ui::hud::HudPictureSource::Evaluated {
                                name: name.clone(),
                                area: *area,
                                placements: placements.clone(),
                            }
                        })
                    })
                }
                _ => None,
            };
            if let Some(picture) = picture {
                notice = notice.with_applied_picture(picture);
            }
        }
        self.push_feedback(notice);
    }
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
            return Ok(());
        }
        let Some(offer) = self
            .swap_search_outcome
            .as_ref()
            .filter(|offer| offer.id == id)
            .cloned()
        else {
            return Ok(());
        };
        if !offer.is_current(&self.state, self.layouts.as_ref(), &self.localizer) {
            self.refresh_stale_swap(&offer);
            return Ok(());
        }
        let SwapSearchResult::Found(choice) = &offer.result else {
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
                self.localizer.text("swap-offer-incomplete"),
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
        let choice = inverse.previous_choice(offer.refusal.output);
        // The inverse itself remains the authority for the saved options and split state.
        drop(restored);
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
                &choice,
                restored,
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
        if pending.inverse.is_none()
            && !pending
                .offer
                .is_current(&self.state, self.layouts.as_ref(), &self.localizer)
        {
            self.refresh_stale_swap(&pending.offer);
            return Ok(());
        }
        if let Some(inverse) = &pending.inverse {
            if !inverse.is_current(&self.state)
                || !pending
                    .offer
                    .original_scripts
                    .iter()
                    .all(|script| script.is_current(self.layouts.as_ref(), &self.localizer))
            {
                self.push_feedback(HudNotice::told(
                    Level::Warning,
                    self.localizer.text("swap-offer-incomplete"),
                ));
                return Ok(());
            }
        }
        let result = pending
            .search
            .poll(self.layouts.as_mut(), &self.state, &self.localizer);
        if result == SwapSearchResult::Waiting {
            self.swap_acceptance = Some(pending);
            return Ok(());
        }
        if result != SwapSearchResult::Found(pending.choice.clone()) {
            self.push_feedback(HudNotice::told(
                Level::Warning,
                self.localizer.text("swap-offer-incomplete"),
            ));
            return Ok(());
        }
        let Some(frames) = pending.search.selected_frames().cloned() else {
            return Ok(());
        };
        let allow_custom = self
            .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
            .is_ok();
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
