// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut recorder of every provider means by a native key press what the core's chord
//! grammar says ([`record_chord`]): the provider maps the native event, the core decides, and the
//! suite reads what the live recorder did with it.

use crate::preferences::chord::{ChordKey, ChordMods, NamedKey, RecordedChord, record_chord};

/// What a recording peer visibly did with one press: the outcomes a reader can tell apart.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecorderOutcome {
    /// It recorded this combination, in accelerator syntax, and stopped recording.
    Recorded(String),
    /// It stopped recording and let the focus move on.
    Left,
    /// It stopped recording and kept the shortcut.
    Cancelled,
    /// It goes on recording: the press made no combination.
    StillRecording,
}

impl RecorderOutcome {
    /// What a recorder that follows the core shows for `chord`.
    #[must_use]
    pub fn of(chord: RecordedChord) -> Self {
        match chord {
            RecordedChord::Chord(accelerator) => Self::Recorded(accelerator),
            RecordedChord::Leave => Self::Left,
            RecordedChord::Cancel => Self::Cancelled,
            RecordedChord::Ignore | RecordedChord::NeedsModifier => Self::StillRecording,
        }
    }
}

/// A provider's live recorder peer.
pub trait NativeRecorder {
    /// Starts the recorder recording, delivers the native key event the platform makes for `key`
    /// with `mods` held to it through the toolkit's own event path, and answers what the live
    /// recorder did with it.
    fn record(&mut self, key: ChordKey, mods: ChordMods) -> RecorderOutcome;
}

const fn mods(control: bool, alt: bool, shift: bool, super_key: bool) -> ChordMods {
    ChordMods {
        control,
        alt,
        shift,
        super_key,
    }
}

/// The presses the recorder is checked with: a combination, each answer of the grammar, a
/// function key Shift alone makes one, an arrow with the logo key.
pub const RECORDED_PRESSES: [(ChordKey, ChordMods); 7] = [
    (ChordKey::Char('j'), mods(true, true, false, false)),
    (ChordKey::Char('a'), mods(false, false, false, false)),
    (ChordKey::Char('a'), mods(false, false, true, false)),
    (
        ChordKey::Named(NamedKey::Escape),
        mods(false, false, false, false),
    ),
    (
        ChordKey::Named(NamedKey::Tab),
        mods(false, false, false, false),
    ),
    (ChordKey::Function(5), mods(false, false, true, false)),
    (
        ChordKey::Named(NamedKey::Left),
        mods(false, false, false, true),
    ),
];

/// Panics, naming every press whose native recording differs from the core's chord.
pub fn assert_recorder_follows_core(recorder: &mut impl NativeRecorder) {
    let differences: Vec<String> = RECORDED_PRESSES
        .iter()
        .filter_map(|&(key, mods)| {
            let expected = RecorderOutcome::of(record_chord(mods, key));
            let recorded = recorder.record(key, mods);
            (recorded != expected).then(|| {
                format!(
                    "{key:?} with {mods:?}: the recorder {recorded:?}, the core says {expected:?}"
                )
            })
        })
        .collect();
    assert!(
        differences.is_empty(),
        "the recorder does not follow the core chord grammar:\n{}",
        differences.join("\n")
    );
}
