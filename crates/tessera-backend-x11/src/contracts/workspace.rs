// SPDX-License-Identifier: GPL-3.0-or-later
//! The workspace facet and the workspace list.

use super::*;

impl Xfwm4Session {
    /// The active workspace, every workspace and their names, read from
    /// `source`: the tick's [`RootReads`] for the inventory, the connection
    /// for a direct question.
    #[doc(hidden)]
    pub fn workspace_data<S: ewmh::PropertySource + ?Sized>(
        &self,
        source: &S,
    ) -> Result<(WorkspaceId, Vec<WorkspaceId>, Vec<String>), BackendError> {
        let count = tessera_core::workspace::workspace_count_or_one(ewmh::read_desktop_count(
            source,
            self.root,
            &self.atoms,
        )?);
        let active = tessera_core::workspace::active_workspace_or_first(
            ewmh::read_current_desktop(source, self.root, &self.atoms)?,
        );
        let ids = (0..count).map(WorkspaceId::new).collect::<Vec<_>>();
        let names = ewmh::read_desktop_names(source, self.root, &self.atoms)?;
        Ok((
            active,
            ids,
            tessera_core::workspace::pad_workspace_names(names, count),
        ))
    }
}

impl WorkspaceEnumeration for Xfwm4Session {
    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        Ok(self.workspace_data(&self.connection)?.1)
    }
    fn active(&self) -> Result<WorkspaceId, BackendError> {
        Ok(self.workspace_data(&self.connection)?.0)
    }
}

impl WorkspaceActivation for Xfwm4Session {
    fn activate(
        &self,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WorkspaceActivationOutcome>, BackendError> {
        self.drive_reread(|| {
            let mut op = TracedOp::begin(self);
            let count = ewmh::read_desktop_count(&self.connection, self.root, &self.atoms)?;
            if !tessera_core::geometry::workspace_index_exists(workspace.raw(), count) {
                return Err(BackendError::malformed(
                    "workspace",
                    "desktop index is outside the current desktop list",
                ));
            }
            let active = self.active()?;
            if let Some(observed) =
                WorkspaceActivationOutcome::confirm(workspace, active.raw(), false)
            {
                return Ok(OperationResult::Applied {
                    observed,
                    at: self.clock.now(),
                });
            }
            ewmh::send_client_message(
                &self.connection,
                self.root,
                self.root,
                self.atoms.net_current_desktop,
                [workspace.raw(), x11rb::CURRENT_TIME, 0, 0, 0],
            )?;
            op.record(TraceStage::Reread);
            let confirmed = self.settle(BackendOperation::WorkspaceActivate, || {
                Ok(WorkspaceActivationOutcome::confirm(
                    workspace,
                    self.active()?.raw(),
                    true,
                ))
            })?;
            match confirmed {
                Some(observed) => Ok(OperationResult::Applied {
                    observed,
                    at: self.clock.now(),
                }),
                None => incomplete_observation(),
            }
        })
    }
}

impl WindowWorkspaceMove for Xfwm4Session {
    fn move_window_to(
        &self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WindowWorkspaceMoveOutcome>, BackendError> {
        self.drive_reread(|| {
            let mut op = TracedOp::begin(self);
            let raw = raw_window(window)?;
            let count = ewmh::read_desktop_count(&self.connection, self.root, &self.atoms)?;
            if !tessera_core::geometry::workspace_index_exists(workspace.raw(), count) {
                return Err(BackendError::malformed(
                    "workspace",
                    "desktop index is outside the current desktop list",
                ));
            }
            crate::client::ensure_client(&self.connection, self.root, &self.atoms, window)?;
            let observed_desktop = ewmh::read_window_desktop(&self.connection, raw, &self.atoms)?;
            if let Some(observed) = WindowWorkspaceMoveOutcome::confirm(
                window,
                workspace,
                observed_desktop.as_slice(),
                false,
            ) {
                return Ok(OperationResult::Applied {
                    observed,
                    at: self.clock.now(),
                });
            }
            ewmh::send_window_to_workspace(
                &self.connection,
                self.root,
                window,
                self.atoms.net_wm_desktop,
                workspace,
            )?;
            op.record(TraceStage::Reread);
            let confirmed = self.settle(BackendOperation::WindowWorkspaceMove, || {
                let observed_desktop =
                    ewmh::read_window_desktop(&self.connection, raw, &self.atoms)?;
                Ok(WindowWorkspaceMoveOutcome::confirm(
                    window,
                    workspace,
                    observed_desktop.as_slice(),
                    true,
                ))
            })?;
            match confirmed {
                Some(observed) => Ok(OperationResult::Applied {
                    observed,
                    at: self.clock.now(),
                }),
                None => incomplete_observation(),
            }
        })
    }
}

impl WindowSticky for Xfwm4Session {
    /// EWMH: `_NET_WM_STATE_STICKY` (or `_NET_WM_DESKTOP` on all desktops).
    /// The request is sent, then the state is read back: applied only once
    /// the server shows it, unconfirmed otherwise.
    fn set_window_sticky(
        &self,
        window: WindowId,
        sticky: bool,
    ) -> Result<OperationResult<WindowStickyOutcome>, BackendError> {
        self.drive_reread(|| {
            let mut op = TracedOp::begin(self);
            let raw = raw_window(window)?;
            crate::client::ensure_client(&self.connection, self.root, &self.atoms, window)?;
            let observed_sticky =
                ewmh::read_window_state(&self.connection, raw, &self.atoms, None)?
                    .sticky
                    .is_known_true();
            if let Some(observed) =
                WindowStickyOutcome::confirm(window, sticky, observed_sticky, false)
            {
                return Ok(OperationResult::Applied {
                    observed,
                    at: self.clock.now(),
                });
            }
            let current_workspace = self.active()?;
            let target_workspace =
                tessera_core::workspace::sticky_workspace_target(sticky, current_workspace)
                    .unwrap_or(current_workspace);
            ewmh::send_window_sticky(
                &self.connection,
                self.root,
                window,
                self.atoms.net_wm_desktop,
                sticky,
                target_workspace,
            )?;
            op.record(TraceStage::Reread);
            let confirmed = self.settle(BackendOperation::WindowSticky, || {
                let observed_sticky =
                    ewmh::read_window_state(&self.connection, raw, &self.atoms, None)?
                        .sticky
                        .is_known_true();
                Ok(WindowStickyOutcome::confirm(
                    window,
                    sticky,
                    observed_sticky,
                    true,
                ))
            })?;
            match confirmed {
                Some(observed) => Ok(OperationResult::Applied {
                    observed,
                    at: self.clock.now(),
                }),
                None => incomplete_observation(),
            }
        })
    }
}

impl WindowAbove for Xfwm4Session {
    fn prepare_no_focus(&self, window: WindowId) -> Result<(), BackendError> {
        ewmh::refuse_focus(&self.connection, raw_window(window)?, &self.atoms)
    }

    /// EWMH: `_NET_WM_STATE_ADD` of `_NET_WM_STATE_ABOVE`, then `_NET_WM_STATE` read back:
    /// applied only once the property lists ABOVE, unconfirmed otherwise.
    ///
    /// The read-back does not wait: the manager applies the request after the server has it, and
    /// a caller may be a GUI main loop. `Partial` (or `WindowGone` for a window the manager does
    /// not list yet) means "ask again later"; the request is idempotent, and the repeat finds
    /// the state and reports `Applied`.
    ///
    /// The window is marked first as one that takes no focus, which needs no manager. A toolkit
    /// may write its own properties each time it shows the window, so every call marks it.
    fn keep_window_above(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowAboveOutcome>, BackendError> {
        self.drive_reread(|| {
            let mut op = TracedOp::begin(self);
            let raw = raw_window(window)?;
            ewmh::refuse_focus(&self.connection, raw, &self.atoms)?;
            crate::client::ensure_client(&self.connection, self.root, &self.atoms, window)?;
            if ewmh::window_is_above(&self.connection, raw, &self.atoms)? {
                return Ok(OperationResult::Applied {
                    observed: WindowAboveOutcome::NoOp { window },
                    at: self.clock.now(),
                });
            }
            ewmh::request_above(&self.connection, self.root, raw, &self.atoms)?;
            op.record(TraceStage::Reread);
            match WindowAboveOutcome::confirm(
                window,
                ewmh::window_is_above(&self.connection, raw, &self.atoms)?,
            ) {
                Some(observed) => Ok(OperationResult::Applied {
                    observed,
                    at: self.clock.now(),
                }),
                None => incomplete_observation(),
            }
        })
    }

    /// The EWMH state itself, read from `_NET_WM_STATE` whatever a request answered.
    fn window_is_above(&self, window: WindowId) -> Result<Option<bool>, BackendError> {
        let raw = raw_window(window)?;
        Ok(Some(ewmh::window_is_above(
            &self.connection,
            raw,
            &self.atoms,
        )?))
    }
}

impl WindowBackground for Xfwm4Session {
    fn set_background_image(
        &self,
        window: WindowId,
        width: u16,
        height: u16,
        pixels: &[u8],
    ) -> Result<OperationResult<WindowBackgroundOutcome>, BackendError> {
        self.drive_reread(|| {
            let _op = TracedOp::begin(self);
            if ewmh::install_background_image(
                &self.connection,
                raw_window(window)?,
                width,
                height,
                pixels,
            )? {
                Ok(OperationResult::unconfirmed())
            } else {
                Ok(OperationResult::Unsupported {
                    reason: tessera_backend::DiagnosticCode::CapabilityUnavailable,
                })
            }
        })
    }

    /// Core protocol `ChangeWindowAttributes` with `CWBackPixel`, which works before the window
    /// is mapped or managed (xfwm4 reparents it into a frame and shows black until the first
    /// paint, because GDK creates its windows without a background).
    ///
    /// X11 has no request that returns a window's background pixel, so the change is never
    /// observed: an accepted request is `Partial` with `IncompleteObservation`, not `Applied`.
    /// A palette visual has no pixel for a colour and is `Unsupported`.
    fn set_opaque_background(
        &self,
        window: WindowId,
        rgb: [u8; 3],
    ) -> Result<OperationResult<WindowBackgroundOutcome>, BackendError> {
        self.drive_reread(|| {
            let _op = TracedOp::begin(self);
            let raw = raw_window(window)?;
            if ewmh::set_background_rgb(&self.connection, raw, rgb)? {
                Ok(OperationResult::unconfirmed())
            } else {
                Ok(OperationResult::Unsupported {
                    reason: tessera_backend::DiagnosticCode::CapabilityUnavailable,
                })
            }
        })
    }

    /// X11 has no request that returns a window's background pixel.
    fn window_background_rgb(&self, _window: WindowId) -> Result<Option<[u8; 3]>, BackendError> {
        Ok(None)
    }
}

#[cfg(test)]
mod background_pixel_tests {
    use tessera_backend_test_support::contract::OPAQUE_BACKGROUND;
    use x11rb::protocol::xproto::VisualClass;

    use crate::xfwm4::ewmh::visual_pixel;

    #[test]
    fn a_true_colour_pixel_scales_each_channel_to_its_mask() {
        let rgb24 = [0xff0000, 0x00ff00, 0x0000ff];
        let expected = u32::from_be_bytes([
            0,
            OPAQUE_BACKGROUND[0],
            OPAQUE_BACKGROUND[1],
            OPAQUE_BACKGROUND[2],
        ]);
        assert_eq!(
            visual_pixel(VisualClass::TRUE_COLOR, rgb24, OPAQUE_BACKGROUND),
            Some(expected)
        );
        let rgb565 = [0xf800, 0x07e0, 0x001f];
        assert_eq!(
            visual_pixel(VisualClass::TRUE_COLOR, rgb565, [255, 255, 255]),
            Some(0xffff)
        );
    }

    #[test]
    fn a_palette_visual_has_no_pixel() {
        assert_eq!(
            visual_pixel(VisualClass::PSEUDO_COLOR, [0; 3], [1, 2, 3]),
            None
        );
    }
}
use tessera_backend::confirm::reread_until;
use tessera_backend::timing::{BackendTimings, REREAD_INTERVAL};

impl Xfwm4Session {
    /// Rereads until `read` confirms the request or the settle budget runs
    /// out, waiting on the connection between rereads.
    fn settle<T>(
        &self,
        operation: BackendOperation,
        read: impl FnMut() -> Result<Option<T>, BackendError>,
    ) -> Result<Option<T>, BackendError> {
        reread_until(
            self.clock.as_ref(),
            &BackendTimings::DEFAULT,
            |pause| {
                wait_readable(
                    operation,
                    std::os::fd::AsFd::as_fd(self.connection.stream()),
                    pause,
                )
            },
            read,
        )
    }
}

/// Blocks until `fd` is readable or the pause runs out. The pause is capped at
/// [`REREAD_INTERVAL`], so the whole-seconds field of the timeout stays zero.
/// An interrupted wait returns early, which only shortens one pause.
fn wait_readable(
    operation: BackendOperation,
    fd: BorrowedFd<'_>,
    pause: Duration,
) -> Result<(), BackendError> {
    let pause = pause.min(REREAD_INTERVAL);
    let timeout = rustix::event::Timespec {
        tv_sec: 0,
        tv_nsec: pause.subsec_nanos().into(),
    };
    let mut fds = [rustix::event::PollFd::new(
        &fd,
        rustix::event::PollFlags::IN,
    )];
    match rustix::event::poll(&mut fds, Some(&timeout)) {
        Ok(_) => Ok(()),
        Err(error) if error == rustix::io::Errno::INTR => Ok(()),
        Err(error) => Err(BackendError::fault(
            operation,
            tessera_backend::FaultKind::Disconnected,
            format!("the connection could not be polled: {error}"),
        )),
    }
}

/// A request was accepted but nothing can confirm its effect.
fn incomplete_observation<T>() -> Result<OperationResult<T>, BackendError> {
    Ok(OperationResult::Partial {
        observed: None,
        detail: tessera_backend::DiagnosticCode::IncompleteObservation,
    })
}

#[cfg(test)]
mod workspace_validation_tests {
    use tessera_backend::operation::SystemClock;

    use super::*;

    /// Both facets refuse a workspace index outside the desktop list with
    /// the malformed error that names `workspace`, before any message is
    /// sent: the count is read over X11 and the index is judged by
    /// `tessera_core::geometry::workspace_index_exists`.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_call_to_a_workspace_outside_the_desktop_list_fails_as_malformed() {
        let Some((connection, screen_num)) = crate::common::connect_or_unrun(
            "a_call_to_a_workspace_outside_the_desktop_list_fails_as_malformed",
        ) else {
            return;
        };
        let root = connection.setup().roots[screen_num].root;
        let session = Xfwm4Session::for_tests(connection, root, Arc::new(SystemClock), false);
        let activation = session
            .activate(WorkspaceId::new(999))
            .expect_err("an index outside the desktop list must not activate");
        assert!(
            matches!(&activation, BackendError::Malformed { property, .. } if property == "workspace"),
            "{activation:?}"
        );
        let movement = session
            .move_window_to(WindowId::new(0xDEAD_BEEF), WorkspaceId::new(999))
            .expect_err("an index outside the desktop list must not move a window");
        assert!(
            matches!(&movement, BackendError::Malformed { property, .. } if property == "workspace"),
            "{movement:?}"
        );
    }
}
