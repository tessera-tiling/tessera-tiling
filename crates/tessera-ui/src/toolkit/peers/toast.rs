// SPDX-License-Identifier: GPL-3.0-or-later
//! Presentation decisions shared with native toast peers.
use crate::toolkit::component::NodeKind;

pub const fn toast_is_high_priority(failure: bool, has_action: bool) -> bool {
    failure || has_action
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastChange {
    Keep,
    Show,
    Dismiss,
}

impl ToastChange {
    pub fn between<I: PartialEq, T: PartialEq>(
        shown: Option<(I, T)>,
        next: Option<(I, T)>,
    ) -> Self {
        match (shown, next) {
            (Some(_), None) => Self::Dismiss,
            (shown, Some(next)) if shown.as_ref() != Some(&next) => Self::Show,
            _ => Self::Keep,
        }
    }
}

/// Window width and flow come from the layout, not from the measured native toast.
#[derive(Clone, Copy)]
pub struct ToastWidth {
    narrow: bool,
    max_percent: u32,
}

impl ToastWidth {
    pub const fn new(narrow: bool, max_percent: u32) -> Self {
        Self {
            narrow,
            max_percent,
        }
    }

    pub fn room(self, width: i32) -> i32 {
        if self.narrow {
            width - 28
        } else {
            width * i32::try_from(self.max_percent).unwrap_or(100) / 100
        }
    }

    pub fn reserved_height(self, height: impl FnOnce() -> i32) -> i32 {
        if self.narrow { height() } else { 0 }
    }
}

/// Logical frame of a notice over an iced pane: x, y, width, height.
pub type ToastFrame = (u32, u32, u32, u32);

pub fn iced_toast_frames(
    (width, height): (u32, u32),
    has_action: bool,
) -> (ToastFrame, Option<ToastFrame>) {
    let body = (
        0,
        height.saturating_sub(52),
        width.saturating_sub(if has_action { 120 } else { 0 }),
        48,
    );
    let action = has_action.then(|| {
        (
            width.saturating_sub(116),
            height.saturating_sub(46),
            112,
            40,
        )
    });
    (body, action)
}

/// The choices of a window host that opens a Preferences surface.
pub struct NoticeWindow {
    pub saved_toast: bool,
    pub permissions_page: bool,
}

impl NoticeWindow {
    pub const ICED: Self = Self {
        saved_toast: true,
        permissions_page: false,
    };
    pub const APPKIT: Self = Self {
        saved_toast: true,
        permissions_page: true,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastScheme {
    Window,
    System,
}

impl ToastScheme {
    pub const fn for_bar(kind: NodeKind) -> Self {
        match kind {
            NodeKind::Banner => Self::Window,
            _ => Self::System,
        }
    }
}

pub const fn toast_outline(high_contrast: bool) -> u8 {
    high_contrast as u8
}
