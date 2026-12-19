// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral `tessera-backend` facets the Xfwm4 session implements: focus, geometry,
//! workspaces, outputs, the picker, the pointer position and the size limits.

pub(crate) mod focus;
pub(crate) mod geometry;
pub(crate) mod outputs;
pub(crate) mod picker;
pub(crate) mod workspace;

use crate::session::drain::EventDrain;
use tessera_core::WorkspaceId;

use crate::contracts::geometry::client_frame;

use std::cell::RefCell;
use std::os::fd::BorrowedFd;
use std::time::Duration;

use tessera_backend::operation::TraceStage;
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, FocusOutcome, GeometryOutcome, GeometryRequest,
    GeometrySubmit, OperationResult, OutputEnumeration, OutputGeometry, OutputId, OutputInfo,
    SessionDriver, WarpOutcome, WindowAbove, WindowAboveOutcome, WindowBackground,
    WindowBackgroundOutcome, WindowFocusRead, WindowFocusRequest, WindowId, WindowMaximize,
    WindowMinimize, WindowSticky, WindowStickyOutcome, WindowWorkspaceMove,
    WindowWorkspaceMoveOutcome, WorkspaceActivation, WorkspaceActivationOutcome,
    WorkspaceEnumeration,
};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as RandrExt;
use x11rb::protocol::xproto::{ConnectionExt as XprotoExt, Window};
use x11rb::rust_connection::RustConnection;

use crate::client::raw_window;
use crate::client::{batch, controller};
use crate::error::{malformed, protocol_error};
use crate::session::TracedOp;
use crate::session::{SessionInner, Xfwm4Session};
use crate::xfwm4::ewmh::{self, Atoms};
use crate::xfwm4::mouse_filter;
use crate::xfwm4::{has_logical_monitors, randr, randr_version};
#[cfg(test)]
use std::sync::Arc;
#[cfg(test)]
use tessera_backend::operation::{Clock, OperationId};
use tessera_backend::{PointerPosition, WindowSizeLimits, WindowSizeLimitsRead};
use tessera_core::geometry::Point;
use x11rb::protocol::xproto::QueryPointerReply;

impl PointerPosition for Xfwm4Session {
    /// The pointer in root coordinates, the space the RandR outputs use.
    fn pointer(&self) -> Result<Point, BackendError> {
        Ok(root_point(&self.query_pointer()?))
    }
}

/// The root position of `reply`; the window-relative one is another space.
fn root_point(reply: &QueryPointerReply) -> Point {
    Point::new(i32::from(reply.root_x), i32::from(reply.root_y))
}

impl WindowSizeLimitsRead for Xfwm4Session {
    /// The minimum (base size and increment applied) and the maximum the client declared. The
    /// inventory metadata is the one read of the property, so the facet costs no round trip.
    fn size_limits(&self, window: WindowId) -> Result<WindowSizeLimits, BackendError> {
        let metadata = self.window_metadata(window, None)?.unwrap_or_default();
        Ok(WindowSizeLimits {
            minimum: metadata.minimum_size,
            maximum: metadata.maximum_size,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pointer_at(root_x: i16, root_y: i16) -> QueryPointerReply {
        QueryPointerReply {
            same_screen: true,
            sequence: 0,
            length: 0,
            root: 1,
            child: 0,
            root_x,
            root_y,
            win_x: 11,
            win_y: 22,
            mask: 0_u16.into(),
        }
    }

    #[test]
    fn the_pointer_is_the_root_position_not_the_window_relative_one() {
        assert_eq!(root_point(&pointer_at(1500, 400)), Point::new(1500, 400));
    }

    #[test]
    fn a_monitor_left_of_the_origin_gives_negative_coordinates() {
        assert_eq!(root_point(&pointer_at(-300, -20)), Point::new(-300, -20));
    }
}
