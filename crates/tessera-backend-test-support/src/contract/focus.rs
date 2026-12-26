// SPDX-License-Identifier: GPL-3.0-or-later
//! Focus cases: reading the focus and requesting it.

use super::{ContractFixture, ContractSubject};
use tessera_backend::facets::{WindowFocusRead, WindowFocusRequest, confirm_focus};
use tessera_backend::operation::OperationResult;
use tessera_backend::registry::BackendError;
use tessera_backend::{FocusOutcome, WindowId};

use super::fakes::FacetDriver;
use super::model::focus_noop_violations_on;
use super::session::{Timeline, settle};

/// The focus read names the window the platform focuses.
pub(super) fn focus_read_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    match (
        subject.window_focus_read.map(|read| read.focused()),
        fixture.native.focused,
    ) {
        (None, _) => vec!["focus.operation-missing".to_owned()],
        (Some(Err(error)), _) => vec![format!("focus.read-failed: {error}")],
        (Some(Ok(_)), None) => vec!["focus.read-not-judged: no native focus".to_owned()],
        (Some(Ok(read)), Some(native)) if read != native => vec![format!(
            "focus.read-misreported: native {native:?}, read {read:?}"
        )],
        (Some(Ok(_)), Some(_)) => Vec::new(),
    }
}

/// Focusing must become observable through the focus read and, with the session at hand, in the
/// next inventory's active window.
pub(super) fn focus_case(subject: &ContractSubject<'_>, fixture: &ContractFixture) -> Vec<String> {
    let (Some(request), Some(read)) = (subject.window_focus_request, subject.window_focus_read)
    else {
        return vec!["focus.operation-missing".to_owned()];
    };
    let timeline = subject.timeline();
    let mut found = focus_violations_on(timeline, request, read, fixture);
    if found.is_empty()
        && let Some(driver) = subject.driver
    {
        let mut active = Ok(None);
        let shown = settle(timeline, || {
            let _ = driver.events();
            active = driver.snapshot().map(|snapshot| snapshot.active_window);
            active == Ok(Some(fixture.window))
        });
        if !shown {
            found.push(format!(
                "focus.focus-not-observed: inventory active window {active:?}"
            ));
        }
    }
    found
}

/// Focusing the focused window is reported as a no-op.
pub(super) fn focus_noop_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    match (subject.window_focus_request, subject.window_focus_read) {
        (Some(request), Some(read)) => {
            focus_noop_violations_on(subject.timeline(), request, read, fixture)
        }
        _ => vec!["focus.noop.focus-not-observed: no focus read".to_owned()],
    }
}

/// The population owns this second window. Never focus an arbitrary desktop window.
pub(super) fn focus_minimized_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    use tessera_core::observed::Observed;

    let (Some(driver), Some(request), Some(read)) = (
        subject.driver,
        subject.window_focus_request,
        subject.window_focus_read,
    ) else {
        return vec!["focus.minimized-not-judged: missing session or focus facet".to_owned()];
    };
    let Some(window) = subject.minimized_window.filter(|id| *id != fixture.window) else {
        return vec!["focus.minimized-not-judged: missing separate window".to_owned()];
    };
    let iconic = || {
        let _ = driver.events();
        driver
            .snapshot()
            .ok()?
            .window(window)
            .map(|info| info.state.iconic)
    };
    if !settle(subject.timeline(), || {
        iconic() == Some(Observed::Known(true))
    }) {
        return vec!["focus.minimized-not-judged: window was not minimized".to_owned()];
    }
    match request.focus(window) {
        Ok(OperationResult::Applied { .. } | OperationResult::Partial { .. }) => {}
        other => return vec![format!("focus.minimized-request-failed: {other:?}")],
    }
    if settle(subject.timeline(), || {
        iconic() == Some(Observed::Known(false)) && read.focused() == Ok(Some(window))
    }) {
        Vec::new()
    } else {
        vec!["focus.minimized-not-restored".to_owned()]
    }
}

/// Focusing must become observable, and an unmanaged window must never be
/// reported as focused.
fn focus_violations_on(
    timeline: &dyn Timeline,
    request: &dyn WindowFocusRequest,
    read: &dyn WindowFocusRead,
    fixture: &ContractFixture,
) -> Vec<String> {
    let mut found = Vec::new();
    match request.focus(fixture.window) {
        Ok(OperationResult::Applied { .. }) | Ok(OperationResult::Partial { .. }) => {
            let observed = settle(timeline, || read.focused() == Ok(Some(fixture.window)));
            if !observed {
                found.push(format!("focus.focus-not-observed: {:?}", read.focused()));
            }
        }
        Ok(OperationResult::Unsupported { reason }) => {
            found.push(format!("focus.focus-failed: unsupported ({reason})"));
        }
        Ok(OperationResult::Denied { reason }) => {
            found.push(format!("focus.focus-failed: {reason}"));
        }
        Ok(OperationResult::PendingConfirmation { .. }) => {
            found.push("focus.focus-failed: pending".to_owned());
        }
        Err(error) => found.push(format!("focus.focus-failed: {error}")),
    }
    // Focusing a vanished window is an error, never a success.
    if matches!(
        request.focus(fixture.gone_window),
        Ok(OperationResult::Applied { .. })
    ) {
        found.push("focus.gone-window-succeeded".to_owned());
    }
    // Pointer warp is either answered or explicitly unsupported.
    match request.warp_pointer(fixture.window) {
        Ok(
            OperationResult::Applied { .. }
            | OperationResult::Partial { .. }
            | OperationResult::Unsupported { .. },
        ) => {}
        other => found.push(format!("focus.warp-error: {other:?}")),
    }
    found
}

impl WindowFocusRead for FacetDriver {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        Ok(Some(self.window()))
    }
}

impl WindowFocusRequest for FacetDriver {
    fn warp_pointer(
        &self,
        _window: tessera_core::layout::WindowId,
    ) -> Result<
        tessera_backend::OperationResult<tessera_backend::WarpOutcome>,
        tessera_backend::BackendError,
    > {
        Ok(tessera_backend::OperationResult::Unsupported {
            reason: tessera_backend::DiagnosticCode::OperationAbsent,
        })
    }
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        // The double's focus never moves: the window of its snapshot owns it from the start.
        Ok(OperationResult::Applied {
            observed: confirm_focus(window, self.focused()?, Some(window))
                .expect("the window is the one focused after the request"),
            at: self.now(),
        })
    }
}
