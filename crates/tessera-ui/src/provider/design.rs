// SPDX-License-Identifier: GPL-3.0-or-later
//! The design a run is drawn in: the system whose look is given to the drawn
//! values of ([`DrawnValues::for_design`](crate::toolkit::drawn::DrawnValues::for_design)).

use super::{Desktop, Platform, UiProviderId};

/// One system block of drawn values. The platform names it, and on Linux the session desktop does.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Design {
    MacOs,
    Windows,
    Gnome,
    Kde,
    Xfce,
}

impl Design {
    /// Every design, in declaration order.
    pub const ALL: &'static [Self] = &[
        Self::MacOs,
        Self::Windows,
        Self::Gnome,
        Self::Kde,
        Self::Xfce,
    ];

    /// The design of a run on `platform`, following the reported Linux desktop when known.
    /// Without a recognized desktop, the provider supplies the existing fallback.
    pub fn of(platform: Platform, provider: UiProviderId, desktop: Option<Desktop>) -> Self {
        match platform {
            Platform::MacOs => Self::MacOs,
            Platform::Windows => Self::Windows,
            Platform::Linux => match desktop {
                Some(Desktop::Gnome) => Self::Gnome,
                Some(Desktop::Plasma) => Self::Kde,
                Some(Desktop::Xfce) => Self::Xfce,
                None if provider == UiProviderId::QT => Self::Kde,
                None if provider == UiProviderId::GTK => Self::Xfce,
                None => Self::Gnome,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_design_follows_reported_desktop_over_provider() {
        assert_eq!(
            Design::of(Platform::Linux, UiProviderId::GTK, Some(Desktop::Gnome)),
            Design::Gnome
        );
        assert_eq!(
            Design::of(Platform::Linux, UiProviderId::GTK, Some(Desktop::Plasma)),
            Design::Kde
        );
        assert_eq!(
            Design::of(Platform::Linux, UiProviderId::QT, Some(Desktop::Xfce)),
            Design::Xfce
        );
        assert_eq!(
            Design::of(Platform::Linux, UiProviderId::GTK, None),
            Design::Xfce
        );
    }
}
