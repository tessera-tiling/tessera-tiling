// SPDX-License-Identifier: GPL-3.0-or-later
//! The facet table and everything generated from it: the `Facet` list and the
//! facet-to-operation relation.

use super::SessionDriver;
use crate::capabilities::BackendOperation;

/// The one facet table: each row names the accessor (on the driver, the session and the
/// contract subject alike), the facet trait, the operation a missing facet reports as
/// unsupported, and the operations the handle serves. Every list of facets in the crate
/// is generated from it by passing a generator macro, so a new facet is one row.
#[doc(hidden)]
#[macro_export]
macro_rules! for_each_facet {
    ($generator:ident) => {
        $generator! {
            /// Places a window at an explicit frame and re-reads the effective one.
            GeometryRequest => geometry_request: GeometryRequest,
                WindowMove, [WindowMove, WindowResize];
            /// Event-driven placement of a window frame.
            GeometrySubmit => geometry_submit: GeometrySubmit,
                WindowMove, [WindowMove, WindowResize];
            /// Iconifies a window.
            WindowMinimize => window_minimize: WindowMinimize,
                WindowMinimize, [WindowMinimize];
            /// Places a window in the real OS fullscreen mode.
            WindowFullscreen => window_fullscreen: WindowFullscreen,
                WindowFullscreen, [WindowFullscreen];
            /// Takes a window out of, or into, the maximized state.
            WindowMaximize => window_maximize: WindowMaximize,
                WindowMaximize, [WindowUnmaximize, WindowMaximize];
            /// Reads the window that owns input focus.
            WindowFocusRead => window_focus_read: WindowFocusRead,
                WindowFocusRead, [WindowFocusRead];
            /// Requests a focus change.
            WindowFocusRequest => window_focus_request: WindowFocusRequest,
                WindowFocusRequest, [WindowFocusRequest];
            /// Enumerates workspaces and reads the active one.
            WorkspaceEnumeration => workspace_enumeration: WorkspaceEnumeration,
                WorkspaceEnumerate, [WorkspaceEnumerate, WorkspaceObserve];
            /// Switches the active workspace.
            WorkspaceActivation => workspace_activation: WorkspaceActivation,
                WorkspaceActivate, [WorkspaceActivate];
            /// Moves a window to another workspace.
            WindowWorkspaceMove => window_workspace_move: WindowWorkspaceMove,
                WindowWorkspaceMove, [WindowWorkspaceMove];
            /// Pins a window across every workspace.
            WindowSticky => window_sticky: WindowSticky,
                WindowSticky, [WindowSticky];
            /// Enumerates the outputs of the session.
            OutputEnumeration => output_enumeration: OutputEnumeration,
                OutputEnumerate, [OutputEnumerate];
            /// Reads the frame, scale and rotation of an output.
            OutputGeometry => output_geometry: OutputGeometry,
                OutputGeometryRead, [OutputGeometryRead];
            /// Registers global shortcuts.
            HotkeyRegister => hotkey_register: GlobalHotkeyRegister,
                GlobalHotkeyRegister, [GlobalHotkeyRegister];
            /// Releases the global shortcuts this session owns.
            HotkeyUnregister => hotkey_unregister: GlobalHotkeyUnregister,
                GlobalHotkeyUnregister, [GlobalHotkeyUnregister];
            /// Read-only dumps of the window system: an adapter that cannot inspect
            /// reports the operation as unsupported instead of an empty session.
            Inspection => inspection: InspectionFacet,
                WindowInspect, [WindowInspect];
            /// Hiding and restoring window decorations: an adapter without the facet
            /// never accepts a request that leaves the window unchanged.
            Decorations => decorations: DecorationFacet,
                DecorationSet, [DecorationRead, DecorationSet];
            /// Picking a window by clicking it: an adapter without the facet never
            /// starts a pick that no click can end.
            Picker => picker: PickerFacet,
                WindowPick, [WindowPick];
            /// Keeping a window of this process above the others.
            WindowAbove => window_above: WindowAbove,
                WindowAbove, [WindowAbove];
            /// Giving a window of this process an opaque background before its first paint.
            WindowBackground => window_background: WindowBackground,
                WindowBackground, [WindowBackground];
            /// Reading where the pointer is.
            PointerPosition => pointer_position: PointerPosition,
                PointerRead, [PointerRead];
            /// Reading the size limits the platform reports for a window.
            WindowSizeLimits => window_size_limits: WindowSizeLimitsRead,
                WindowSizeLimitsRead, [WindowSizeLimitsRead];
        }
    };
}
pub(crate) use for_each_facet;

/// The `SessionDriver` accessors: each forwards to [`SessionDriver::wrapped`], so without
/// a wrapped driver the facet is absent.
macro_rules! driver_accessors {
    ($($(#[$doc:meta])* $variant:ident => $method:ident: $facet:ident,
        $unsupported:ident, [$($operation:ident),+];)*) => {
        $(
            $(#[$doc])*
            fn $method(&self) -> Option<&dyn $facet> {
                self.wrapped()?.$method()
            }
        )*
    };
}
pub(crate) use driver_accessors;

/// The `BackendSession` accessors: the driver's handle, or the unsupported error.
macro_rules! session_accessors {
    ($($(#[$doc:meta])* $variant:ident => $method:ident: $facet:ident,
        $unsupported:ident, [$($operation:ident),+];)*) => {
        $(
            $(#[$doc])*
            pub fn $method(&self) -> Result<&dyn $facet, BackendError> {
                self.driver
                    .$method()
                    .ok_or_else(|| unsupported(BackendOperation::$unsupported))
            }
        )*
    };
}
pub(crate) use session_accessors;

/// Every facet accessor of [`SessionDriver`]; the enum is the one list.
///
/// `present` is generated from the table, so a variant without a probe cannot exist.
/// The name is the accessor's own.
macro_rules! facet_enum {
    ($($(#[$doc:meta])* $variant:ident => $method:ident: $facet:ident,
        $unsupported:ident, [$($operation:ident),+];)*) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, strum::IntoStaticStr, strum::VariantArray)]
        #[strum(serialize_all = "snake_case")]
        pub enum Facet {
            $($variant),*
        }

        impl Facet {
            pub fn present<D: SessionDriver + ?Sized>(self, driver: &D) -> bool {
                match self {
                    $(Self::$variant => driver.$method().is_some()),*
                }
            }
        }
    };
}

/// The operations each facet handle serves; the one production copy of the
/// facet↔operation relation.
///
/// Meaning: a handle serves *all* the operations of its row. A driver exposing
/// the facet therefore implements every one of them (`ContractSubject::implements`,
/// `declaration_mismatches`), and a driver that exposes a facet only when *all*
/// its operations are declared (the shared test doubles) is consistent with it.
/// An operation may be served by more than one facet (`GeometryRequest` and
/// `GeometrySubmit` both place a window); a facet needs one variant and one row.
macro_rules! facet_operations {
    ($($(#[$doc:meta])* $variant:ident => $method:ident: $facet:ident,
        $unsupported:ident, [$($operation:ident),+];)*) => {
        pub const FACET_OPERATIONS: &[(Facet, &[BackendOperation])] = &[
            $((Facet::$variant, &[$(BackendOperation::$operation),+])),*
        ];
    };
}

for_each_facet!(facet_enum);

for_each_facet!(facet_operations);

impl Facet {
    /// The operations this facet's handle serves: its [`FACET_OPERATIONS`] row.
    pub const fn operations(self) -> &'static [BackendOperation] {
        let mut index = 0;
        while index < FACET_OPERATIONS.len() {
            let (facet, operations) = FACET_OPERATIONS[index];
            if facet as u8 == self as u8 {
                return operations;
            }
            index += 1;
        }
        unreachable!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use strum::VariantArray;

    /// The table is the one facet↔operation list: each facet has exactly one
    /// row, so a new variant cannot be left out.
    #[test]
    fn facet_operations_lists_every_facet_exactly_once() {
        for facet in Facet::VARIANTS {
            let rows = FACET_OPERATIONS
                .iter()
                .filter(|(listed, _)| listed == facet)
                .count();
            assert_eq!(rows, 1, "{facet:?} must have exactly one row");
        }
        assert_eq!(FACET_OPERATIONS.len(), Facet::VARIANTS.len());
    }

    /// An operation in no row is served by the session contract itself.
    #[test]
    fn only_the_session_operations_are_in_no_facet_row() {
        let unserved: Vec<BackendOperation> = BackendOperation::ALL
            .into_iter()
            .filter(|operation| {
                !FACET_OPERATIONS
                    .iter()
                    .any(|(_, operations)| operations.contains(operation))
            })
            .collect();
        assert_eq!(
            unserved,
            [
                BackendOperation::WindowEnumerate,
                BackendOperation::WindowObserve,
                BackendOperation::WindowGeometryRead,
                BackendOperation::OutputObserve,
            ]
        );
    }
}
