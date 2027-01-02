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
                RestoreOutcome::MovedByUser => ids::UI_WORKING_MOVED_BY_USER,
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
    /// Announce a new run and its result. Intermediate counts stay available for inspection.
    pub fn presentation(&self, previous: Option<&Self>) -> crate::toolkit::component::Tree {
        self.build(
            self.speak
                && (self.close.is_some() || previous.is_none_or(|card| card.close.is_some())),
        )
    }

    pub fn tree(&self) -> crate::toolkit::component::Tree {
        self.build(self.speak)
    }

    fn build(&self, speak: bool) -> crate::toolkit::component::Tree {
        use crate::hud::{HudNotice, NoticeAction};
        use crate::toolkit::component::{Level, TextRef};
        let level = if self.close.is_some() && self.placed < self.total {
            Level::Warning
        } else {
            Level::Info
        };
        let mut notice = HudNotice::told(level, self.title.clone());
        for line in &self.lines {
            notice = notice.with_line(line);
        }
        let button = |label: &String, event| NoticeAction {
            label: TextRef::verbatim(label.clone()),
            action: crate::tray::TrayAction::SessionCard(event),
        };
        notice.actions = match (&self.action, &self.close) {
            (Some(retry), Some(close)) => Some((
                button(retry, CardEvent::Retry),
                Some(button(close, CardEvent::Close)),
            )),
            (Some(cancel), None) => Some((button(cancel, CardEvent::Cancel), None)),
            (None, Some(close)) => Some((button(close, CardEvent::Close), None)),
            _ => None,
        };
        crate::toolkit::hud::build(&notice, speak, Some(self.progress_bar()))
    }

    /// Split the HUD's single full-width frame into the accent fill and the remaining track.
    /// The title already carries the exact count for assistive technology.
    fn progress_bar(&self) -> crate::toolkit::component::Miniature {
        use crate::preview::tiles::thumbnail_miniature;
        use tessera_core::layout::LayoutId;

        let mut bar = thumbnail_miniature(LayoutId::Maximized, 1);
        let track = &mut bar.tiled[0];
        track.rect.y += track.rect.height * 0.4;
        track.rect.height *= 0.2;
        if self.placed == 0 {
            track.main = false;
        } else if self.placed < self.total {
            let mut remaining = track.clone();
            track.rect.width *= self.placed as f64 / self.total as f64;
            remaining.main = false;
            remaining.rect.x += track.rect.width;
            remaining.rect.width -= track.rect.width;
            bar.tiled.push(remaining);
        }
        bar
    }
}
