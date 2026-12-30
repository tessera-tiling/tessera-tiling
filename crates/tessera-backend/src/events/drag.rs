// SPDX-License-Identifier: GPL-3.0-or-later
//! Following the pointer: which window a drag holds and when it ends, and whether a hovered
//! window may take focus.
//!
//! An adapter that reads the pointer and the left button, and hears of frame changes it did
//! not cause, feeds them here and reports what comes out: the state machines hold no clock,
//! no pointer and no window system, so every transition is decided from what they are told.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::observed::ParentRelation;

use crate::events::{BackendEvent, DropTarget};
use crate::facets::WindowState;

use tessera_core::ops::{
    GRAB_MARGIN, LATE_MOVE_GRACE, MOVE_MIN_DELTA, RESIZE_CORNER, RESIZE_MIN_DELTA,
};

pub use tessera_core::ops::DRAG_POLL;

/// What a drag asks the adapter to report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DragStep {
    /// A targeted press released without moving or resizing a window.
    Clicked(WindowId),
    /// The held window is moving: its frame, for a live preview.
    Moving { window: WindowId, frame: Rect },
    /// The held window is being resized: its frame, so the neighbours adapt while the button
    /// is down.
    Resizing { window: WindowId, frame: Rect },
    /// The held window was moved and released at `at` (`None` when the pointer is unreadable).
    Dropped {
        window: WindowId,
        at: Option<(i32, i32)>,
    },
    /// The held window was resized and released. `notified` is the last frame heard of it,
    /// which can trail the live resize: the frame the window has at the release is the user's,
    /// so the adapter reads it and falls back to this one.
    ResizeEnded { window: WindowId, notified: Rect },
}

/// Chooses the observed release frame, or the last notification when the read failed.
pub fn resize_end_frame(notified: Rect, reread: Option<Rect>) -> Rect {
    reread.unwrap_or(notified)
}

/// An inventory read must not replace frame observations during an active drag.
/// Retiling while the user holds the mouse fights their drag.
pub const fn emit_frame_change(drag_active: bool) -> bool {
    !drag_active
}

/// A left-button press: which windows it could be dragging, and when it was seen released.
#[derive(Clone, Debug)]
struct Press {
    /// Only a native hit test can identify a click through overlapping frames.
    click_target: Option<WindowId>,
    /// Windows whose frame (plus margin) held the pointer at the press; `None` when the pointer
    /// was unreadable, which excludes no window.
    over: Option<Vec<WindowId>>,
    /// The windows in `over` pressed away from their edges: the pointer can move them, never
    /// resize them. Empty for a polled press, which is seen late and can be any button.
    inside: Vec<WindowId>,
    released_at: Option<Instant>,
    /// `Some` for a press heard from the mouse-down notification, `Some(true)` once the
    /// mouse-up notification came: such a press ends there, not on a polled button state.
    notified_up: Option<bool>,
}

/// A pointer drag, from the press to the end of the drag.
///
/// Pattern: state machine. Only a window under the pointer at the press can be the dragged one
/// (an app moving another window meanwhile is not the user), and the first one held stays
/// held. A frame change can be heard after the release (a fast drag), so a release with
/// nothing held waits [`LATE_MOVE_GRACE`] for it before the press is forgotten.
#[derive(Debug, Default)]
pub struct DragTracker {
    /// The latest change no request explains, and whether it kept the size (a move).
    user_change: Option<(WindowId, bool)>,
    /// The window the pointer drags, and whether every change so far was a move.
    held: Option<(WindowId, bool)>,
    /// The frame of the held window last reported, live or final.
    reported: Option<Rect>,
    press: Option<Press>,
}

/// The windows whose frame, grown by [`GRAB_MARGIN`], contains `(x, y)`.
fn windows_at(frames: &HashMap<WindowId, Rect>, (x, y): (i32, i32)) -> Vec<WindowId> {
    frames
        .iter()
        .filter(|(_, frame)| {
            x >= frame.x() - GRAB_MARGIN
                && y >= frame.y() - GRAB_MARGIN
                && i64::from(x)
                    < i64::from(frame.x()) + i64::from(frame.width()) + i64::from(GRAB_MARGIN)
                && i64::from(y)
                    < i64::from(frame.y()) + i64::from(frame.height()) + i64::from(GRAB_MARGIN)
        })
        .map(|(&id, _)| id)
        .collect()
}

/// Whether `(x, y)`, a point of [`windows_at`] for `frame`, is where a press resizes the window:
/// within [`GRAB_MARGIN`] of an edge, or within [`RESIZE_CORNER`] of both edges of a corner.
fn on_resize_band(frame: Rect, (x, y): (i32, i32)) -> bool {
    let depth = |at: i32, start: i32, length: u32| {
        let from_start = i64::from(at) - i64::from(start);
        from_start.min(i64::from(length) - 1 - from_start)
    };
    let (across, down) = (
        depth(x, frame.x(), frame.width()),
        depth(y, frame.y(), frame.height()),
    );
    across.min(down) < i64::from(GRAB_MARGIN) || across.max(down) < i64::from(RESIZE_CORNER)
}

impl DragTracker {
    /// The window the pointer is dragging, if one is held.
    pub fn held_window(&self) -> Option<WindowId> {
        self.held.map(|(window, _)| window)
    }

    /// The button went down at `point` (`None` when unreadable); `frames` are the frames the
    /// windows last had.
    pub fn press(&mut self, point: Option<(i32, i32)>, frames: &HashMap<WindowId, Rect>) {
        let over = point.map(|point| windows_at(frames, point));
        let inside = point.map_or_else(Vec::new, |point| {
            let mut inside = windows_at(frames, point);
            inside.retain(|window| !on_resize_band(frames[window], point));
            inside
        });
        tracing::debug!(
            ?point,
            ?over,
            ?inside,
            "drag: press seen by mouse-down notification"
        );
        self.press = Some(Press {
            click_target: None,
            over,
            inside,
            released_at: None,
            notified_up: Some(false),
        });
    }

    /// Add a native hit to the current notified press without restarting its grace.
    /// A late answer can arrive before the first poll after the deadline.
    pub fn confirm_click_target(&mut self, window: WindowId, now: Instant) {
        if let Some(press) = &mut self.press
            && press.notified_up.is_some()
            && press
                .released_at
                .is_none_or(|at| now.saturating_duration_since(at) < LATE_MOVE_GRACE)
        {
            press.click_target = Some(window);
        }
    }

    /// The button went up, as the mouse-up notification reports it: a press heard from the
    /// mouse-down notification ends at the next poll.
    pub fn release(&mut self) {
        if let Some(Press {
            notified_up: Some(up),
            ..
        }) = &mut self.press
        {
            *up = true;
        }
    }

    /// `window` changed from `previous` (`None` when never seen) to `frame`, and no request of
    /// the adapter explains it: a candidate for what the pointer drags. A size change of a
    /// window pressed away from its edges is not (a zoom, an app that resizes itself). Answers
    /// whether it is one; an adapter reports a refused change as any other.
    pub fn external_change(
        &mut self,
        window: WindowId,
        previous: Option<Rect>,
        frame: Rect,
    ) -> bool {
        let kept_size =
            previous.is_none_or(|p| p.width() == frame.width() && p.height() == frame.height());
        if !self.could_be_dragged(window) || (!kept_size && self.pressed_inside(window)) {
            return false;
        }
        // A resize followed by a same-size move in one batch is still a resize: a change that
        // altered the size is never forgotten.
        let kept_size = match self.user_change {
            Some((pending, kept)) if pending == window => kept && kept_size,
            _ => kept_size,
        };
        self.user_change = Some((window, kept_size));
        true
    }

    /// Advances the drag with the button state read now; a press heard from the mouse-down
    /// notification follows the mouse-up notification instead. `frames` are the frames the windows
    /// last had; `pointer` reads the pointer, only when the answer needs it.
    pub fn poll(
        &mut self,
        button_down: bool,
        pointer: impl Fn() -> Option<(i32, i32)>,
        frames: &HashMap<WindowId, Rect>,
        now: Instant,
    ) -> Option<DragStep> {
        if button_down && self.press.is_none() {
            // No mouse-down notification (polling fallback): the pointer now is the best guess.
            let point = pointer();
            let over = point.map(|point| windows_at(frames, point));
            tracing::debug!(?point, ?over, "drag: press seen by polling");
            self.press = Some(Press {
                click_target: None,
                over,
                inside: Vec::new(),
                released_at: None,
                notified_up: None,
            });
        }
        let button_down = match self.press.as_ref().and_then(|press| press.notified_up) {
            Some(up) => !up,
            None => button_down,
        };
        self.hold_user_change();
        if button_down {
            return self.live(frames);
        }
        if self.held.is_none()
            && let Some(press) = &mut self.press
        {
            let released = *press.released_at.get_or_insert(now);
            if now.saturating_duration_since(released) < LATE_MOVE_GRACE {
                return None;
            }
        }
        let press = self.press.take();
        self.reported = None;
        self.user_change = None;
        let Some((window, moving)) = self.held.take() else {
            if let Some(press) = press {
                tracing::debug!("drag: button released with no window held");
                return press.click_target.map(DragStep::Clicked);
            }
            return None;
        };
        tracing::debug!(?window, moving, "drag: release, held window taken");
        if moving {
            let at = pointer();
            tracing::debug!(?window, ?at, "drag: reporting a drop");
            return Some(DragStep::Dropped { window, at });
        }
        let Some(notified) = frames.get(&window).copied() else {
            tracing::debug!(
                ?window,
                "drag: resized window has no last frame, nothing reported"
            );
            return None;
        };
        // Always sent, even when the live reports already carried this frame: the held window
        // was not written during the drag, and this re-tiles it.
        Some(DragStep::ResizeEnded { window, notified })
    }

    /// The live report while the button is down: a move is previewed, a resize is followed,
    /// each frame once.
    fn live(&mut self, frames: &HashMap<WindowId, Rect>) -> Option<DragStep> {
        let (window, moving) = self.held?;
        let &frame = frames.get(&window)?;
        if self.reported == Some(frame) {
            return None;
        }
        self.reported = Some(frame);
        Some(if moving {
            DragStep::Moving { window, frame }
        } else {
            DragStep::Resizing { window, frame }
        })
    }

    /// Whether a window can be the one the pointer drags: it was under the press, or the press
    /// is unknown.
    fn could_be_dragged(&self, window: WindowId) -> bool {
        self.press
            .as_ref()
            .and_then(|press| press.over.as_ref())
            .is_none_or(|over| over.contains(&window))
    }

    fn pressed_inside(&self, window: WindowId) -> bool {
        self.press
            .as_ref()
            .is_some_and(|press| press.inside.contains(&window))
    }

    /// Holds the window of the latest candidate change.
    fn hold_user_change(&mut self) {
        let Some((window, kept_size)) = self.user_change.take() else {
            return;
        };
        if self.press.is_none() {
            return;
        }
        let held = match self.held {
            Some((held, moving)) if held == window => (held, moving && kept_size),
            Some(other) => other,
            None => (window, kept_size),
        };
        tracing::debug!(
            candidate = ?window,
            kept_size,
            held = ?held.0,
            moving = held.1,
            previous_held = ?self.held,
            "drag: holding window for the latest unexplained change"
        );
        self.held = Some(held);
    }
}

/// Whether `frame` is a resize of a drag that started at `start`: either side differs by at
/// least [`RESIZE_MIN_DELTA`], so one pixel of jitter never turns a move into a resize.
pub fn resized_from(start: Rect, frame: Rect) -> bool {
    frame.width().abs_diff(start.width()) >= RESIZE_MIN_DELTA
        || frame.height().abs_diff(start.height()) >= RESIZE_MIN_DELTA
}

/// Whether the size of `a` differs from the size of `b` at all (a drag's resize evidence).
pub fn size_differs(a: Rect, b: Rect) -> bool {
    a.width() != b.width() || a.height() != b.height()
}

/// Whether the origin moved from `before` to `after` by at least [`MOVE_MIN_DELTA`] on an axis.
pub fn moved_between(before: Rect, after: Rect) -> bool {
    before.x().abs_diff(after.x()) >= MOVE_MIN_DELTA
        || before.y().abs_diff(after.y()) >= MOVE_MIN_DELTA
}

/// Whether a modal window that is on screen keeps hover from moving focus: a window reported
/// modal blocks unless it is reported minimized.
pub const fn modal_blocks_hover(state: WindowState) -> bool {
    state.modal.is_known_true() && !state.iconic.is_known_true()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Gesture {
    Move,
    Resize,
}

/// One hold per window, from the system's grab until its matching release.
/// Only moves can produce drops. `T` is what an adapter observes for as long as the hold lasts.
#[derive(Clone, Debug, Default)]
pub struct HeldDrags<T = ()> {
    held: HashMap<WindowId, (Gesture, T)>,
}

impl HeldDrags {
    /// A drag of `window` started; with its frame (when known) it is reported as dragged.
    pub fn began(&mut self, window: WindowId, frame: Option<Rect>) -> Option<BackendEvent> {
        self.hold(window, ());
        frame.map(|frame| BackendEvent::WindowDragged { window, frame })
    }

    /// Hold even when the compositor could not read the initial frame.
    pub fn resize_began(&mut self, window: WindowId, frame: Option<Rect>) -> Option<BackendEvent> {
        self.held.insert(window, (Gesture::Resize, ()));
        frame.map(|frame| BackendEvent::WindowResizedByMouse { window, frame })
    }
}

impl<T> HeldDrags<T> {
    /// Holds `window` as a move and keeps the adapter's observations until the hold ends.
    pub fn hold(&mut self, window: WindowId, observations: T) {
        self.held.insert(window, (Gesture::Move, observations));
    }

    /// The observations of a live hold, without creating a new one.
    pub fn observations(&mut self, window: WindowId) -> Option<&mut T> {
        self.held.get_mut(&window).map(|(_, kept)| kept)
    }

    fn gesture(&self, window: WindowId) -> Option<Gesture> {
        self.held.get(&window).map(|(gesture, _)| *gesture)
    }

    /// Use the release frame even when no separate frame notification arrived.
    pub fn resize_ended(&mut self, window: WindowId, frame: Option<Rect>) -> Option<BackendEvent> {
        if self.gesture(window) != Some(Gesture::Resize) {
            return None;
        }
        self.forget(window);
        frame.map(|frame| BackendEvent::WindowResizedByMouse { window, frame })
    }

    /// A notification belongs to the gesture holding this window alone.
    pub fn moved(&self, window: WindowId, frame: Rect) -> BackendEvent {
        match self.gesture(window) {
            Some(Gesture::Move) => BackendEvent::WindowDragged { window, frame },
            Some(Gesture::Resize) => BackendEvent::WindowResizedByMouse { window, frame },
            None => BackendEvent::WindowFrameChanged { window, frame },
        }
    }

    /// The drag of `window` ended with the pointer at `at` (`None` when unread, which drops on
    /// an unknown target); a window no drag held reports nothing.
    pub fn ended(&mut self, window: WindowId, at: Option<(i32, i32)>) -> Option<BackendEvent> {
        if self.gesture(window) != Some(Gesture::Move) {
            return None;
        }
        self.forget(window);
        Some(BackendEvent::WindowDropped {
            window,
            target: at.map_or(DropTarget::Unknown, |(x, y)| DropTarget::Position { x, y }),
        })
    }

    /// `window` is gone: no drag of it can end any more.
    pub fn forget(&mut self, window: WindowId) {
        self.held.remove(&window);
    }

    /// The session that reported the drags is gone: no held drag can end any more.
    pub fn clear(&mut self) {
        self.held.clear();
    }

    /// The windows held now.
    pub fn windows(&self) -> HashSet<WindowId> {
        self.held.keys().copied().collect()
    }
}

/// Whether a hovered window may be considered for focus at all: no modal window blocks, no
/// button is held (a drag is not a hover) and the window is one the session observes.
pub const fn hover_may_be_considered(
    modal_blocks: bool,
    button_held: bool,
    observed: bool,
) -> bool {
    !modal_blocks && !button_held && observed
}

/// Whether a hovered window may take focus: a transient window (a dialog of another) never
/// takes focus from its parent by hover. A parent relation that was not observed does not
/// block hover focus.
pub const fn hover_may_focus(parent: ParentRelation) -> bool {
    !parent.is_transient()
}
