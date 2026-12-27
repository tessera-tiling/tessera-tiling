// SPDX-License-Identifier: GPL-3.0-or-later
//! Decisions made from guide key, viewport and activation facts.
use std::time::Duration;

use super::LINE;

pub const GUIDE_ABOVE_WINDOWS: bool = true;
pub const GUIDE_FOCUS_OUTLINE: u32 = 2;
pub const GUIDE_FOREGROUND_POLL: Duration = Duration::from_millis(32);
const FOREGROUND_CHECKS: u8 = 10;

/// How to constrain a guide when the session did not supply a work area.
#[derive(Clone, Copy)]
pub enum GuideViewport {
    AppKit,
    Qt,
}

impl GuideViewport {
    pub const fn margins(self) -> (u32, u32) {
        (
            32,
            match self {
                Self::AppKit => 32,
                Self::Qt => 64,
            },
        )
    }

    pub fn fallback_size(
        self,
        (width, height): (f64, f64),
        (available_width, available_height): (f64, f64),
    ) -> (f64, f64) {
        let (horizontal, vertical) = self.margins();
        (
            width.min(available_width - f64::from(horizontal)),
            height.min(available_height - f64::from(vertical)),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuideScroll {
    Line,
    Page,
    Document,
}

impl GuideScroll {
    /// iced's scroll operation has no viewport measure at key dispatch time.
    pub const ICED_PAGE: f64 = LINE as f64 * 10.;

    pub fn distance(self, viewport: f64, content: f64) -> f64 {
        match self {
            Self::Line => f64::from(LINE),
            Self::Page => viewport,
            Self::Document => content,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuideForegroundStep {
    Wait,
    Request,
    Activated(u8),
    Close,
}

/// The guide may ask the window that preceded it for the foreground. An unrelated
/// window or loss of activation ends the guide; a handoff without a window does not.
pub struct GuideForeground<T> {
    active: Option<T>,
    before: Option<T>,
    checks: u8,
}

impl<T: Copy + Eq> GuideForeground<T> {
    pub const fn new(before: Option<T>) -> Self {
        Self {
            active: None,
            before,
            checks: FOREGROUND_CHECKS,
        }
    }

    pub fn check(
        &mut self,
        current: Option<T>,
        front: Option<T>,
        button_held: impl FnOnce() -> bool,
    ) -> GuideForegroundStep {
        if should_close(self.active, self.before, current, front) {
            return GuideForegroundStep::Close;
        }
        if self.active.is_none() && current.is_some() {
            if current == front {
                self.active = front;
                return GuideForegroundStep::Activated(self.checks);
            }
            if asks_for_front(&mut self.checks, self.before, front, button_held()) {
                return GuideForegroundStep::Request;
            }
        }
        GuideForegroundStep::Wait
    }
}

fn should_close<T: Eq>(
    active: Option<T>,
    before: Option<T>,
    current: Option<T>,
    front: Option<T>,
) -> bool {
    front.is_some()
        && match active {
            Some(panel) => front != Some(panel),
            None => front != current && front != before,
        }
}

fn asks_for_front<T: Eq>(
    checks: &mut u8,
    before: Option<T>,
    front: Option<T>,
    button_held: bool,
) -> bool {
    if front.is_some() && front != before {
        *checks = 0;
    }
    let left = *checks > 0;
    *checks = checks.saturating_sub(1);
    left && front.is_some() && !button_held
}

#[cfg(test)]
mod tests;
