// SPDX-License-Identifier: GPL-3.0-or-later
//! Output shape classification and the built-in layout suggested for each
//! class.
//!
//! The input is the output's logical frame (not its work area, which panels
//! change) and the physical size the backend reported. An estimated width never
//! takes part: only a reported size can make an output large.

use super::LayoutId;
use crate::PhysicalSize;
use crate::geometry::Rect;

/// An aspect ratio `width / height` as an exact fraction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Aspect {
    pub width: u32,
    pub height: u32,
}

/// Outputs narrower than this aspect (exclusive) are portrait.
pub const PORTRAIT_MAX_ASPECT: Aspect = Aspect {
    width: 1,
    height: 1,
};
/// Outputs at least this wide are ultrawide.
pub const ULTRAWIDE_MIN_ASPECT: Aspect = Aspect {
    width: 2,
    height: 1,
};
/// Outputs at least this wide are super-ultrawide.
pub const SUPER_ULTRAWIDE_MIN_ASPECT: Aspect = Aspect {
    width: 3,
    height: 1,
};
/// A reported physical width from which a non-ultrawide output is large.
pub const LARGE_MIN_WIDTH_MM: u32 = 650;

/// The shape class of an output.
#[derive(
    Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub enum OutputClass {
    Portrait,
    Standard,
    Ultrawide,
    SuperUltrawide,
    Large,
}

impl OutputClass {
    /// The built-in layout this class suggests; `None` for standard outputs.
    #[must_use]
    pub const fn suggested_layout(self) -> Option<LayoutId> {
        match self {
            Self::Portrait => Some(LayoutId::Row),
            Self::Standard => None,
            Self::Ultrawide | Self::Large => Some(LayoutId::Centered),
            Self::SuperUltrawide => Some(LayoutId::AdaptiveColumns),
        }
    }
}

/// Whether the frame's aspect is at least `bound`, compared exactly.
fn at_least(frame: Rect, bound: Aspect) -> bool {
    u64::from(frame.width()) * u64::from(bound.height)
        >= u64::from(frame.height()) * u64::from(bound.width)
}

/// Classifies an output from its logical frame and reported physical size.
#[must_use]
pub fn classify_output(frame: Rect, physical: PhysicalSize) -> OutputClass {
    if !at_least(frame, PORTRAIT_MAX_ASPECT) {
        OutputClass::Portrait
    } else if at_least(frame, SUPER_ULTRAWIDE_MIN_ASPECT) {
        OutputClass::SuperUltrawide
    } else if at_least(frame, ULTRAWIDE_MIN_ASPECT) {
        OutputClass::Ultrawide
    } else if matches!(physical, PhysicalSize::Reported { width_mm, .. } if width_mm >= LARGE_MIN_WIDTH_MM)
    {
        OutputClass::Large
    } else {
        OutputClass::Standard
    }
}

/// The layout to suggest for an output, or `None` when its class suggests
/// nothing or the suggestion is already the current layout.
#[must_use]
pub fn suggest_layout(frame: Rect, physical: PhysicalSize, current: LayoutId) -> Option<LayoutId> {
    classify_output(frame, physical)
        .suggested_layout()
        .filter(|&layout| layout != current)
}
