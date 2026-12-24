// SPDX-License-Identifier: GPL-3.0-or-later
//! Issues shared by the diagnostics page and the session's notices.
use super::{
    FileWarning, PreferencesModel, UnusedReason, navigation::SectionId, sections::shown_collisions,
};
use crate::{hud::HudMessage, toolkit::tray::message_text};
use crate::{
    hud::{HudNotice, NoticeAction},
    toolkit::component::{TextArg, TextRef},
    tray::TrayAction,
};
use tessera_i18n::{Localizer, Message};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Save,
    Shortcuts,
    Settings,
    Arrangement,
}

pub fn present_problems(model: &PreferencesModel) -> Vec<Problem> {
    let d = &model.debug;
    [
        (!shown_collisions(model).is_empty()).then_some(Problem::Shortcuts),
        d.last_write_failure.is_some().then_some(Problem::Save),
        (!d.file_warnings.is_empty()).then_some(Problem::Settings),
        d.first_arrangement_failure
            .is_some()
            .then_some(Problem::Arrangement),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub(crate) fn label(id: &'static str) -> TextRef {
    TextRef::new(Message::from_bundle(id))
}
impl Problem {
    pub(crate) fn title(self, m: &PreferencesModel) -> TextRef {
        match self {
            Self::Save if m.debug.window_sizes_unsaved => message_text(HudMessage::SizesUnsaved),
            Self::Save => TextRef::new(tessera_i18n::ids::UI_ABOUT_WARNING_SAVE_FAILED_TITLE),
            Self::Shortcuts => {
                message_text(HudMessage::RefusedShortcuts(shown_collisions(m).len()))
            }
            Self::Settings => {
                message_text(HudMessage::IgnoredSettings(m.debug.file_warnings.len()))
            }
            Self::Arrangement => message_text(HudMessage::FirstArrangementFailed),
        }
    }
    fn cause(self, m: &PreferencesModel, open: bool) -> Option<TextRef> {
        match self {
            Self::Save if m.debug.window_sizes_unsaved => {
                Some(message_text(HudMessage::WriteRefused))
            }
            Self::Save => Some(label(if open {
                "error-app-config-save-open"
            } else {
                "error-app-config-save"
            })),
            Self::Shortcuts => Some(message_text(HudMessage::ShortcutKeysHeld)),
            Self::Settings => Some(TextRef::lines(
                m.debug
                    .file_warnings
                    .iter()
                    .take(2)
                    .map(unused)
                    .collect::<Vec<_>>(),
            )),
            Self::Arrangement => m
                .debug
                .first_arrangement_failure
                .clone()
                .map(TextRef::verbatim),
        }
    }
}

/// The sentence about one setting that was not used.
fn unused(warning: &FileWarning) -> TextRef {
    let id = match warning.kind {
        UnusedReason::Unknown => "ui-problem-unknown",
        UnusedReason::Value => "ui-problem-value",
        UnusedReason::Unnamed => return TextRef::verbatim(&warning.row),
    };
    label(id).arg("setting", TextArg::Data(warning.name.clone()))
}

/// The first line is the title of the card, the others are its text.
///
/// `open`: the change that is not saved is in force, and its save is tried again.
pub fn notice(
    m: &PreferencesModel,
    problems: &[Problem],
    start: bool,
    held: bool,
    open: bool,
    l: &Localizer,
) -> HudNotice {
    let mut lines = Vec::new();
    if problems.len() > 1 {
        let n = problems.len();
        lines.push(message_text(if held {
            HudMessage::PresentationProblems(n)
        } else if start {
            HudMessage::StartupProblems(n)
        } else {
            HudMessage::Problems(n)
        }));
    }
    for problem in problems {
        lines.push(problem.title(m));
        if problems.len() == 1 {
            lines.extend(problem.cause(m, open));
        }
    }
    let mut notice = HudNotice::from(TextRef::lines(lines).resolve(l)).with_actions(
        NoticeAction {
            label: label("ui-problem-view"),
            action: TrayAction::OpenPage(SectionId::About),
        },
        None,
        l,
    );
    notice.unasked = true;
    notice
}
