// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::{Judgment, OperationContext, RereadMutation, drive};

use super::*;
use crate::contracts::{MacOsGeometryStrategy, result_to_judgment};

impl<C: AxClient> GeometryRequest for MacOsAxSession<C> {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        let context = OperationContext::new(self.next_operation_id(), self.clock.as_ref());
        drive(
            MacOsGeometryStrategy {
                session: self,
                window,
                target,
            },
            context,
            |_previous, observed| {
                let Some(effective) = observed else {
                    return Judgment::Unconfirmed;
                };
                // The read just taken is the signal of this window: it settles the request
                // when it shows the target, or when the settle deadline has passed.
                let mut state = write(&self.events);
                state.arrived.insert(window, effective);
                match self.settle_frames(&mut state, Some(window)) {
                    Some(outcome) => result_to_judgment(GeometryOutcome::confirm_with(
                        self.clock.as_ref(),
                        outcome,
                    )),
                    None => {
                        tessera_backend::trace::log_event_detail(
                            crate::adapter::MACOS_SLUG,
                            &format_args!(
                                "geometry write pending confirmation window={}",
                                window.raw()
                            ),
                        );
                        Judgment::Pending
                    }
                }
            },
        )
    }
}

/// The one `AxError` -> outcome map for an AX attribute write: permission, absence and
/// confirmation timeout are outcomes; anything else is a backend error.
pub(crate) fn ax_write_failure<T>(
    window: WindowId,
    error: AxError,
    operation: BackendOperation,
    context: &'static str,
) -> Result<OperationResult<T>, BackendError> {
    if error.is_permission_denied() {
        return Ok(OperationResult::Denied {
            reason: DiagnosticCode::PermissionRequired,
        });
    }
    if error.is_unsupported() {
        return Ok(OperationResult::Unsupported {
            reason: DiagnosticCode::OperationAbsent,
        });
    }
    if error.is_confirmation_timeout() {
        return Ok(OperationResult::timed_out());
    }
    Err(map_window_error(window, error, operation, context))
}

impl<C: AxClient> WindowFocusRead for MacOsAxSession<C> {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        let windows = self.client.windows().map_err(|e| {
            map_ax_error_to_backend_error(e, BackendOperation::WindowFocusRead, "focused")
        })?;
        Ok(windows.into_iter().find(|w| w.focused).map(|w| w.window_id))
    }
}

impl<C: AxClient> WindowFocusRequest for MacOsAxSession<C> {
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        let context = OperationContext::new(self.next_operation_id(), self.clock.as_ref());
        drive(
            RereadMutation::new(|| {
                if let Some(refusal) = self.mutation_refusal() {
                    return Ok(refusal);
                }

                let map_err = |e| {
                    map_window_error(
                        window,
                        e,
                        BackendOperation::WindowFocusRequest,
                        "read window",
                    )
                };
                let current = self.client.window(window).map_err(map_err)?;
                let before =
                    if !current.minimized && self.owns_keyboard_focus(&current).map_err(map_err)? {
                        Some(window)
                    } else {
                        None
                    };
                let plan = tessera_backend::facets::plan_focus(
                    window,
                    before,
                    false,
                    tessera_backend::facets::RestoreFailurePolicy::Unconfirmed,
                );
                if matches!(plan, tessera_backend::facets::FocusPlan::NoOp { .. }) {
                    return Ok(plan.result(None, None, self.clock.as_ref()));
                }
                let main_settable = self.settable(
                    window,
                    AxAttribute::Main,
                    BackendOperation::WindowFocusRequest,
                    "is_attribute_settable(AXMain)",
                )? == Some(true);

                // A hidden app can report cached minimized state for all its windows.
                // Read the native attribute before deciding to restore this window.
                let minimized =
                    current.minimized && self.client.is_minimized(window).map_err(map_err)?;
                let plan = tessera_backend::facets::plan_focus(
                    window,
                    before,
                    minimized,
                    tessera_backend::facets::RestoreFailurePolicy::Unconfirmed,
                );
                if matches!(
                    plan,
                    tessera_backend::facets::FocusPlan::RestoreThenFocus { .. }
                ) {
                    if let Err(e) = self.client.set_minimized(window, false) {
                        return ax_write_failure(
                            window,
                            e,
                            BackendOperation::WindowFocusRequest,
                            "restore for focus",
                        );
                    }
                    *lock(&self.last_snapshot) = None;
                }

                if let Err(e) = self.client.set_focused(window, !main_settable) {
                    if !main_settable && minimized {
                        self.client.set_minimized(window, true).map_err(map_err)?;
                        if !self.client.is_minimized(window).map_err(map_err)? {
                            return Ok(OperationResult::unconfirmed());
                        }
                    }
                    return ax_write_failure(
                        window,
                        e,
                        BackendOperation::WindowFocusRequest,
                        "set_focused",
                    );
                }

                // Activating another app posts no notification this session subscribes to, so the next
                // tick reads the inventory instead of waiting for the idle heartbeat.
                *lock(&self.last_snapshot) = None;

                // Reread: `AXFocused` is set at once and the app reports `AXFrontmost` at once when it
                // accepts the activation (`NSWorkspace`, `focused`, follows when the main run loop
                // turns). An app that refused the activation is no focus, however `AXFocused` reads.
                let is_now_focused = self
                    .client
                    .window(window)
                    .and_then(|w| Ok(!w.minimized && self.owns_keyboard_focus(&w)?))
                    .unwrap_or(false);
                if !main_settable && !is_now_focused {
                    if minimized {
                        self.client.set_minimized(window, true).map_err(map_err)?;
                        if !self.client.is_minimized(window).map_err(map_err)? {
                            return Ok(OperationResult::unconfirmed());
                        }
                    }
                    return Ok(OperationResult::Unsupported {
                        reason: DiagnosticCode::OperationAbsent,
                    });
                }

                let restored = (is_now_focused && minimized)
                    .then(|| self.client.is_minimized(window) == Ok(false));
                Ok(plan.result_with_unconfirmed_noop(
                    window,
                    is_now_focused.then_some(window),
                    restored,
                    self.clock.as_ref(),
                ))
            }),
            context,
            |result, _| Judgment::from(result),
        )
    }

    fn warp_pointer(&self, window: WindowId) -> Result<OperationResult<WarpOutcome>, BackendError> {
        let context = OperationContext::new(self.next_operation_id(), self.clock.as_ref());
        drive(
            RereadMutation::new(|| {
                if let Some(refusal) = self.mutation_refusal() {
                    return Ok(refusal);
                }
                let map_err = |e| {
                    map_window_error(
                        window,
                        e,
                        BackendOperation::WindowFocusRequest,
                        "warp_pointer",
                    )
                };
                let current = self.client.window(window).map_err(map_err)?;
                // The pointer follows focus only for the window that owns keyboard focus.
                let owns_focus = self.owns_keyboard_focus(&current).map_err(map_err)?;
                let button_held = self.client.any_button_down();
                if !owns_focus || !tessera_backend::timing::pointer_warp_allowed(button_held) {
                    tessera_backend::trace::log_event_detail(
                        crate::adapter::MACOS_SLUG,
                        &format_args!(
                            "pointer warp skipped window={} owns_focus={} button_held={}",
                            window.raw(),
                            owns_focus,
                            button_held
                        ),
                    );
                    return Ok(OperationResult::applied(
                        WarpOutcome::NoOp { window },
                        self.clock.as_ref(),
                    ));
                }
                let frame = current.frame;
                let center = frame_center(frame);
                if let Err(error) = self.client.warp_pointer(center.0, center.1) {
                    tessera_backend::trace::log_event_detail(
                        crate::adapter::MACOS_SLUG,
                        &format_args!("CGWarpMouseCursorPosition refused the warp error={}", error),
                    );
                    return Err(map_window_error(
                        window,
                        error,
                        BackendOperation::WindowFocusRequest,
                        "warp_pointer",
                    ));
                }
                let reached = self.client.pointer_location();
                if reached == Some(center) {
                    Ok(OperationResult::applied(
                        WarpOutcome::Executed { window },
                        self.clock.as_ref(),
                    ))
                } else {
                    tessera_backend::trace::log_event_detail(
                        crate::adapter::MACOS_SLUG,
                        &format_args!(
                            "pointer warp not confirmed window={} target={:?} reached={:?}",
                            window.raw(),
                            center,
                            reached
                        ),
                    );
                    Ok(OperationResult::unconfirmed())
                }
            }),
            context,
            |result, _| Judgment::from(result),
        )
    }
}

// ── WindowMinimize ──────────────────────────────────────────────────────────

impl<C: AxClient> WindowMinimize for MacOsAxSession<C> {
    fn minimize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        let context = OperationContext::new(self.next_operation_id(), self.clock.as_ref());
        drive(
            RereadMutation::new(|| {
                if let Some(refusal) = self.mutation_refusal() {
                    return Ok(refusal);
                }

                if self.settable(
                    window,
                    AxAttribute::Minimized,
                    BackendOperation::WindowMinimize,
                    "is_attribute_settable(AXMinimized)",
                )? != Some(true)
                {
                    return Ok(OperationResult::Unsupported {
                        reason: DiagnosticCode::OperationAbsent,
                    });
                }

                if let Err(e) = self.client.set_minimized(window, true) {
                    return ax_write_failure(
                        window,
                        e,
                        BackendOperation::WindowMinimize,
                        "set_minimized",
                    );
                }
                let is_minimized = self
                    .client
                    .window(window)
                    .map(|w| w.minimized)
                    .unwrap_or(false);

                if is_minimized {
                    Ok(OperationResult::applied(
                        WindowStateOutcome {
                            window,
                            status: tessera_backend::facets::RequestStatus::Executed,
                        },
                        self.clock.as_ref(),
                    ))
                } else {
                    Ok(OperationResult::Partial {
                        observed: Some(WindowStateOutcome {
                            window,
                            status: tessera_backend::facets::RequestStatus::NoOp,
                        }),
                        detail: DiagnosticCode::IncompleteObservation,
                    })
                }
            }),
            context,
            |result, _| Judgment::from(result),
        )
    }
}

// ── WindowFullscreen (native Real) ──────────────────────────────────────────
// The fullscreen Space is created on the window's own display; the write moves
// nothing, which is what keeps a multi-display window off the main display.

impl<C: AxClient> WindowFullscreen for MacOsAxSession<C> {
    fn set_fullscreen(
        &self,
        window: WindowId,
        fullscreen: bool,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        let context = OperationContext::new(self.next_operation_id(), self.clock.as_ref());
        drive(
            RereadMutation::new(|| {
                if let Some(refusal) = self.mutation_refusal() {
                    return Ok(refusal);
                }

                if self.settable(
                    window,
                    AxAttribute::Fullscreen,
                    BackendOperation::WindowFullscreen,
                    "is_attribute_settable(AXFullScreen)",
                )? != Some(true)
                {
                    return Ok(OperationResult::Unsupported {
                        reason: DiagnosticCode::OperationAbsent,
                    });
                }

                if let Err(e) = self.client.set_fullscreen(window, fullscreen) {
                    return ax_write_failure(
                        window,
                        e,
                        BackendOperation::WindowFullscreen,
                        "set_fullscreen",
                    );
                }
                let is_fullscreen = self
                    .client
                    .window(window)
                    .map(|w| w.fullscreen)
                    .unwrap_or(false);

                if is_fullscreen == fullscreen {
                    Ok(OperationResult::applied(
                        WindowStateOutcome {
                            window,
                            status: tessera_backend::facets::RequestStatus::Executed,
                        },
                        self.clock.as_ref(),
                    ))
                } else {
                    Ok(OperationResult::Partial {
                        observed: Some(WindowStateOutcome {
                            window,
                            status: tessera_backend::facets::RequestStatus::NoOp,
                        }),
                        detail: DiagnosticCode::IncompleteObservation,
                    })
                }
            }),
            context,
            |result, _| Judgment::from(result),
        )
    }
}

// ── OutputEnumeration & OutputGeometry ──────────────────────────────────────

impl<C: AxClient> MacOsAxSession<C> {
    /// The refusal every mutation owes before touching AX: an inactive session, then a revoked grant.
    pub(crate) fn mutation_refusal<T>(&self) -> Option<OperationResult<T>> {
        if read(&self.events).inactive {
            return Some(OperationResult::Unsupported {
                reason: DiagnosticCode::CapabilityUnavailable,
            });
        }
        self.revalidate_tcc_trust();
        (!self.tcc_trusted()).then_some(OperationResult::Denied {
            reason: DiagnosticCode::PermissionRequired,
        })
    }

    /// Whether `attr` is settable; `None` when AX says the attribute is unsupported.
    pub(super) fn settable(
        &self,
        window: WindowId,
        attr: AxAttribute,
        op: BackendOperation,
        context: &'static str,
    ) -> Result<Option<bool>, BackendError> {
        match self.client.is_attribute_settable(window, attr) {
            Ok(settable) => Ok(Some(settable)),
            Err(e) if e.is_unsupported() => {
                tessera_backend::trace::log_event_detail(
                    crate::adapter::MACOS_SLUG,
                    &format_args!("AX attribute is unsupported attr={}", attr.as_str()),
                );
                Ok(None)
            }
            Err(e) => Err(map_window_error(window, e, op, context)),
        }
    }

    /// Whether the window can be moved (`None`: it cannot) and, if so, resized.
    pub(crate) fn geometry_writable(&self, window: WindowId) -> Result<Option<bool>, BackendError> {
        let Some(true) = self.settable(
            window,
            AxAttribute::Position,
            BackendOperation::WindowMove,
            "is_attribute_settable(AXPosition)",
        )?
        else {
            tessera_backend::trace::log_event_detail(
                crate::adapter::MACOS_SLUG,
                &format_args!(
                    "AX attribute is not settable or unsupported attr={}",
                    AxAttribute::Position.as_str()
                ),
            );
            return Ok(None);
        };
        self.settable(
            window,
            AxAttribute::Size,
            BackendOperation::WindowResize,
            "is_attribute_settable(AXSize)",
        )
    }

    /// A refused or unsupported write that still moved the window is classified from read-back.
    pub(crate) fn geometry_write_failure(
        &self,
        window: WindowId,
        target: Rect,
        previous: Rect,
        error: AxError,
        operation: BackendOperation,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        let detail = if error.is_permission_denied() {
            Some(DiagnosticCode::PermissionRequired)
        } else if error.is_unsupported() {
            Some(DiagnosticCode::OperationAbsent)
        } else {
            None
        };
        if let Some(result) = GeometryOutcome::after_refused_write(
            self.clock.as_ref(),
            window,
            target,
            previous,
            detail,
            || self.reread_frame(window, "reread window").ok(),
        ) {
            return Ok(result);
        }
        ax_write_failure(window, error, operation, "write_frame")
    }

    /// The display `output` names, from the cached or queried inventory.
    pub(super) fn display_of(&self, output: OutputId) -> Result<AxDisplaySnapshot, BackendError> {
        self.cached_or_query_displays()?
            .into_iter()
            .find(|d| d.output_id == output)
            .ok_or_else(|| tessera_backend::registry::unknown_output(output))
    }

    pub(super) fn next_operation_id(&self) -> OperationId {
        OperationId(self.next_operation_id.fetch_add(1, Ordering::Relaxed))
    }

    pub(crate) fn reread_frame(
        &self,
        window: WindowId,
        what: &'static str,
    ) -> Result<Rect, BackendError> {
        self.client
            .window(window)
            .map(|snapshot| snapshot.frame)
            .map_err(|e| map_window_error(window, e, BackendOperation::WindowGeometryRead, what))
    }

    /// `AXFocused` in an app that reports `AXFrontmost`: per-app `AXFocused` alone also holds
    /// for a background app's key window.
    pub(super) fn owns_keyboard_focus(&self, window: &AxWindowSnapshot) -> Result<bool, AxError> {
        Ok(window.focused_in_app && self.client.app_frontmost(window.window_id)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classify(error: AxError) -> Result<OperationResult<()>, BackendError> {
        ax_write_failure(
            WindowId::new(1),
            error,
            BackendOperation::WindowMove,
            "write",
        )
    }

    #[test]
    fn a_write_error_maps_to_its_outcome() {
        assert!(matches!(
            classify(AxError::ApiDisabled),
            Ok(OperationResult::Denied {
                reason: DiagnosticCode::PermissionRequired
            })
        ));
        assert!(matches!(
            classify(AxError::AttributeUnsupported),
            Ok(OperationResult::Unsupported {
                reason: DiagnosticCode::OperationAbsent
            })
        ));
        assert!(matches!(
            classify(AxError::CannotComplete),
            Ok(OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::ConfirmationTimeout
            })
        ));
        assert!(classify(AxError::Failure).is_err());
    }
}
