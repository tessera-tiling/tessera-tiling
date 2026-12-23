// SPDX-License-Identifier: GPL-3.0-or-later
//! Session progress and final actions, shared by all panel providers.
use tessera_core::saved_session::{RestoreOutcome, RestoreReport, RestoreRun};
use tessera_i18n::Localizer;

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
            "ui-working-progress",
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
                    "ui-working-moving"
                } else {
                    "ui-working-opening"
                },
                &[("app", run.entries()[index].app.value.clone())],
            ),
            _ => l.text("ui-working-checking"),
        };
        Self {
            title: Self::title(l, name, placed, total),
            placed,
            total,
            lines: vec![line],
            action: Some(l.text("ui-working-cancel")),
            close: None,
            speak: true,
        }
    }
    pub fn finished(l: &Localizer, name: &str, apps: &[String], report: &RestoreReport) -> Self {
        let total = report.outcomes.len();
        let placed = report.outcomes.iter().filter(|o| o.is_placed()).count();
        let mut lines = Vec::new();
        if placed == total {
            lines.push(l.text("ui-working-done"));
        }
        if report.outcomes.contains(&RestoreOutcome::Canceled) {
            lines.push(l.text("ui-working-stopped"));
        }
        for (app, outcome) in apps.iter().zip(&report.outcomes) {
            let reason = match outcome {
                RestoreOutcome::Placed
                | RestoreOutcome::AlreadyPlaced
                | RestoreOutcome::LaunchedAndPlaced => continue,
                RestoreOutcome::OutputMissing { .. } => "ui-working-monitor",
                RestoreOutcome::NotRunning => "ui-working-closed",
                RestoreOutcome::NotLaunchable => "ui-working-missing",
                RestoreOutcome::TimedOut => "ui-working-timeout",
                RestoreOutcome::WorkspaceUnsupported => "ui-working-workspace",
                RestoreOutcome::Unmanaged | RestoreOutcome::Failed { .. } => "ui-working-failed",
                RestoreOutcome::Canceled => "ui-working-canceled",
            };
            lines.push(format!("{app} — {}", l.text(reason)));
        }
        Self {
            title: Self::title(l, name, placed, total),
            placed,
            total,
            lines,
            action: (placed < total).then(|| l.text("ui-working-retry")),
            close: Some(l.text("ui-working-close")),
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
    /// The native card has one press target. A partial result offers retry.
    pub fn tree(&self) -> crate::toolkit::component::Tree {
        use crate::hud::{Hud, HudNotice, NoticeAction};
        use crate::toolkit::component::TextRef;
        let mut notice = HudNotice::from(self.title.clone());
        for line in &self.lines {
            notice = notice.with_line(line);
        }
        if let Some(label) = self.action.as_ref().or(self.close.as_ref()) {
            let event = match (&self.action, &self.close) {
                (_, None) => CardEvent::Cancel,
                (Some(_), _) => CardEvent::Retry,
                _ => CardEvent::Close,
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
