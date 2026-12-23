// SPDX-License-Identifier: GPL-3.0-or-later
//! Window kinds and the managed verdict: which windows Tessera manages at all, before
//! any floating rule applies.

#[cfg(doc)]
use super::managed_verdict;
use crate::layout::WindowId;
use crate::observed::ParentRelation;

/// Why the tiler leaves a window alone, independent of any window-system
/// vocabulary (EWMH atoms, `WM_NORMAL_HINTS`,...).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnmanagedReason {
    /// The window's effective type is never tiled (dock, splash,...).
    NonTileableType,
    /// The window is modal.
    Modal,
    /// The window belongs to another window and is not modal.
    Transient,
    /// The window's size hints pin `min == max` on both axes.
    FixedSize,
}

/// The observed type of a window, before applying any policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowType {
    Normal,
    Dialog,
    Utility,
    Toolbar,
    Splash,
    Notification,
    PopupMenu,
    DropdownMenu,
    Menu,
    Tooltip,
    Dock,
    Desktop,
    Unknown,
}

impl WindowType {
    /// Whether this type can name a window selected by a click.
    pub const fn is_pickable(self) -> bool {
        !matches!(self, Self::Desktop | Self::Dock)
    }

    /// Classify a known window type for the shared window verdict.
    pub const fn kind(self) -> Option<WindowKind> {
        match self {
            Self::Normal => Some(WindowKind::Standard),
            Self::Dialog => Some(WindowKind::Dialog),
            Self::Utility => Some(WindowKind::Palette),
            Self::Unknown => None,
            _ => Some(WindowKind::SystemSurface),
        }
    }

    /// Whether a window of this type may be tiled. Dialogs, palettes, bars,
    /// splash screens, docks, desktops, menus, tooltips and notifications keep
    /// their own geometry; an unrecognised type counts as an ordinary window.
    pub const fn is_tileable(self) -> bool {
        matches!(self, Self::Normal | Self::Unknown)
    }

    /// The type that decides a window: the first recognised entry of `types`.
    /// A window without a recognised type is [`WindowType::Normal`].
    pub fn effective(types: &[WindowType]) -> WindowType {
        types
            .iter()
            .copied()
            .find(|window_type| *window_type != Self::Unknown)
            .unwrap_or(Self::Normal)
    }
}

/// The [`WindowKind`] of a window from the types it declares, for a window
/// system that lets a client list several types and mark a window transient.
///
/// A window of a non-tileable effective type, or one that belongs to the
/// system shell (`shell_component`), is a system surface; otherwise a
/// transient window is a dialog and the rest are standard windows.
pub fn window_kind_for_types(
    types: &[WindowType],
    transient: bool,
    shell_component: bool,
) -> WindowKind {
    if shell_component || !WindowType::effective(types).is_tileable() {
        WindowKind::SystemSurface
    } else if transient {
        WindowKind::Dialog
    } else {
        WindowKind::Standard
    }
}

/// Whether a listed window is a part of the desktop (a panel, a dock, the desktop itself, a menu, a
/// splash screen) and so no window of the session: nothing arranges, counts, saves or restores it.
///
/// `types` are the types the window declares. A panel plugin declares an ordinary one, so the
/// panel's own `class` decides for it.
pub fn is_desktop_part(types: &[WindowType], class: &str) -> bool {
    crate::shell::is_panel_plugin_window(Some(class))
        || WindowType::effective(types)
            .kind()
            .is_some_and(WindowKind::is_system_surface)
}

/// The parent relation of a window that declares `types`: a dialog or a palette belongs to another
/// window of its application also when the platform names no parent for it.
pub fn declared_parent(types: &[WindowType], parent: ParentRelation) -> ParentRelation {
    let child = WindowType::effective(types)
        .kind()
        .is_some_and(WindowKind::is_child);
    if child && !parent.is_transient() {
        ParentRelation::TransientWithoutIdentity
    } else {
        parent
    }
}

impl From<WindowKind> for WindowType {
    fn from(kind: WindowKind) -> Self {
        match kind {
            WindowKind::Standard => Self::Normal,
            WindowKind::Dialog => Self::Dialog,
            WindowKind::Palette => Self::Utility,
            WindowKind::SystemSurface => Self::Unknown,
        }
    }
}

/// The first recognized type decides whether a window has decorations.
pub fn never_decorated(types: impl IntoIterator<Item = WindowType>) -> bool {
    use WindowType::*;
    types
        .into_iter()
        .find_map(|kind| match kind {
            Desktop | Dock | Splash => Some(true),
            Toolbar | Menu | Dialog | Normal | Utility | Notification => Some(false),
            PopupMenu | DropdownMenu | Tooltip | Unknown => None,
        })
        .unwrap_or(false)
}

/// What a top-level window is, in no window system's vocabulary.
///
/// An adapter maps its own type vocabulary (EWMH window types, `AXSubrole`, ...)
/// to one of these; [`managed_verdict`] decides what the tiler does with it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowKind {
    /// An ordinary application window: the only kind that tiles.
    Standard,
    /// A dialog of an application window.
    Dialog,
    /// A palette or inspector of an application.
    Palette,
    /// A surface of the system itself: desktop, dock, splash.
    SystemSurface,
}

impl WindowKind {
    /// Whether the window belongs to another window of its application, which
    /// makes it transient.
    pub const fn is_child(self) -> bool {
        matches!(self, Self::Dialog | Self::Palette)
    }

    /// Whether the window is part of the system's own chrome.
    pub const fn is_system_surface(self) -> bool {
        matches!(self, Self::SystemSurface)
    }
}

/// Whether the tiler manages a window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowVerdict {
    /// The window takes part in tiling.
    Managed,
    /// The window is left alone, for this reason.
    Unmanaged(UnmanagedReason),
}

impl WindowVerdict {
    pub const fn is_managed(self) -> bool {
        matches!(self, Self::Managed)
    }

    /// The reason the window is unmanaged; `None` when it is managed.
    pub const fn unmanaged_reason(self) -> Option<UnmanagedReason> {
        match self {
            Self::Managed => None,
            Self::Unmanaged(reason) => Some(reason),
        }
    }

    /// Whether the session must keep the window in its observed inventory for pointer-focus
    /// detection: every managed window, and a modal one too (it is unmanaged, yet it holds the
    /// input, so the focus guard has to see it). Other unmanaged windows are neither.
    pub const fn is_focus_candidate(self) -> bool {
        matches!(
            self,
            Self::Managed | Self::Unmanaged(UnmanagedReason::Modal)
        )
    }
}

/// What an adapter read of one window, in the core's vocabulary.
///
/// The traits name no window system: an adapter maps its own facts (`AXModal`,
/// `WM_NORMAL_HINTS`, ...) to these, and the core decides what they mean.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WindowTraits {
    /// The window is modal: it holds the input of its application.
    pub modal: bool,
    /// The window's size hints pin `min == max` on both axes.
    pub fixed_size: bool,
    /// The window is off screen: minimized, or its application hidden. It is not on this
    /// desktop, so nothing tiles it.
    pub off_screen: bool,
}

/// The verdict of one window: whether the tiler manages it, and whether it floats.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ManagedVerdict {
    /// Whether the tiler manages the window, and why not when it does not.
    pub window: WindowVerdict,
    /// Whether the window floats: nothing tiles it, whatever the rules say.
    pub floating: bool,
}

impl ManagedVerdict {
    /// Whether the tiler manages the window.
    pub const fn is_managed(self) -> bool {
        self.window.is_managed()
    }

    /// The reason the window is unmanaged; `None` when it is managed.
    pub const fn unmanaged_reason(self) -> Option<UnmanagedReason> {
        self.window.unmanaged_reason()
    }
}

/// A top-level window a pick click could name, as raw platform facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PickCandidate {
    pub process_id: u32,
    /// Whether the window accepts input; a disabled window is skipped by a plain hit test.
    pub enabled: bool,
}

/// Whether a pick click may name `hit`. A click on Tessera names no window: `hit` is refused
/// when it belongs to `own_pid`, and so is a `hit` that sits behind a window of `own_pid`
/// that the hit test skipped (`covering`, the stacked window above `hit`, when the
/// platform reports one). Managed-window eligibility is judged afterwards by [`managed_verdict`].
pub const fn pick_candidate_eligible(
    own_pid: u32,
    hit: PickCandidate,
    covering: Option<PickCandidate>,
) -> bool {
    if hit.process_id == own_pid {
        return false;
    }
    match covering {
        Some(top) => top.process_id != own_pid,
        None => true,
    }
}

/// The kind a window is judged by. An off-screen dialog is judged as a standard window.
pub const fn effective_window_kind(kind: WindowKind, off_screen: bool) -> WindowKind {
    match (kind, off_screen) {
        (WindowKind::Dialog, true) => WindowKind::Standard,
        _ => kind,
    }
}

/// The window a window that does not tile belongs to, for a system that gives a top-level window
/// no parent link: the first other standard window of the same `owner` among `windows`
/// (`(id, owner, kind)` each), or `window` itself when its owner has none. A window with an
/// unknown (`None`) owner has no parent: unknown owners are not the same owner.
pub fn transient_parent<O: PartialEq>(
    window: WindowId,
    owner: Option<O>,
    windows: impl IntoIterator<Item = (WindowId, Option<O>, WindowKind)>,
) -> WindowId {
    let Some(owner) = owner else { return window };
    windows
        .into_iter()
        .find(|(id, other_owner, kind)| {
            *id != window && other_owner.as_ref() == Some(&owner) && *kind == WindowKind::Standard
        })
        .map_or(window, |(id, _, _)| id)
}

/// Whether the tracker follows a top-level window, from what a read of its kind answered.
///
/// Tells a window that settled as not followed apart from a read that failed: a busy
/// application can fail one read and answer the next.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppWindowVerdict {
    /// A window the tiler judges: it has a kind.
    AppWindow,
    /// A settled answer that names no kind the tiler handles (sheets, drawers, ...).
    NotAppWindow,
    /// The kind could not be read.
    Unreadable,
}

/// The verdict for a window from the read of its kind: `Ok(None)` is an answer that maps to no
/// [`WindowKind`].
pub fn is_app_window<E>(kind: Result<Option<WindowKind>, E>) -> AppWindowVerdict {
    match kind {
        Ok(Some(_)) => AppWindowVerdict::AppWindow,
        Ok(None) => AppWindowVerdict::NotAppWindow,
        Err(_) => AppWindowVerdict::Unreadable,
    }
}
