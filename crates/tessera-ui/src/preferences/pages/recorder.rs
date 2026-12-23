// SPDX-License-Identifier: GPL-3.0-or-later
//! Recording belongs to a row of the page. A toolkit may also deliver a complete
//! combination directly, without reporting focus first.

use crate::preferences::chord::{RecordedChord, parse_accelerator, record_chord};
use crate::preferences::edit::Edit;
use crate::toolkit::component::TextRef;

/// What the page should do with an edit after updating its active row.
pub enum RecordingEdit {
    Toggled,
    Unchanged,
    Refused(TextRef),
    Accepted(String),
}

/// A late focus loss from the previous row must never stop the new one.
pub fn record(active: &mut Option<String>, row: &str, input: Edit) -> RecordingEdit {
    match input {
        Edit::Toggle(true) if active.as_deref() != Some(row) => *active = Some(row.to_owned()),
        Edit::Toggle(false) if active.as_deref() == Some(row) => *active = None,
        Edit::Text(text) => {
            if let Some((mods, key)) = parse_accelerator(text.trim())
                && record_chord(mods, key) == RecordedChord::NeedsModifier
            {
                *active = Some(row.to_owned());
                return RecordingEdit::Refused(TextRef::new(
                    tessera_i18n::ids::UI_SHORTCUT_NEEDS_MODIFIER,
                ));
            }
            *active = None;
            return RecordingEdit::Accepted(text);
        }
        _ => return RecordingEdit::Unchanged,
    }
    RecordingEdit::Toggled
}
