// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

impl App {
    pub(in crate::wiring) fn announce_swap_explanation(&mut self) {
        let Some(outcome) = self.swap_search_outcome() else {
            return;
        };
        let detail = match outcome.result {
            SwapSearchResult::NoFit => {
                let count = self.state.tiled_window_ids(outcome.refusal.output).len();
                let mut args = tessera_i18n::FluentArgs::new();
                args.set("count", u32::try_from(count).unwrap_or(u32::MAX));
                self.localizer.text_with("ui-swap-offer-no-fit", &args)
            }
            SwapSearchResult::Incomplete => self.localizer.text("ui-swap-offer-incomplete"),
            _ => return,
        };
        let conflict = self
            .swap_error(&outcome.refusal)
            .render_cause(&self.localizer)
            .unwrap_or_else(|| self.localizer.text("ui-swap-conflict-unknown"));
        let text = format!(
            "{}\n{}\n{}",
            self.localizer.text("ui-swap-offer-title"),
            conflict,
            detail
        );
        let mut notice = HudNotice::told(Level::Info, text);
        notice.unasked = true;
        notice.hold_longer = true;
        self.push_feedback(notice);
    }
    pub(in crate::wiring) fn announce_swap_offer(&mut self) {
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
        let Some(offer) = super::super::preferences_model(self).swap_offer else {
            return;
        };
        let mut text = format!(
            "{}\n{}\n{}\n{}",
            self.localizer.text("ui-swap-offer-title"),
            offer.conflict,
            self.localizer.text_with_pairs(
                "ui-swap-offer-description-suggested",
                &[("layout", offer.layout)]
            ),
            self.localizer.text("ui-swap-offer-fits")
        );
        if offer.outside_cycle {
            text.push('\n');
            text.push_str(&self.localizer.text("ui-swap-offer-outside"));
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
            button("ui-swap-offer-apply", SwapAnswer::Apply),
            Some(button("ui-swap-offer-dismiss", SwapAnswer::Dismiss)),
            &self.localizer,
        );
        notice.unasked = true;
        notice.hold_longer = true;
        notice.comparison = comparison;
        notice.body_action = false;
        self.push_feedback(notice);
    }

    pub(super) fn announce_swap_receipt(&mut self) {
        let Some(undo) = super::super::preferences_model(self).swap_undo else {
            return;
        };
        let action = tessera_ui::hud::NoticeAction {
            label: tessera_ui::toolkit::component::TextRef::new(
                tessera_i18n::Message::from_bundle("ui-swap-offer-undo"),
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
}
