// SPDX-License-Identifier: GPL-3.0-or-later
//! The decorations facet.

use tessera_core::layout::WindowId;
use tessera_core::window::decoration_restore_needed;

use crate::operation::{DiagnosticCode, OperationResult};
use crate::registry::BackendError;

/// What a window-decorations request achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecorationOutcome {
    /// Window decorations were altered to match the requested state.
    Executed {
        window: WindowId,
        decorations: Decorations,
    },
    /// The window decorations were already in the requested state.
    NoOp {
        window: WindowId,
        decorations: Decorations,
    },
}

impl DecorationOutcome {
    #[must_use]
    pub const fn window(&self) -> WindowId {
        match *self {
            Self::Executed { window, .. } | Self::NoOp { window, .. } => window,
        }
    }

    #[must_use]
    pub const fn decorations(&self) -> Decorations {
        match *self {
            Self::Executed { decorations, .. } | Self::NoOp { decorations, .. } => decorations,
        }
    }

    #[must_use]
    pub const fn is_noop(&self) -> bool {
        matches!(self, Self::NoOp { .. })
    }

    #[must_use]
    pub const fn is_executed(&self) -> bool {
        matches!(self, Self::Executed { .. })
    }

    /// Judges the state a peer read back: `hidden` whether the window has no border, `ours`
    /// whether Tessera removed it. A hide is reached once the border is gone, a restore once no
    /// border Tessera removed is still hidden. `unchanged` says it was so before the request.
    #[must_use]
    pub const fn confirm(
        window: WindowId,
        decorations: Decorations,
        hidden: bool,
        ours: bool,
        unchanged: bool,
    ) -> Option<Self> {
        let reached = decorations.reached(hidden, ours);
        match (reached, unchanged) {
            (false, _) => None,
            (true, true) => Some(Self::NoOp {
                window,
                decorations,
            }),
            (true, false) => Some(Self::Executed {
                window,
                decorations,
            }),
        }
    }

    /// The answer to a request for `decorations` on `window`, from the peer's verdict: a
    /// client-side window is refused either way, and a full-screen one is refused a hide, while
    /// its restore stays unconfirmed: the border Tessera removed is still there, so it is asked
    /// again once the window leaves full screen.
    pub fn answer(
        window: WindowId,
        decorations: Decorations,
        result: OperationResult<Self>,
    ) -> Result<OperationResult<Self>, BackendError> {
        let refused = |reason| Err(BackendError::DecorationsRefused { window, reason });
        let OperationResult::Denied { reason } = result else {
            return Ok(result);
        };
        match (reason, decorations) {
            (DiagnosticCode::ClientSideDecoratedRefused, _) => {
                refused(DecorationRefusal::ClientSide)
            }
            (DiagnosticCode::WindowFullscreen, Decorations::Hidden) => {
                refused(DecorationRefusal::Fullscreen)
            }
            (DiagnosticCode::WindowFullscreen, Decorations::Restored) => {
                Ok(OperationResult::unconfirmed())
            }
            _ => Ok(OperationResult::Denied { reason }),
        }
    }

    /// Judges a settled decoration request: a hide never confirmed while the last state read
    /// still showed the border (`border_kept`) is the client drawing its own title bar.
    #[must_use]
    pub fn settled(result: OperationResult<Self>, border_kept: bool) -> OperationResult<Self> {
        match result {
            OperationResult::Partial { observed: None, .. } if border_kept => {
                OperationResult::Denied {
                    reason: DiagnosticCode::ClientSideDecoratedRefused,
                }
            }
            other => other,
        }
    }
}

impl std::fmt::Display for DecorationOutcome {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Executed {
                window,
                decorations,
            } => write!(formatter, "executed: window {window:?} {decorations:?}"),
            Self::NoOp {
                window,
                decorations,
            } => write!(formatter, "noop: window {window:?} {decorations:?}"),
        }
    }
}

/// What [`DecorationFacet::set_decorations`] asks for one window.
///
/// Pattern: none; a closed two-value request that every adapter matches
/// exhaustively, with no behaviour of its own.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Decorations {
    /// Without the window-manager title bar and border.
    Hidden,
    /// Back to the decorations the window had before Tessera hid them.
    /// Only a window whose decorations Tessera removed is a member of that
    /// set: a window that was bare before Tessera hid nothing keeps its bare
    /// frame ([`DecorationOutcome::NoOp`]). The set is the daemon's
    /// knowledge; a peer reports only whether a window is hidden.
    Restored,
}
impl Decorations {
    /// Whether the observed border state already satisfies this request.
    #[must_use]
    pub const fn reached(self, hidden: bool, ours: bool) -> bool {
        match self {
            Self::Hidden => hidden,
            Self::Restored => !decoration_restore_needed(hidden, ours),
        }
    }

    /// Why this request cannot write the compositor's border state from its observed facts.
    #[must_use]
    pub const fn write_refusal(
        self,
        fullscreen: bool,
        decorated: bool,
    ) -> Option<DecorationRefusal> {
        if fullscreen {
            Some(DecorationRefusal::Fullscreen)
        } else if matches!(self, Self::Hidden) && !decorated {
            Some(DecorationRefusal::ClientSide)
        } else {
            None
        }
    }

    /// Lookup table indexed by requested hidden state, observed hidden state and Tessera ownership.
    #[must_use]
    pub fn reached_by_state() -> [[[bool; 2]; 2]; 2] {
        [Self::Restored, Self::Hidden].map(|request| {
            [false, true].map(|hidden| [false, true].map(|ours| request.reached(hidden, ours)))
        })
    }

    /// Lookup table indexed by requested hidden state, fullscreen state and decoration presence.
    #[must_use]
    pub fn write_refusal_by_state() -> [[[Option<DecorationRefusal>; 2]; 2]; 2] {
        [Self::Restored, Self::Hidden].map(|request| {
            [false, true].map(|fullscreen| {
                [false, true].map(|decorated| request.write_refusal(fullscreen, decorated))
            })
        })
    }
}

/// Why an adapter that has [`DecorationFacet`] refused one window.
///
/// Pattern: none; a closed set of reasons that callers match to decide
/// whether to ask again, with no behaviour of its own. It travels in
/// [`crate::BackendError::DecorationsRefused`], apart from a missing facet,
/// so the application can tell the two apart and localize the reason.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DecorationRefusal {
    /// The client draws its own title bar, which the window manager cannot
    /// remove.
    ClientSide,
    /// The window is fullscreen; it may be refused no longer once it leaves
    /// fullscreen.
    Fullscreen,
    /// The window has a shaped bounding region, whose decorations the window
    /// manager never changes.
    Shaped,
    /// The window manager never decorates windows of this type (desktop,
    /// dock, splash).
    WindowType,
}

impl DecorationRefusal {
    pub const ALL: [Self; 4] = [
        Self::ClientSide,
        Self::Fullscreen,
        Self::Shaped,
        Self::WindowType,
    ];

    /// Whether the window keeps being refused for as long as it exists.
    /// Only a fullscreen window may be accepted later.
    pub const fn is_permanent(self) -> bool {
        !matches!(self, Self::Fullscreen)
    }

    /// Stable identifier, for logs and catalog keys.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClientSide => "client-side",
            Self::Fullscreen => "fullscreen",
            Self::Shaped => "shaped",
            Self::WindowType => "window-type",
        }
    }
}

impl std::fmt::Display for DecorationRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Hides and restores the window-manager decorations of one window.
///
/// The facet is optional and kept
/// apart from [`GeometryRequest`](super::GeometryRequest): an adapter without it reports the operation
/// as unsupported through the default [`crate::SessionDriver::decorations`],
/// never as a success that changed nothing.
pub trait DecorationFacet {
    /// Asks the window manager to hide or restore the decorations of
    /// `window`.
    ///
    /// A window the adapter cannot undecorate is refused with
    /// [`crate::BackendError::DecorationsRefused`] and its
    /// [`DecorationRefusal`] instead of being left unchanged; an absent facet
    /// returns [`OperationResult::Unsupported`]. Restoring a window Tessera never hid
    /// leaves it as it is ([`DecorationOutcome::NoOp`]). The new frame extents arrive with a later
    /// inventory.
    ///
    /// An adapter never waits for the window manager to show or remove the
    /// frame: it reads the extents once after writing. A frame not yet in
    /// the requested state is [`OperationResult::Partial`], the request is
    /// written, and the caller asks again once an inventory reports the
    /// extents; a restore finishes its cleanup on that second call.
    fn set_decorations(
        &self,
        window: WindowId,
        decorations: Decorations,
    ) -> Result<OperationResult<DecorationOutcome>, BackendError>;

    /// Restores the decorations of every window in `windows`, as
    /// [`Decorations::Restored`] does for one, and returns one result per
    /// window, in the order given. A failure stops nothing.
    ///
    /// Pattern: Template Method. The default restores the windows one by
    /// one; an adapter whose restore waits for the window manager overrides
    /// it to wait once for all of them (shutdown, or the preference turned
    /// off).
    fn restore_all(
        &self,
        windows: &[WindowId],
    ) -> Vec<Result<OperationResult<DecorationOutcome>, BackendError>> {
        windows
            .iter()
            .map(|window| self.set_decorations(*window, Decorations::Restored))
            .collect()
    }
}

impl DecorationRefusal {
    /// Check the reasons in the order Xfwm4 preserves a window's decorations.
    pub fn xfwm_evidence<E>(
        client_side: impl FnOnce() -> Result<bool, E>,
        fullscreen: impl FnOnce() -> Result<bool, E>,
        shaped: impl FnOnce() -> Result<bool, E>,
        window_types: impl FnOnce() -> Result<Vec<super::WindowType>, E>,
    ) -> Result<Option<Self>, E> {
        if client_side()? {
            return Ok(Some(Self::ClientSide));
        }
        if fullscreen()? {
            return Ok(Some(Self::Fullscreen));
        }
        if shaped()? {
            return Ok(Some(Self::Shaped));
        }
        Ok(Self::xfwm_never_decorated_type(&window_types()?).then_some(Self::WindowType))
    }

    /// The first non-tooltip type determines whether xfwm4 can draw decorations.
    pub fn xfwm_never_decorated_type(types: &[super::WindowType]) -> bool {
        let decisive = types
            .iter()
            .copied()
            .find(|kind| *kind != super::WindowType::Tooltip);
        matches!(
            decisive,
            Some(super::WindowType::Desktop | super::WindowType::Dock | super::WindowType::Splash)
        )
    }
}
