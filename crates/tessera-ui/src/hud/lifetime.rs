// SPDX-License-Identifier: GPL-3.0-or-later
//! Expiry, placement and loading rules for a HUD surface.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use tessera_core::geometry::{Point, Rect};

use super::{HudPlacement, NativeWindow};
use crate::provider::{Platform, UiSessionFacts};

/// The handle a window-managed HUD reports until the window opens.
pub const UNOPENED_WINDOW: NativeWindow = NativeWindow {
    id: 0,
    width: 0,
    height: 0,
};

/// A one-shot expiry may take down only the announcement that armed it.
#[derive(Clone, Default)]
pub struct HudGeneration(Rc<Cell<u64>>);

impl HudGeneration {
    /// Supersedes any pending expiry and returns the new announcement's generation.
    pub fn restart(&self) -> u64 {
        let next = self.0.get().wrapping_add(1);
        self.0.set(next);
        next
    }

    /// Whether the announcement that armed an expiry is still the latest.
    pub fn is_current(&self, generation: u64) -> bool {
        self.0.get() == generation
    }
}

/// Expire empty input promptly; a held notice has no expiry.
pub fn expiry_after(timeout: Option<Duration>) -> Option<Duration> {
    let timeout = timeout.unwrap_or(Duration::from_millis(1));
    (timeout != Duration::MAX).then_some(timeout)
}

/// A failed native window load is terminal for that surface.
#[derive(Default)]
pub struct HudLoad(Cell<bool>);

impl HudLoad {
    /// Runs `load` unless the surface has already failed to load.
    pub fn attempt<T>(&self, load: impl FnOnce() -> Option<T>) -> Option<T> {
        if self.0.get() {
            return None;
        }
        let result = load();
        self.0.set(result.is_none());
        result
    }
}

/// Whether `screen` holds the midpoint of `area` in the same coordinate space.
pub fn screen_holds_work_area(screen: Rect, area: Rect) -> bool {
    screen.contains_point(Point::new(
        area.x().saturating_add_unsigned(area.width() / 2),
        area.y().saturating_add_unsigned(area.height() / 2),
    ))
}

/// Placement for a HUD that can use a window manager or a wlr-layer-shell surface.
#[must_use]
pub fn session_placement(facts: &UiSessionFacts<'_>) -> HudPlacement {
    let session_is = |name| {
        facts
            .session_type
            .is_some_and(|kind| kind.eq_ignore_ascii_case(name))
    };
    if facts.os != Platform::Linux || session_is("x11") {
        return HudPlacement::WindowManager(UNOPENED_WINDOW);
    }
    if session_is("wayland")
        && facts.desktop.is_some_and(|desktop| {
            !desktop
                .split(':')
                .any(|part| part.trim().eq_ignore_ascii_case("gnome"))
        })
    {
        HudPlacement::Surface
    } else {
        HudPlacement::Unsupported
    }
}
