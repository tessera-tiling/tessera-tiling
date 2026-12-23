// SPDX-License-Identifier: GPL-3.0-or-later
//! Session progress and final actions, shared by all panel providers.
use tessera_core::saved_session::{RestoreOutcome, RestoreReport, RestoreRun};
use tessera_i18n::{Localizer, ids};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub placed: usize,
    pub total: usize,
    pub lines: Vec<String>,
    pub action: Option<String>,
    pub close: Option<String>,
    pub speak: bool,
}
impl Card {
    pub fn announce(previous: Option<usize>, placed: usize, total: usize, done: bool) -> bool {
        done || previous.is_none_or(|old| old * 10 / total.max(1) != placed * 10 / total.max(1))
    }
    fn title(l: &Localizer, name: &str, placed: usize, total: usize) -> String {
        l.text_with_pairs(
            ids::UI_WORKING_PROGRESS,
            &[
                ("name", name.to_owned()),
                ("placed", placed.to_string()),
                ("total", total.to_string()),
            ],
        )
    }
    pub fn running(l: &Localizer, name: &str, run: &RestoreRun, launch: bool) -> Self {
        let (placed, total, next) = run.progress();
        let line = match next {
            Some((index, moving)) if moving || launch => l.text_with_pairs(
                if moving {
                    ids::UI_WORKING_MOVING
                } else {
                    ids::UI_WORKING_OPENING
                },
                &[("app", run.entries()[index].app.value.clone())],
            ),
            _ => l.text(ids::UI_WORKING_CHECKING),
        };
        Self {
            title: Self::title(l, name, placed, total),
            placed,
            total,
            lines: vec![line],
            action: Some(l.text(ids::UI_WORKING_CANCEL)),
            close: None,
            speak: true,
        }
    }
    pub fn finished(l: &Localizer, name: &str, apps: &[String], report: &RestoreReport) -> Self {
        let total = report.outcomes.len();
        let placed = report.outcomes.iter().filter(|o| o.is_placed()).count();
        let mut lines = Vec::new();
        if placed == total {
            lines.push(l.text(ids::UI_WORKING_DONE));
        }
        if report.outcomes.contains(&RestoreOutcome::Canceled) {
            lines.push(l.text(ids::UI_WORKING_STOPPED));
        }
        for (app, outcome) in apps.iter().zip(&report.outcomes) {
            let reason = match outcome {
                RestoreOutcome::Placed
                | RestoreOutcome::AlreadyPlaced
                | RestoreOutcome::LaunchedAndPlaced => continue,
                RestoreOutcome::OutputMissing { .. } => ids::UI_WORKING_MONITOR,
                RestoreOutcome::NotRunning => ids::UI_WORKING_CLOSED,
                RestoreOutcome::NotLaunchable => ids::UI_WORKING_MISSING,
                RestoreOutcome::TimedOut => ids::UI_WORKING_TIMEOUT,
                RestoreOutcome::WorkspaceUnsupported => ids::UI_WORKING_WORKSPACE,
                RestoreOutcome::Unmanaged | RestoreOutcome::Failed { .. } => ids::UI_WORKING_FAILED,
                RestoreOutcome::Canceled => ids::UI_WORKING_CANCELED,
            };
            lines.push(format!("{app} — {}", l.text(reason)));
        }
        Self {
            title: Self::title(l, name, placed, total),
            placed,
            total,
            lines,
            action: (placed < total).then(|| l.text(ids::UI_WORKING_RETRY)),
            close: Some(l.text(ids::UI_WORKING_CLOSE)),
            speak: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum CardEvent {
    Cancel,
    Retry,
    Close,
}

impl Card {
    /// Partial results put Retry on the left and Close on the right.
    pub fn tree(&self) -> crate::toolkit::component::Tree {
        use crate::hud::{Hud, HudNotice, NoticeAction};
        use crate::toolkit::component::TextRef;
        let mut notice = HudNotice::from(self.title.clone());
        for line in &self.lines {
            notice = notice.with_line(line);
        }
        if let (Some(retry), Some(close)) = (&self.action, &self.close) {
            notice = notice.with_line(&format!("← {retry}     {close} →"));
            return crate::toolkit::hud::split_hud(
                &notice,
                crate::tray::TrayAction::SessionCard(CardEvent::Retry),
                crate::tray::TrayAction::SessionCard(CardEvent::Close),
            );
        }
        if let Some(label) = self.action.as_ref().or(self.close.as_ref()) {
            let event = if self.close.is_some() {
                CardEvent::Close
            } else {
                CardEvent::Cancel
            };
            notice.actions = Some((
                NoticeAction {
                    label: TextRef::verbatim(label.clone()),
                    action: crate::tray::TrayAction::SessionCard(event),
                },
                None,
            ));
        }
        Hud::tree(&notice)
    }
}
