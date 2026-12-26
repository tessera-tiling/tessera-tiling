// SPDX-License-Identifier: GPL-3.0-or-later
//! Recording belongs to a row of the page. A toolkit may also deliver a complete
//! combination directly, without reporting focus first.

use crate::preferences::chord::{RecordedChord, parse_accelerator, record_chord};
use crate::preferences::edit::Edit;
use crate::preferences::{ModifierNames, shortcuts::base_key_text};
use crate::toolkit::component::{TextArg, TextRef};

/// What the page should do with an edit after updating its active row.
pub enum RecordingEdit {
    Toggled,
    Unchanged,
    Refused(TextRef),
    Accepted(String),
}

/// A late focus loss from the previous row must never stop the new one.
pub fn record(active: &mut Option<String>, row: &str, input: Edit) -> RecordingEdit {
    record_on(active, row, input, ModifierNames::default())
}

/// The refusal uses the same keys as the session's shortcut rows.
pub fn modifier_hint(names: ModifierNames) -> TextRef {
    use tessera_i18n::ids::{UI_KEY_ALT, UI_KEY_CTRL, UI_KEY_SUPER, UI_SHORTCUT_NEEDS_MODIFIER};
    let key = |id| TextArg::Text(base_key_text(id, names));
    TextRef::new(UI_SHORTCUT_NEEDS_MODIFIER)
        .arg("ctrl", key(UI_KEY_CTRL))
        .arg("alt", key(UI_KEY_ALT))
        .arg("super", key(UI_KEY_SUPER))
}

/// Record a combination with the modifier names of the current session.
pub fn record_on(
    active: &mut Option<String>,
    row: &str,
    input: Edit,
    names: ModifierNames,
) -> RecordingEdit {
    match input {
        Edit::Toggle(true) if active.as_deref() != Some(row) => *active = Some(row.to_owned()),
        Edit::Toggle(false) if active.as_deref() == Some(row) => *active = None,
        Edit::Text(text) => {
            if let Some((mods, key)) = parse_accelerator(text.trim())
                && record_chord(mods, key) == RecordedChord::NeedsModifier
            {
                *active = Some(row.to_owned());
                return RecordingEdit::Refused(modifier_hint(names));
            }
            *active = None;
            return RecordingEdit::Accepted(text);
        }
        _ => return RecordingEdit::Unchanged,
    }
    RecordingEdit::Toggled
}
