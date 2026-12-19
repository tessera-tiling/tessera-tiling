// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests for the macOS Accessibility adapter.
//!
//! Guarantees proven here:
//! 1. `sem_accessibility_move_is_denied_and_writes_nothing`:
//!    Without TCC Accessibility trust (`AXIsProcessTrusted`), `WindowMove` / `GeometryRequest`
//!    returns `Denied(PermissionRequired)` and performs zero writes to the AX client.
//! 2. `an_attribute_without_a_mutator_is_unsupported`:
//!    An attribute without a supported mutator (`is_attribute_settable == false` or
//!    `AxError::AttributeUnsupported`) returns `Ok(OperationResult::Unsupported)`,
//!    never an invented permission denial and never a raw error.
//! 3. `a_revoked_permission_invalidates_capabilities_before_the_next_mutation`:
//!    When TCC trust is revoked at runtime, the next mutation immediately invalidates
//!    mutation capabilities, writes nothing, and returns
//!    `Denied(PermissionRequired)`.
//! 4. Spaces honesty (`WorkspaceEnumeration`, `WorkspaceActivation`, `WindowWorkspaceMove`):
//!    Always reports `Unavailable` in capabilities and returns `None` for session facets.
//! 5. Reread confirmation:
//!    `GeometryRequest::request` returns `OperationResult::Applied` only after AX reread confirms
//!    the exact requested frame, returns `OperationResult::Partial` when reread diverges (clamped),
//!    and stamps `Applied` with the injected `Clock`.

#[path = "common/mod.rs"]
mod common;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use tessera_backend::capabilities::{BackendOperation, CapabilityReport, OperationSet};
use tessera_backend::facets::{GeometryRequest, GeometryStatus};
use tessera_backend::operation::{Clock, DiagnosticCode, OperationId, OperationResult};
use tessera_backend::registry::BackendEvent;
use tessera_backend::registry::{
    BackendError, BackendFactory, BackendRegistry, SessionDriver, SessionFacts,
};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend::{ObservationStage, WindowId};
use tessera_backend_macos::client::{AxAttribute, AxClient, AxWindowSnapshot, ScreenWindow};
use tessera_backend_macos::error::AxError;
use tessera_backend_macos::mock::{AxWriteAction, MockAxClient, ax_window};
use tessera_backend_macos::{MacOsAxFactory, MacOsAxSession};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;

/// The report a session opened on `client` derives from its served facets and its probe.
pub(crate) fn opened_report(client: &Arc<MockAxClient>) -> CapabilityReport {
    let probe = MacOsAxFactory::new(client.clone()).probe();
    CapabilityReport::from_session(&MacOsAxSession::new(client.clone()), &probe)
}

pub(crate) fn make_test_window(
    id: WindowId,
    frame: Rect,
    movable: bool,
    resizable: bool,
) -> AxWindowSnapshot {
    let mut settable_attributes = HashSet::new();
    if movable {
        settable_attributes.insert(AxAttribute::Position);
    }
    if resizable {
        settable_attributes.insert(AxAttribute::Size);
    }
    settable_attributes.insert(AxAttribute::Main);
    settable_attributes.insert(AxAttribute::Minimized);

    AxWindowSnapshot {
        window_id: id,
        pid: Some(12345),
        app_id: "com.apple.Terminal".to_owned(),
        executable: "Terminal".to_owned(),
        app_name: "Terminal".to_owned(),
        title: "Terminal — fish — 80x24".to_owned(),
        frame,
        focused: true,
        focused_in_app: true,
        resizable,
        movable,
        settable_attributes,
        ..ax_window(1)
    }
}

#[path = "contract/adapter_semantics.rs"]
mod adapter_semantics;
#[path = "contract/capabilities.rs"]
mod capabilities;
#[path = "contract/drag_hover.rs"]
mod drag_hover;
#[path = "contract/fullscreen.rs"]
mod fullscreen;
#[path = "contract/geometry_outcome.rs"]
mod geometry_outcome;
#[path = "contract/outputs.rs"]
mod outputs;
#[path = "contract/permissions.rs"]
mod permissions;
#[path = "contract/pointer_resize.rs"]
mod pointer_resize;
#[path = "contract/session_events.rs"]
mod session_events;
#[path = "contract/write_frame.rs"]
mod write_frame;
