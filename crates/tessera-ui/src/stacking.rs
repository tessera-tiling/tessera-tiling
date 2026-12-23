// SPDX-License-Identifier: GPL-3.0-or-later
//! How a surface stacks against the windows of other applications, how it is presented when it
//! opens, and the port that realizes the stacking where the toolkit cannot.
//!
//! `tessera-ui` declares the stacking of each [`Surface`]: the Preferences window is
//! [`Stacking::Normal`], the HUD is [`Stacking::Above`]. A library only maps the value to its
//! own native level for [`Stacking::Above`] or [`Stacking::Normal`] and never decides it.
//! When the toolkit cannot make that request itself, the composition root supplies a
//! [`WindowStacking`] implementation. The provider names its surface and window without
//! knowing the session protocol or the declared stacking value.
//!
//! The core declares the presentation of a surface as well ([`Presentation`]): a window the
//! user asked for comes to the front, a window the world changed under is built again where it
//! is. A library realizes the presentation, it never decides it.

use tessera_core::layout::WindowId;

use crate::toolkit::id::Surface;

/// Where a surface stacks against the windows of other applications.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Stacking {
    /// Like any other window: the session's own order decides.
    #[default]
    Normal,
    /// Above the windows of other applications.
    Above,
}

impl Surface {
    /// The stacking of this surface; the one place that declares it.
    pub const fn stacking(self) -> Stacking {
        match self {
            Self::Hud => Stacking::Above,
            Self::Preferences | Self::Tray | Self::Notification | Self::Secondary => {
                Stacking::Normal
            }
        }
    }
}

/// How a surface is presented when it opens.
///
/// The core declares it. A library only realizes it: it brings the window to the front and
/// activates the application for [`Front`](Self::Front). For [`InPlace`](Self::InPlace) it
/// leaves the window where it is, with its key state and its order.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Presentation {
    /// The user asked for the surface: it comes to the front and the application activates.
    Front,
    /// A change from outside rebuilt the surface: it keeps its place, its key state and its
    /// order; the application does not activate and nothing is raised.
    InPlace,
}

impl Presentation {
    /// Whether the application comes to the front with it.
    pub const fn activates(self) -> bool {
        matches!(self, Self::Front)
    }

    /// The presentation of a surface the user asked for: it comes to the front and the
    /// application activates.
    pub const fn user_requested() -> Self {
        Self::Front
    }

    /// The presentation of a surface the world changed under (a reload, a grant that moved):
    /// it is built again where it is; the application does not activate and nothing is raised.
    pub const fn rebuilt() -> Self {
        Self::InPlace
    }
}

/// What a request to keep a window above the others achieved.
///
/// A closed set of answers. Only [`Applied`](Self::Applied) means the window
/// is above: a delivered request is not an applied change.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum StackingOutcome {
    /// The session showed the window above the others after the request.
    Applied,
    /// This session cannot do it: no window-control backend, a backend without the
    /// operation, or a toolkit surface the backend cannot name.
    Unsupported,
    /// The request went out but the session did not show the state, or it could not be
    /// asked now (the window is not managed yet, the session is busy). Asking again later
    /// is the caller's choice.
    Unconfirmed,
}

/// The port that keeps a surface's window above the windows of other applications, for a
/// toolkit that cannot do it with a window flag.
///
/// Pattern: Strategy; the composition root injects the implementation, the provider calls
/// [`apply`](Self::apply) with the surface and the native id of its window once the window is
/// on screen. The provider never reads [`Surface::stacking`]: the declared value, the
/// capability and the outcome all live behind this port.
///
/// Contract: when [`supports_above`](Self::supports_above) is `false`, every
/// [`keep_above`](Self::keep_above) answers [`StackingOutcome::Unsupported`]; a surface that
/// declares [`Stacking::Normal`] never reaches the session.
pub trait WindowStacking {
    /// Whether this session can keep a window above the others at all: a window-control
    /// backend with the operation. An individual surface without an identifier can still be
    /// [`StackingOutcome::Unsupported`].
    fn supports_above(&self) -> bool;

    /// Sets any focus hints the manager needs before mapping a feedback window.
    /// Sessions that need no preparation leave this empty. Only `apply` requests a layer.
    fn prepare_no_focus(&self, _window: WindowId) {}

    /// Asks that `window` stay above the others and reports what the session showed. The window
    /// takes no focus from then on, not even on a press.
    ///
    /// `window` is the session's identifier, or `None` for a surface it cannot name.
    /// The mechanism only: callers use [`apply`](Self::apply).
    fn keep_above(&self, window: Option<WindowId>) -> StackingOutcome;

    /// Realizes the stacking `surface` declares ([`Surface::stacking`]) for `window`.
    /// [`Stacking::Normal`] asks nothing of the session: the window already stacks like any
    /// other, so it is [`StackingOutcome::Applied`].
    fn apply(&self, surface: Surface, window: Option<WindowId>) -> StackingOutcome {
        match surface.stacking() {
            Stacking::Normal => StackingOutcome::Applied,
            Stacking::Above => self.keep_above(window),
        }
    }
}

/// What a request to colour a window's background before its first paint achieved.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BackgroundOutcome {
    /// The session read the background back.
    Applied,
    /// The request was accepted, but its result could not be observed.
    Unobserved,
    /// This session cannot do it: no window-control backend, a backend without the
    /// operation, or a surface the backend cannot name.
    Unsupported,
    /// The request was refused or failed.
    Failed,
}

/// Gives a window of this process an opaque background colour before it maps.
///
/// Pattern: Strategy; the composition root injects the implementation, the provider calls it
/// between creating the window and mapping it.
pub trait WindowBackground {
    /// Gives the server the finished card in tightly packed opaque BGRA pixels before map.
    fn set_background_image(
        &self,
        _window: WindowId,
        _width: u16,
        _height: u16,
        _pixels: &[u8],
    ) -> BackgroundOutcome {
        BackgroundOutcome::Unsupported
    }

    /// Asks that `window` be filled with `rgb` (red, green, blue) until the toolkit paints it.
    ///
    /// `window` is the id the session's window-control backend names, or `None` when the
    /// toolkit surface has no such id; `None` is [`BackgroundOutcome::Unsupported`].
    fn set_opaque_background(&self, window: Option<WindowId>, rgb: [u8; 3]) -> BackgroundOutcome;
}
