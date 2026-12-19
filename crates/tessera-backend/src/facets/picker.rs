// SPDX-License-Identifier: GPL-3.0-or-later
//! The picker facet: choosing a window by clicking it.

use std::time::Instant;

use crate::registry::BackendError;

pub use tessera_core::ops::CANCEL_GRACE;

/// Lets the user name a window by clicking it.
///
/// A pick is asynchronous: [`Self::begin_pick`] only starts it, and it ends
/// with exactly one event, `BackendEvent::WindowPicked` with the client the
/// click landed on, or `BackendEvent::PickCancelled` (Escape, the deadline, a
/// click on no managed window, or [`Self::cancel_pick`]); the deadline is
/// [`PICK_TIMEOUT`].
///
/// The facet is optional: an adapter
/// without it reports the operation as unsupported through the default
/// [`crate::SessionDriver::picker`], never as a pick that never ends.
pub trait PickerFacet {
    /// Starts a pick. While one is already running this changes nothing.
    ///
    /// A pick the window system refuses to start (another client holds the
    /// pointer, say) is an error, and no event follows it.
    fn begin_pick(&self) -> Result<(), BackendError>;

    /// Ends the running pick, which then reports `PickCancelled`. Without a
    /// running pick this changes nothing and reports nothing.
    fn cancel_pick(&self) -> Result<(), BackendError>;
}

/// A mouse button, as far as a pick cares.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PickButton {
    Left,
    /// Right, middle or an X button: any of them gives up the pick.
    Other,
}

/// One input of the user while a pick listens, decoded by the adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PickInput {
    ButtonDown(PickButton),
    /// A release, at the screen point (physical pixels) where the pointer was.
    ButtonUp(PickButton, (i32, i32)),
    /// The Escape key went down.
    Escape,
}

/// What the adapter does with an input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PickStep {
    /// Not the pick's: pass it on.
    Pass,
    /// The pick takes it: swallow it, keep listening.
    Swallow,
    /// The picking click ended at this point: swallow the release, end the pick.
    Clicked((i32, i32)),
    /// Escape or another button, once every button pressed under the pick is released again:
    /// swallow the input, end the pick without a window.
    Cancelled,
}

/// The decision of one running pick, the same on every adapter that reads input.
///
/// The adapter decodes its raw input into [`PickInput`] and acts on the [`PickStep`]. Time comes
/// in as a value, so the machine reads no clock.
#[derive(Debug, Default)]
pub struct PickMachine {
    left_is_down: bool,
    /// Right, middle and X buttons pressed under the pick and not yet released.
    others_down: u32,
    /// The pick gives up, but ends on the last release: ending on a press would leave that
    /// release to the window below (a context menu, Back/Forward).
    giving_up: bool,
    /// When the first cancel had to wait for a release.
    cancel_since: Option<Instant>,
}

impl PickMachine {
    pub fn step(&mut self, input: PickInput) -> PickStep {
        match input {
            PickInput::ButtonDown(PickButton::Left) => {
                self.left_is_down = true;
                PickStep::Swallow
            }
            PickInput::ButtonDown(PickButton::Other) => {
                self.others_down += 1;
                self.giving_up = true;
                PickStep::Swallow
            }
            // A release whose press came before the pick belongs to the window it started on.
            PickInput::ButtonUp(PickButton::Left, point) if self.left_is_down => {
                self.left_is_down = false;
                self.released(PickStep::Clicked(point))
            }
            PickInput::ButtonUp(PickButton::Other, _) if self.others_down > 0 => {
                self.others_down -= 1;
                self.released(PickStep::Cancelled)
            }
            PickInput::ButtonUp(..) => PickStep::Pass,
            PickInput::Escape if self.button_is_down() => {
                self.giving_up = true;
                PickStep::Swallow
            }
            PickInput::Escape => PickStep::Cancelled,
        }
    }

    /// The app or the deadline ends the pick at `now`. With a button of ours still down it gives
    /// up and ends on the last release instead ([`PickStep::Swallow`]): ending now would send
    /// that release to the window below with no press. That release may never arrive, so a
    /// cancel [`CANCEL_GRACE`] after the first waiting one ends the pick anyway.
    pub fn cancel(&mut self, now: Instant) -> PickStep {
        if !self.button_is_down() {
            return PickStep::Cancelled;
        }
        self.giving_up = true;
        let since = *self.cancel_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= CANCEL_GRACE {
            PickStep::Cancelled
        } else {
            PickStep::Swallow
        }
    }

    /// When a waiting cancel gives up on the release, if one waits.
    #[must_use]
    pub fn cancel_deadline(&self) -> Option<Instant> {
        self.cancel_since.map(|since| since + CANCEL_GRACE)
    }

    fn button_is_down(&self) -> bool {
        self.left_is_down || self.others_down > 0
    }

    /// After a release of ours: a giving-up pick ends with the last one, else `ends` decides.
    fn released(&self, ends: PickStep) -> PickStep {
        match (self.giving_up, self.button_is_down()) {
            (false, _) => ends,
            (true, true) => PickStep::Swallow,
            (true, false) => PickStep::Cancelled,
        }
    }
}
