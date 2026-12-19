// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether the session backend can place a window in real OS fullscreen.
//!
//! The `open-fullscreen` window rule queries this gate with the answer the
//! composition root mapped from the backend capability report
//! (`is_available` on `WindowFullscreen`); unit tests never enter a real mode.
//! Without the capability the rule is refused with a named reason, never
//! faked as a maximized window. Backends advertise their answer by
//! implementing the fullscreen facet.
//!
//! Per-OS contract: advertise `WindowFullscreen`, implement the
//! `WindowFullscreen` facet (confirm the re-read fullscreen observation),
//! and the gate below resolves to [`FullscreenSupport::Real`].

/// The backend answer to real OS fullscreen.
///
/// A caller that knows its backend answer sets [`FullscreenSupport::Real`];
/// every other caller leaves the default, the named fallback.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FullscreenSupport {
    /// The backend reports real fullscreen; the `open-fullscreen` rule may use it.
    Real,
    /// No capability answer: the rule is refused and names the fallback.
    #[default]
    Fallback,
}

/// Whether the `open-fullscreen` rule may use the real OS mode for `support`.
#[must_use]
pub const fn supports_real_fullscreen(support: FullscreenSupport) -> bool {
    matches!(support, FullscreenSupport::Real)
}

/// Maps the backend capability answer to the fullscreen mode: an advertised
/// `WindowFullscreen` operation resolves to [`FullscreenSupport::Real`],
/// anything else to the named [`FullscreenSupport::Fallback`].
#[must_use]
pub const fn from_advertised(advertised: bool) -> FullscreenSupport {
    if advertised {
        FullscreenSupport::Real
    } else {
        FullscreenSupport::Fallback
    }
}
impl FullscreenSupport {
    /// The stable reason the `open-fullscreen` rule resolves the way it does.
    ///
    /// The fallback names the unsupported mode; the real mode names itself.
    /// Logs and diagnostics carry this instead of prose.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Real => "real-fullscreen",
            Self::Fallback => "real-fullscreen-unsupported-maximized",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_capability_the_rule_names_the_maximized_fallback() {
        assert!(!supports_real_fullscreen(FullscreenSupport::Fallback));
        assert_eq!(
            FullscreenSupport::Fallback.reason(),
            "real-fullscreen-unsupported-maximized"
        );
    }

    #[test]
    fn with_capability_the_rule_names_the_real_mode() {
        assert!(supports_real_fullscreen(FullscreenSupport::Real));
        assert_eq!(FullscreenSupport::Real.reason(), "real-fullscreen");
    }

    #[test]
    fn requests_default_to_the_named_fallback() {
        assert_eq!(FullscreenSupport::default(), FullscreenSupport::Fallback);
    }

    #[test]
    fn the_gate_maps_the_advertised_operation_to_the_real_mode() {
        assert_eq!(from_advertised(true), FullscreenSupport::Real);
        assert_eq!(from_advertised(false), FullscreenSupport::Fallback);
    }
}
