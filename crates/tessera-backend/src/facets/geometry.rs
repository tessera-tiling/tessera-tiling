// SPDX-License-Identifier: GPL-3.0-or-later
//! The geometry facet: tiled frames and how the window manager answered them.

use std::fmt;

use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use crate::operation::{Clock, DiagnosticCode, OperationResult, TraceInstant};
use crate::registry::BackendError;

use super::{RequestStatus, WindowInfo, WindowSizeLimits};

/// Whether a window of fixed size refuses `target`: it may move, never change size.
#[must_use]
pub fn refuses_fixed_resize(fixed_size: bool, held: Rect, target: Rect) -> bool {
    fixed_size && (target.width(), target.height()) != (held.width(), held.height())
}

/// The frame to send for `target`, or why it is refused. A full-screen window is refused; a
/// window whose size is fixed is refused a new size; a new size is clamped to the client limits
/// plus the window's decoration. A window the snapshot did not carry is sent as asked.
pub fn fit_frame_request(
    target: Rect,
    window: Option<&WindowInfo>,
    limits: WindowSizeLimits,
) -> Result<Rect, DiagnosticCode> {
    let Some(window) = window else {
        return Ok(target);
    };
    if window.state.fullscreen.known() == Some(&true) {
        return Err(DiagnosticCode::WindowFullscreen);
    }
    let frame = window.frame;
    if refuses_fixed_resize(
        window.state.fixed_size.known() == Some(&true),
        frame,
        target,
    ) {
        return Err(DiagnosticCode::WindowFixed);
    }
    if (target.width(), target.height()) == (frame.width(), frame.height()) {
        return Ok(target);
    }
    let extra_width = frame.width().saturating_sub(window.client.width());
    let extra_height = frame.height().saturating_sub(window.client.height());
    let minimum = limits.minimum.map_or((0, 0), |min| (min.width, min.height));
    let maximum = limits.maximum.map_or((0, 0), |max| (max.width, max.height));
    // A maximum of 0 on an axis is no limit on that axis.
    let clamp = |value: u32, min: u32, max: u32, extra: u32| {
        let value = value.max(min.saturating_add(extra));
        if max == 0 {
            value
        } else {
            value.min(max.saturating_add(extra))
        }
    };
    Ok(Rect::new(
        target.x(),
        target.y(),
        clamp(target.width(), minimum.0, maximum.0, extra_width),
        clamp(target.height(), minimum.1, maximum.1, extra_height),
    )
    .unwrap_or(target))
}

/// Result of comparing a requested frame with the re-read effective frame.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum GeometryStatus {
    /// The window manager applied the frame exactly.
    Applied,
    /// The window manager produced a different frame (size hints, borders,
    /// maximization, or clamping).
    Clamped,
    /// The window manager ignored the request: the effective frame did not
    /// change at all.
    Rejected,
    /// An identical request was already rejected or clamped and nothing about
    /// the window changed, so it was not resubmitted.
    Suppressed,
}

impl GeometryStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Clamped => "clamped",
            Self::Rejected => "rejected",
            Self::Suppressed => "suppressed",
        }
    }

    /// Only an exact match counts as success; submission alone never does.
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Applied)
    }

    /// The window manager answered with another frame (`Clamped` or `Rejected`), so the
    /// same request is worth withholding. `Suppressed` is the withholding itself.
    pub const fn is_refusal(self) -> bool {
        matches!(self, Self::Clamped | Self::Rejected)
    }
}

impl fmt::Display for GeometryStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// What a geometry request actually achieved.
///
/// The value can only be built from a re-read effective frame, so an adapter
/// cannot report success from a successful submission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GeometryOutcome {
    pub window: WindowId,
    pub requested: Rect,
    /// Frame re-read from the server after the request settled.
    pub effective: Rect,
    pub status: GeometryStatus,
    /// When the server signalled the settled frame, when the backend knows it.
    pub signalled_at: Option<TraceInstant>,
    /// When the effective frame was read from the server, when the backend knows it.
    pub read_at: Option<TraceInstant>,
}

impl GeometryOutcome {
    pub const fn new(
        window: WindowId,
        requested: Rect,
        effective: Rect,
        status: GeometryStatus,
    ) -> Self {
        Self {
            window,
            requested,
            effective,
            status,
            signalled_at: None,
            read_at: None,
        }
    }

    /// Stamps the server-signal and re-read instants, each only when the backend observed it.
    #[must_use]
    pub const fn with_times(
        mut self,
        signalled_at: Option<TraceInstant>,
        read_at: Option<TraceInstant>,
    ) -> Self {
        self.signalled_at = signalled_at;
        self.read_at = read_at;
        self
    }

    /// Judges a peer-reported frame against the request: `Applied` only when the
    /// re-read frame is exactly the target. A re-read equal to the frame held before the
    /// request (`previous`) means the request changed nothing (`Rejected`); anything else
    /// keeps the observation (`Clamped`).
    #[must_use]
    pub fn classify(
        window: WindowId,
        requested: Rect,
        effective: Rect,
        previous: Option<Rect>,
    ) -> Self {
        let status = if requested == effective {
            GeometryStatus::Applied
        } else if previous == Some(effective) {
            GeometryStatus::Rejected
        } else {
            GeometryStatus::Clamped
        };
        Self::new(window, requested, effective, status)
    }

    /// Converts this outcome into a timestamp-free [`crate::driver::Judgment`].
    #[must_use]
    pub fn into_judgment(self) -> crate::driver::Judgment<Self> {
        if self.status == GeometryStatus::Applied {
            crate::driver::Judgment::Applied(self)
        } else {
            crate::driver::Judgment::Partial {
                observed: Some(self),
                detail: DiagnosticCode::IncompleteObservation,
            }
        }
    }

    /// [`Self::classify`] as an operation result stamped by `clock`: `Rejected` and
    /// `Clamped` are partials, the placement is not confirmed.
    pub fn confirm(
        clock: &dyn Clock,
        window: WindowId,
        requested: Rect,
        effective: Rect,
        previous: Option<Rect>,
    ) -> OperationResult<Self> {
        Self::confirm_with(
            clock,
            Self::classify(window, requested, effective, previous),
        )
    }

    /// [`Self::confirm`] for an already classified (and possibly time-stamped) outcome.
    pub fn confirm_with(clock: &dyn Clock, observed: Self) -> OperationResult<Self> {
        if observed.status == GeometryStatus::Applied {
            return OperationResult::applied(observed, clock);
        }
        OperationResult::Partial {
            observed: Some(observed),
            detail: DiagnosticCode::IncompleteObservation,
        }
    }

    /// Judges the result of a frame sent clamped against the frame the caller asked for:
    /// reaching the clamped frame is a clamp, never the requested change.
    #[must_use]
    pub fn against_request(
        result: OperationResult<Self>,
        requested: Rect,
    ) -> OperationResult<Self> {
        match result {
            OperationResult::Applied { observed, .. } if observed.requested != requested => {
                OperationResult::Partial {
                    observed: Some(Self {
                        requested,
                        status: GeometryStatus::Clamped,
                        ..observed
                    }),
                    detail: DiagnosticCode::IncompleteObservation,
                }
            }
            OperationResult::Partial {
                observed: Some(observed),
                detail,
            } => OperationResult::Partial {
                observed: Some(Self {
                    requested,
                    ..observed
                }),
                detail,
            },
            other => other,
        }
    }

    pub const fn is_success(&self) -> bool {
        self.status.is_success()
    }

    /// Whether re-requesting this exact target must be withheld.
    pub const fn is_terminal_mismatch(&self) -> bool {
        matches!(
            self.status,
            GeometryStatus::Clamped | GeometryStatus::Rejected | GeometryStatus::Suppressed
        )
    }
}

impl fmt::Display for GeometryOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "geometry {} for {:?}: requested {}x{}+{},{} effective {}x{}+{},{}",
            self.status,
            self.window.raw(),
            self.requested.width(),
            self.requested.height(),
            self.requested.x(),
            self.requested.y(),
            self.effective.width(),
            self.effective.height(),
            self.effective.x(),
            self.effective.y(),
        )
    }
}

/// What a window state request achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowStateOutcome {
    pub window: WindowId,
    pub status: RequestStatus,
}

/// Requests a synchronous frame placement for a window.
pub trait GeometryRequest {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError>;
}

/// Asynchronous or event-driven submission of a window frame.
pub trait GeometrySubmit {
    /// Event-driven submission. Completion arrives as `GeometryReconciled`;
    /// successful submission alone does not mean the frame was applied.
    fn submit(&self, window: WindowId, target: Rect) -> Result<(), BackendError>;
}

/// Asks the window manager to iconify (minimize) a window.
pub trait WindowMinimize {
    /// Asks the window manager to iconify (minimize) a window. The result
    /// distinguishes an executed request from an observation that already
    /// satisfied the target; absence answers `Unsupported`.
    fn minimize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError>;
}

/// Controls the window's maximized state.
pub trait WindowMaximize {
    /// Takes a window out of the maximized state, so a frame request can place
    /// it: a maximized window ignores the frame it is given.
    ///
    /// Only the application decides it, for a window it is about to place in
    /// a tile; an adapter never un-maximizes on its own, so a floating window,
    /// one on another workspace, and every window while tiling is off keep the
    /// state the user gave them. The result distinguishes an executed request
    /// from an observation that already satisfied the target; absence answers
    /// `Unsupported`.
    fn unmaximize(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError>;

    /// Asks the window manager to maximize a window. The result distinguishes
    /// an executed request from an observation that already satisfied the
    /// target; absence answers `Unsupported`.
    fn maximize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError>;
}
