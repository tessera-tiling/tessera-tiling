// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
impl App {
    pub(in crate::wiring) fn opening_name(&self) -> Option<&str> {
        self.window_sessions
            .active
            .as_ref()
            .map(|r| r.name.as_str())
    }
    pub(in crate::wiring) fn schedule_card_close(&mut self) {
        if self.window_sessions.card
            && !self.restore_in_progress()
            && self
                .last_restore_report()
                .is_some_and(RestoreReport::is_complete)
        {
            self.window_sessions.dismiss =
                Some(self.clock.now() + self.store.config.hud_duration());
        }
    }
    pub(crate) fn opening_card(&self) -> Option<tessera_ui::working_set::Card> {
        use tessera_ui::working_set::Card;
        if !self.window_sessions.card {
            return None;
        }
        if let Some(active) = &self.window_sessions.active {
            return Some(Card::running(
                &self.localizer,
                active.name.as_str(),
                &active.run,
                active.launch,
            ));
        }
        let last = self.window_sessions.last.as_ref()?;
        Some(Card::finished(
            &self.localizer,
            last.name.as_str(),
            &last.apps,
            &last.report,
        ))
    }
    pub(crate) fn card_input(&mut self, event: tessera_ui::working_set::CardEvent) {
        use tessera_ui::working_set::CardEvent;
        if !self.window_sessions.card {
            return;
        }
        if event == CardEvent::Cancel {
            if self.restore_in_progress() {
                self.cancel_opening();
            }
            return;
        }
        if self.restore_in_progress() {
            return;
        }
        self.window_sessions.dismiss = None;
        if event == CardEvent::Retry {
            if let Some(last) = &self.window_sessions.last {
                let name = last.name.as_str().to_owned();
                if let Err(error) = self.restore_session_named(&name) {
                    self.push_feedback(error.render(&self.localizer));
                }
                return;
            }
        }
        self.window_sessions.card = false;
    }
}
