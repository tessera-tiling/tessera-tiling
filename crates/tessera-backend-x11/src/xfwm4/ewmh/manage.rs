// SPDX-License-Identifier: GPL-3.0-or-later
//! Which windows Tessera manages, and the desktop each one is on.

use super::*;

/// Reconciles a client's desktop property with Xfwm4's global active desktop.
/// Missing properties and the EWMH all-desktops marker both resolve to the
/// active desktop for the purpose of a single-moment snapshot.
pub const fn resolve_window_desktop(desktop: Option<u32>, active: u32) -> u32 {
    match desktop {
        Some(ALL_DESKTOPS) | None => active,
        Some(index) => index,
    }
}

/// The workspaces a client is on, from its `_NET_WM_DESKTOP` and whether it is on every
/// desktop (the all-desktops marker or a sticky state), resolved as
/// [`resolve_window_desktop`] does.
pub fn window_membership(
    desktop: Option<u32>,
    all_desktops: bool,
    active: u32,
) -> tessera_core::observed::WindowMembership {
    use tessera_core::observed::{Observed, WindowMembership};
    let listed = [tessera_core::WorkspaceId::new(resolve_window_desktop(
        desktop, active,
    ))];
    WindowMembership::from_native(Observed::Known(&listed), Observed::Known(all_desktops))
}

/// EWMH `_NET_WM_DESKTOP` value meaning "on all desktops" (sticky).
pub const ALL_DESKTOPS: u32 = 0xFFFF_FFFF;

/// Whether a `_NET_WM_DESKTOP` value is the all-desktops (sticky) marker.
pub const fn is_all_desktops(desktop: Option<u32>) -> bool {
    matches!(desktop, Some(ALL_DESKTOPS))
}

/// Why a window is left alone by the tiler.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IgnoreReason {
    /// The effective `_NET_WM_WINDOW_TYPE` is never tiled (dialog, utility,
    /// splash, dock,...).
    WindowType(WindowType),
    /// `WM_NORMAL_HINTS` pins `min == max` on both axes.
    FixedSize,
    /// `_NET_WM_STATE_MODAL`.
    Modal,
    /// A non-modal transient window.
    Transient,
}

/// Outcome of the manageable-window rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Manageability {
    Manageable,
    Ignored(IgnoreReason),
}

/// Reduces this backend's window facts to the core evaluator's inputs and
/// returns its verdict. The one place the X11 vocabulary meets
/// [`managed_verdict`]: the session ([`classify_manageable`]) and the debug
/// inspection both go through here.
///
/// `transient` is `WM_TRANSIENT_FOR` (not part of [`WindowState`]); the core
/// returns [`UnmanagedReason::Transient`] unless the window is also modal.
/// `shell_component` marks clients of the desktop shell itself (XFCE panel
/// plugin windows), which are
/// `NORMAL`-typed yet never user windows, so they count as a non-tileable type.
pub fn unmanaged_reason_for(
    types: &[WindowType],
    state: &WindowState,
    transient: bool,
    shell_component: bool,
) -> Option<UnmanagedReason> {
    managed_verdict(
        window_kind_for_types(types, transient, shell_component),
        WindowTraits {
            modal: state.modal.is_known_true(),
            fixed_size: state.fixed_size.is_known_true(),
            off_screen: false,
        },
    )
    .unmanaged_reason()
}

/// Pure manageable-window policy over already-decoded inputs.
///
/// Maps the core evaluator's verdict ([`managed_verdict`]) onto this
/// backend's vocabulary; it adds no policy of its own. `Manageable` means
/// "managed" (participates in tiling); use [`Manageability::is_focus_candidate`]
/// for the separate "seen by the pointer-focus guard" question.
///
/// Fixed-size detection is `state.fixed_size`, produced by
/// [`parse_normal_hints_fixed_size`] (neither axis can grow).
pub fn classify_manageable(types: &[WindowType], state: &WindowState) -> Manageability {
    let window_type = WindowType::effective(types);
    match unmanaged_reason_for(types, state, false, false) {
        None => Manageability::Manageable,
        Some(UnmanagedReason::NonTileableType) => {
            Manageability::Ignored(IgnoreReason::WindowType(window_type))
        }
        Some(UnmanagedReason::Modal) => Manageability::Ignored(IgnoreReason::Modal),
        Some(UnmanagedReason::Transient) => Manageability::Ignored(IgnoreReason::Transient),
        Some(UnmanagedReason::FixedSize) => Manageability::Ignored(IgnoreReason::FixedSize),
    }
}

impl Manageability {
    /// Whether the pointer-focus guard must see the window; the core decides
    /// ([`WindowVerdict::is_focus_candidate`]).
    pub const fn is_focus_candidate(self) -> bool {
        match self {
            Self::Manageable => WindowVerdict::Managed,
            Self::Ignored(IgnoreReason::WindowType(_)) => {
                WindowVerdict::Unmanaged(UnmanagedReason::NonTileableType)
            }
            Self::Ignored(IgnoreReason::Modal) => WindowVerdict::Unmanaged(UnmanagedReason::Modal),
            Self::Ignored(IgnoreReason::Transient) => {
                WindowVerdict::Unmanaged(UnmanagedReason::Transient)
            }
            Self::Ignored(IgnoreReason::FixedSize) => {
                WindowVerdict::Unmanaged(UnmanagedReason::FixedSize)
            }
        }
        .is_focus_candidate()
    }
}
