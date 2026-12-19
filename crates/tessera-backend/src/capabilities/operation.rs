// SPDX-License-Identifier: GPL-3.0-or-later
//! The atomic operation list and the bitset that stores it.

use std::fmt;

use strum::VariantArray;

use crate::session::{Facet, SessionDriver};

/// One atomic operation a window-manager backend may offer (§3.2).
///
/// Inventory (`snapshot`) and change notification (`events`) are part of the
/// session contract itself; everything else that can fail on a given platform
/// is one operation here.
#[derive(
    Clone, Copy, Debug, strum::EnumCount, Eq, Hash, Ord, PartialEq, PartialOrd, strum::VariantArray,
)]
pub enum BackendOperation {
    /// List top-level managed and unmanaged windows in session.
    WindowEnumerate,
    /// Receive window lifecycle and geometry change notifications.
    WindowObserve,
    /// Read the bounding frame/geometry of a managed window.
    WindowGeometryRead,
    /// Reposition a window to an explicit coordinate.
    WindowMove,
    /// Resize a window to explicit dimensions.
    WindowResize,
    /// Restore a maximized window to its normal tiled/floating frame.
    WindowUnmaximize,
    /// Minimize an active window to the taskbar/dock.
    WindowMinimize,
    /// Maximize a window to fill its current output.
    WindowMaximize,
    /// Place a window in real OS fullscreen, as distinct from tiling it maximized.
    WindowFullscreen,
    /// Read which window holds the current keyboard focus.
    WindowFocusRead,
    /// Request the window manager to transfer focus to a target window.
    WindowFocusRequest,
    /// Enumerate all virtual desktops/workspaces.
    WorkspaceEnumerate,
    /// Observe workspace switching and creation/destruction events.
    WorkspaceObserve,
    /// Switch the active workspace.
    WorkspaceActivate,
    /// Move a window from one workspace to another.
    WindowWorkspaceMove,
    /// Pin/unpin a window across all workspaces (omnipresent/sticky).
    WindowSticky,
    /// Enumerate connected video outputs/monitors.
    OutputEnumerate,
    /// Read dimensions and position coordinates of an output.
    OutputGeometryRead,
    /// Observe output hotplugging, disconnects, and resolution changes.
    OutputObserve,
    /// Register a global keyboard shortcut with conflict detection.
    GlobalHotkeyRegister,
    /// Unregister a previously registered global keyboard shortcut.
    GlobalHotkeyUnregister,
    /// Read window manager decoration mode (title bars, borders).
    DecorationRead,
    /// Configure or hide window manager decorations on a window.
    DecorationSet,
    /// Interactively select a window via user click/pointer.
    WindowPick,
    /// Inspect low-level properties, class names, and debugging metadata.
    WindowInspect,
    /// Keep a window of this process above the windows of other applications.
    WindowAbove,
    /// Give a window of this process an opaque background colour before its first paint.
    WindowBackground,
    /// Read the position of the pointer, in the coordinates the outputs use.
    PointerRead,
    /// Read the minimum and maximum size the platform reports for a window.
    WindowSizeLimitsRead,
}

/// The minimal operation set required for tiling eligibility (§3.2).
pub const TILING_REQUIRED: [BackendOperation; 9] = BackendOperation::TILING_REQUIRED;

/// Which platform's capability expectations a backend answers to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SupportProfile {
    Gnome,
    KdePlasma,
    Xfce,
    MacOs,
    Windows,
    /// The in-memory reference fake: no platform expectations.
    Reference,
}

impl SupportProfile {
    /// Operations the profile MUST declare.
    pub fn required(self) -> &'static [BackendOperation] {
        match self {
            Self::Reference => &[],
            _ => &TILING_REQUIRED,
        }
    }

    /// Operations the profile MUST NOT declare: macOS has no public Spaces API and
    /// Windows cannot enumerate virtual desktops (`BackendOperation::TILING_REQUIRED` docs).
    pub fn forbidden(self) -> &'static [BackendOperation] {
        match self {
            Self::MacOs => &[
                BackendOperation::WorkspaceEnumerate,
                BackendOperation::WorkspaceObserve,
                BackendOperation::WorkspaceActivate,
                BackendOperation::WindowWorkspaceMove,
            ],
            Self::Windows => &[BackendOperation::WorkspaceEnumerate],
            _ => &[],
        }
    }
}

// `OperationSet` keeps one bit per discriminant in a `u32`.
const _: () = assert!(<BackendOperation as strum::EnumCount>::COUNT <= u32::BITS as usize);

impl BackendOperation {
    /// Every operation defined in the target architecture (§3.2).
    pub const ALL: [Self; <Self as strum::EnumCount>::COUNT] = {
        let mut out = [Self::WindowEnumerate; <Self as strum::EnumCount>::COUNT];
        let mut index = 0;
        while index < out.len() {
            out[index] = <Self as strum::VariantArray>::VARIANTS[index];
            index += 1;
        }
        out
    };

    /// The minimal set required for tiling (§3.2).
    ///
    /// An adapter lacking any of these cannot perform automated window layout.
    /// Workspaces, focus requests, decorations, and pickers are explicitly
    /// optional: platforms lacking them (macOS has no public Spaces API, and
    /// Windows cannot enumerate virtual desktops) stay eligible for tiling.
    pub const TILING_REQUIRED: [Self; 9] = [
        Self::WindowEnumerate,
        Self::WindowObserve,
        Self::WindowGeometryRead,
        Self::WindowMove,
        Self::WindowResize,
        Self::WindowFocusRead,
        Self::OutputEnumerate,
        Self::OutputGeometryRead,
        Self::OutputObserve,
    ];

    /// Whether the operation is part of the minimal set required for tiling.
    #[must_use]
    pub fn is_required_for_tiling(self) -> bool {
        TILING_REQUIRED.contains(&self)
    }

    /// Whether the operation mutates window manager state.
    ///
    /// A mutating operation answers with an `OperationResult`: only an
    /// observed state is `Applied`. Exhaustive on purpose: a new operation must
    /// be classified here, or it would silently skip the confirmation deadline.
    #[must_use]
    pub const fn is_mutation(self) -> bool {
        match self {
            Self::WindowMove
            | Self::WindowResize
            | Self::WindowUnmaximize
            | Self::WindowMinimize
            | Self::WindowMaximize
            | Self::WindowFocusRequest
            | Self::WorkspaceActivate
            | Self::WindowWorkspaceMove
            | Self::WindowSticky
            | Self::GlobalHotkeyRegister
            | Self::GlobalHotkeyUnregister
            | Self::DecorationSet
            | Self::WindowAbove
            | Self::WindowBackground
            | Self::WindowFullscreen => true,
            Self::WindowEnumerate
            | Self::WindowObserve
            | Self::WindowGeometryRead
            | Self::WindowFocusRead
            | Self::WorkspaceEnumerate
            | Self::WorkspaceObserve
            | Self::OutputEnumerate
            | Self::OutputGeometryRead
            | Self::OutputObserve
            | Self::DecorationRead
            | Self::WindowPick
            | Self::WindowInspect
            | Self::PointerRead
            | Self::WindowSizeLimitsRead => false,
        }
    }

    /// Whether the session contract itself serves this operation: the window
    /// inventory, the window geometry and the window changes (§3.2).
    ///
    /// These three are declared through `SessionDriver::session_operations`,
    /// never inferred from the presence of a facet handle.
    #[must_use]
    pub const fn is_session_contract(self) -> bool {
        match self {
            Self::WindowEnumerate | Self::WindowObserve | Self::WindowGeometryRead => true,
            Self::WindowMove
            | Self::WindowResize
            | Self::WindowUnmaximize
            | Self::WindowMinimize
            | Self::WindowMaximize
            | Self::WindowFullscreen
            | Self::WindowFocusRead
            | Self::WindowFocusRequest
            | Self::WorkspaceEnumerate
            | Self::WorkspaceObserve
            | Self::WorkspaceActivate
            | Self::WindowWorkspaceMove
            | Self::WindowSticky
            | Self::OutputEnumerate
            | Self::OutputGeometryRead
            | Self::OutputObserve
            | Self::GlobalHotkeyRegister
            | Self::GlobalHotkeyUnregister
            | Self::DecorationRead
            | Self::DecorationSet
            | Self::WindowPick
            | Self::WindowInspect
            | Self::WindowAbove
            | Self::WindowBackground
            | Self::PointerRead
            | Self::WindowSizeLimitsRead => false,
        }
    }

    /// Stable canonical snake_case identifier (§3.2).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WindowEnumerate => "window_enumerate",
            Self::WindowObserve => "window_observe",
            Self::WindowGeometryRead => "window_geometry_read",
            Self::WindowMove => "window_move",
            Self::WindowResize => "window_resize",
            Self::WindowUnmaximize => "window_unmaximize",
            Self::WindowMinimize => "window_minimize",
            Self::WindowMaximize => "window_maximize",
            Self::WindowFullscreen => "window_fullscreen",
            Self::WindowFocusRead => "window_focus_read",
            Self::WindowFocusRequest => "window_focus_request",
            Self::WorkspaceEnumerate => "workspace_enumerate",
            Self::WorkspaceObserve => "workspace_observe",
            Self::WorkspaceActivate => "workspace_activate",
            Self::WindowWorkspaceMove => "window_workspace_move",
            Self::WindowSticky => "window_sticky",
            Self::OutputEnumerate => "output_enumerate",
            Self::OutputGeometryRead => "output_geometry_read",
            Self::OutputObserve => "output_observe",
            Self::GlobalHotkeyRegister => "global_hotkey_register",
            Self::GlobalHotkeyUnregister => "global_hotkey_unregister",
            Self::DecorationRead => "decoration_read",
            Self::DecorationSet => "decoration_set",
            Self::WindowPick => "window_pick",
            Self::WindowInspect => "window_inspect",
            Self::WindowAbove => "window_above",
            Self::WindowBackground => "window_background",
            Self::PointerRead => "pointer_read",
            Self::WindowSizeLimitsRead => "window_size_limits_read",
        }
    }

    const fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

impl fmt::Display for BackendOperation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Bitset storing supported [`BackendOperation`] flags without dynamic allocation.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct OperationSet(u32);

impl OperationSet {
    /// An empty set of operations.
    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    /// Set containing all operations.
    #[must_use]
    pub const fn all() -> Self {
        Self((1 << BackendOperation::ALL.len()) - 1)
    }

    /// Minimal operation set required for tiling.
    #[must_use]
    pub fn tiling_required() -> Self {
        Self::from_slice(&TILING_REQUIRED)
    }

    /// The operations a session serves when its adapter hands out exactly `facets`: the session
    /// contract's own operations plus every row of the facet table those facets name. The one
    /// derivation of an adapter's declared set, so the declaration cannot drift from the facets.
    #[must_use]
    pub const fn serving(facets: &[Facet]) -> Self {
        let mut set = Self::empty();
        let mut index = 0;
        while index < BackendOperation::ALL.len() {
            if BackendOperation::ALL[index].is_session_contract() {
                set = set.with(BackendOperation::ALL[index]);
            }
            index += 1;
        }
        let mut facet = 0;
        while facet < facets.len() {
            let operations = facets[facet].operations();
            let mut operation = 0;
            while operation < operations.len() {
                set = set.with(operations[operation]);
                operation += 1;
            }
            facet += 1;
        }
        set
    }

    /// The operations `driver` serves right now: its session operations plus the row of
    /// every facet it hands out. A facet the driver withholds serves nothing.
    pub fn served_by<D: SessionDriver + ?Sized>(driver: &D) -> Self {
        Facet::VARIANTS
            .iter()
            .filter(|facet| facet.present(driver))
            .flat_map(|facet| facet.operations())
            .fold(driver.session_operations(), |set, operation| {
                set.with(*operation)
            })
    }

    /// Builds a set from a slice of operations.
    #[must_use]
    pub const fn from_slice(operations: &[BackendOperation]) -> Self {
        let mut set = Self::empty();
        let mut index = 0;
        while index < operations.len() {
            set = set.with(operations[index]);
            index += 1;
        }
        set
    }

    /// The operations of `implemented` whose canonical name (`as_str`) the peer announced.
    #[must_use]
    pub fn announced<'a>(implemented: Self, names: impl IntoIterator<Item = &'a str>) -> Self {
        let names: Vec<&str> = names.into_iter().collect();
        implemented
            .iter()
            .filter(|op| names.contains(&op.as_str()))
            .fold(Self::empty(), Self::with)
    }

    /// Add an operation to the set.
    #[must_use]
    pub const fn with(self, op: BackendOperation) -> Self {
        Self(self.0 | op.bit())
    }

    /// Remove an operation from the set.
    #[must_use]
    pub const fn without(self, op: BackendOperation) -> Self {
        Self(self.0 & !op.bit())
    }

    /// Check if the operation is supported in this set.
    #[must_use]
    pub const fn contains(self, op: BackendOperation) -> bool {
        (self.0 & op.bit()) != 0
    }

    /// List operations required for tiling that are missing in this set.
    #[must_use]
    pub fn missing_tiling_requirements(self) -> Vec<BackendOperation> {
        TILING_REQUIRED
            .iter()
            .copied()
            .filter(|&op| !self.contains(op))
            .collect()
    }

    /// Total number of operations present in this set.
    #[must_use]
    pub const fn count(self) -> usize {
        self.0.count_ones() as usize
    }

    /// Whether the set holds no operation at all.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Operations present, in report order.
    pub fn iter(self) -> impl Iterator<Item = BackendOperation> {
        BackendOperation::ALL
            .into_iter()
            .filter(move |op| self.contains(*op))
    }
}
