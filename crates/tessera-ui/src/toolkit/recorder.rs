// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral shortcut capture state machine and key-event translator contract.

use crate::preferences::chord::{ChordKey, ChordMods, NamedKey, RecordedChord, record_chord};

mod lifecycle;
pub use lifecycle::{CaptureReport, RecordingSheet};

/// Toolkit-neutral key event before interpretation by [`ShortcutCaptureMachine`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RawKeyStroke {
    /// Key identity translated from the toolkit's native key code or keysym.
    pub key: ChordKey,
    /// Modifiers held at the time of the key event.
    pub mods: ChordMods,
    /// `true` for key press, `false` for key release.
    pub pressed: bool,
}

/// Translates a toolkit-specific native key event into a neutral [`RawKeyStroke`].
pub trait KeyCaptureTranslator<E> {
    /// Maps `event` into a [`RawKeyStroke`], or `None` if the event is irrelevant to capture.
    fn translate(&self, event: &E) -> Option<RawKeyStroke>;
}

/// Outcome of feeding a key stroke or modifier update into [`ShortcutCaptureMachine`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CaptureTransition {
    /// Live modifier preview updated (capture remains active).
    PreviewModifiers(ChordMods),
    /// A complete shortcut chord was accepted in accelerator syntax (capture finishes).
    Committed(String),
    /// `Backspace` without modifiers cleared the existing shortcut (capture finishes).
    Cleared,
    /// `Escape` without modifiers cancelled capture (capture finishes).
    Cancelled,
    /// `Tab` moved focus away (capture finishes).
    Left,
    /// Printable or field key without a required modifier (capture remains active).
    RejectedNeedsModifier,
    /// Event ignored (inactive machine, key release without modifier change, or unnamed key).
    Ignored,
}

/// Pure state machine driving shortcut capture across all UI providers.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShortcutCaptureMachine {
    active: bool,
    preview_mods: ChordMods,
}

impl ShortcutCaptureMachine {
    /// Creates an inactive capture machine.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active: false,
            preview_mods: ChordMods {
                control: false,
                alt: false,
                shift: false,
                super_key: false,
            },
        }
    }

    /// Starts (or restarts) shortcut capture with empty modifier preview.
    pub fn begin(&mut self) {
        self.active = true;
        self.preview_mods = ChordMods::default();
    }

    /// Stops capture and clears any modifier preview.
    pub fn reset(&mut self) {
        self.active = false;
        self.preview_mods = ChordMods::default();
    }

    /// Returns `true` while capture is active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the currently held modifiers for live preview rendering.
    #[must_use]
    pub const fn preview_mods(&self) -> ChordMods {
        self.preview_mods
    }

    /// Translates and processes a native toolkit event `event` using `translator`.
    pub fn handle_native<E, T: KeyCaptureTranslator<E>>(
        &mut self,
        translator: &T,
        event: &E,
    ) -> CaptureTransition {
        match translator.translate(event) {
            Some(stroke) => self.handle_key_stroke(stroke),
            None => CaptureTransition::Ignored,
        }
    }

    /// Processes a neutral [`RawKeyStroke`] and returns the resulting [`CaptureTransition`].
    pub fn handle_key_stroke(&mut self, stroke: RawKeyStroke) -> CaptureTransition {
        if !self.active {
            return CaptureTransition::Ignored;
        }
        let prev_mods = self.preview_mods;
        if !stroke.pressed {
            self.preview_mods = stroke.mods;
            return if stroke.mods != prev_mods {
                CaptureTransition::PreviewModifiers(stroke.mods)
            } else {
                CaptureTransition::Ignored
            };
        }

        self.preview_mods = stroke.mods;

        if stroke.key == ChordKey::Named(NamedKey::BackSpace) && stroke.mods == ChordMods::default()
        {
            self.reset();
            return CaptureTransition::Cleared;
        }

        match record_chord(stroke.mods, stroke.key) {
            RecordedChord::Cancel => {
                self.reset();
                CaptureTransition::Cancelled
            }
            RecordedChord::Leave => {
                self.reset();
                CaptureTransition::Left
            }
            RecordedChord::Chord(accel) => {
                self.reset();
                CaptureTransition::Committed(accel)
            }
            RecordedChord::NeedsModifier => CaptureTransition::RejectedNeedsModifier,
            RecordedChord::Ignore => {
                if stroke.key == ChordKey::Other || stroke.mods != prev_mods {
                    CaptureTransition::PreviewModifiers(stroke.mods)
                } else {
                    CaptureTransition::Ignored
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeTranslator;

    #[derive(Clone, Copy)]
    enum FakeNativeEvent {
        Key(&'static str, ChordMods, bool),
        Irrelevant,
    }

    impl KeyCaptureTranslator<FakeNativeEvent> for FakeTranslator {
        fn translate(&self, event: &FakeNativeEvent) -> Option<RawKeyStroke> {
            match *event {
                FakeNativeEvent::Irrelevant => None,
                FakeNativeEvent::Key("Escape", mods, pressed) => Some(RawKeyStroke {
                    key: ChordKey::Named(NamedKey::Escape),
                    mods,
                    pressed,
                }),
                FakeNativeEvent::Key("BackSpace", mods, pressed) => Some(RawKeyStroke {
                    key: ChordKey::Named(NamedKey::BackSpace),
                    mods,
                    pressed,
                }),
                FakeNativeEvent::Key("Mod", mods, pressed) => Some(RawKeyStroke {
                    key: ChordKey::Other,
                    mods,
                    pressed,
                }),
                FakeNativeEvent::Key(name, mods, pressed) => {
                    let ch = name.chars().next()?;
                    Some(RawKeyStroke {
                        key: ChordKey::Char(ch),
                        mods,
                        pressed,
                    })
                }
            }
        }
    }

    #[test]
    fn escape_cancels_and_backspace_clears() {
        let mut machine = ShortcutCaptureMachine::new();
        machine.begin();
        assert!(machine.is_active());

        let cancel = machine.handle_native(
            &FakeTranslator,
            &FakeNativeEvent::Key("Escape", ChordMods::default(), true),
        );
        assert_eq!(cancel, CaptureTransition::Cancelled);
        assert!(!machine.is_active());

        machine.begin();
        let clear = machine.handle_native(
            &FakeTranslator,
            &FakeNativeEvent::Key("BackSpace", ChordMods::default(), true),
        );
        assert_eq!(clear, CaptureTransition::Cleared);
        assert!(!machine.is_active());
    }

    #[test]
    fn printable_key_without_modifier_is_rejected_and_stays_active() {
        let mut machine = ShortcutCaptureMachine::new();
        machine.begin();

        assert_eq!(
            machine.handle_native(&FakeTranslator, &FakeNativeEvent::Irrelevant),
            CaptureTransition::Ignored
        );

        let rejected = machine.handle_native(
            &FakeTranslator,
            &FakeNativeEvent::Key("j", ChordMods::default(), true),
        );
        assert_eq!(rejected, CaptureTransition::RejectedNeedsModifier);
        assert!(machine.is_active());
    }

    #[test]
    fn live_modifier_preview_and_commit_flow() {
        let mut machine = ShortcutCaptureMachine::new();
        machine.begin();

        let ctrl = ChordMods {
            control: true,
            ..ChordMods::default()
        };
        assert_eq!(
            machine.handle_native(&FakeTranslator, &FakeNativeEvent::Key("Mod", ctrl, true)),
            CaptureTransition::PreviewModifiers(ctrl)
        );
        assert_eq!(machine.preview_mods(), ctrl);

        let ctrl_alt = ChordMods {
            control: true,
            alt: true,
            ..ChordMods::default()
        };
        let committed =
            machine.handle_native(&FakeTranslator, &FakeNativeEvent::Key("j", ctrl_alt, true));
        assert_eq!(
            committed,
            CaptureTransition::Committed("<Control><Alt>j".to_owned())
        );
        assert!(!machine.is_active());
        assert_eq!(machine.preview_mods(), ChordMods::default());
    }

    #[test]
    fn recorder_lifecycle_previews_rejects_and_cancels_before_another_edit() {
        use crate::preferences::edit::Edit;
        use crate::preferences::window_controller::WindowInput;
        use crate::toolkit::id::{NodeId, Surface};

        let row = NodeId::root(Surface::Preferences).keyed("row", "first");
        let recorder = row.child("recorder");
        let other = row.child("entry");
        let mut capture = ShortcutCaptureMachine::new();
        capture.begin();
        let modifiers = ChordMods {
            super_key: true,
            ..ChordMods::default()
        };
        let preview = capture.handle_native(
            &FakeTranslator,
            &FakeNativeEvent::Key("Mod", modifiers, true),
        );
        assert_eq!(preview, CaptureTransition::PreviewModifiers(modifiers));
        assert!(!preview.keeps_press());
        assert!(ShortcutCaptureMachine::app_menu_chord("<Super>q"));
        assert!(!ShortcutCaptureMachine::app_menu_chord("<Control><Super>q"));
        let edit = WindowInput::Edit(other.clone(), Edit::Text("new title".into()));
        assert!(
            matches!(ShortcutCaptureMachine::cancel_before_edit(&edit, || Some(recorder.clone())),
            Some(WindowInput::Edit(id, Edit::Toggle(false))) if id == recorder)
        );
        assert!(
            ShortcutCaptureMachine::cancel_before_edit(
                &WindowInput::Edit(other, Edit::Toggle(false)),
                || panic!("a late blur does not query the active recorder")
            )
            .is_none()
        );
    }
}
