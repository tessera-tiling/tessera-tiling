// SPDX-License-Identifier: GPL-3.0-or-later
//! The values the Accessibility client reports: attributes, window kinds and states, window and display snapshots, notifications.

use super::*;
use tessera_core::observed::{Observed, Unobserved};

/// Core Accessibility attributes inspected or mutated by Tessera.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AxAttribute {
    /// Window top-left position (`kAXPositionAttribute`).
    Position,
    /// Window dimensions (`kAXSizeAttribute`).
    Size,
    /// Main window designation (`kAXMainAttribute`).
    Main,
    /// Focused element / window (`kAXFocusedAttribute`).
    Focused,
    /// Minimized window state (`kAXMinimizedAttribute`).
    Minimized,
    /// Native fullscreen state (`AXFullScreen`): the window owns a dedicated
    /// fullscreen Space on the display showing the window.
    Fullscreen,
    /// Role descriptor (`kAXRoleAttribute`).
    Role,
    /// Subrole descriptor (`kAXSubroleAttribute`).
    Subrole,
    /// Window title (`kAXTitleAttribute`).
    Title,
    /// An attribute without a supported mutator on the target window/app.
    Custom(&'static str),
}

impl AxAttribute {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Position => "AXPosition",
            Self::Size => "AXSize",
            Self::Main => "AXMain",
            Self::Focused => "AXFocused",
            Self::Minimized => "AXMinimized",
            Self::Fullscreen => "AXFullScreen",
            Self::Role => "AXRole",
            Self::Subrole => "AXSubrole",
            Self::Title => "AXTitle",
            Self::Custom(name) => name,
        }
    }
}

/// What a window is, from its raw Accessibility role, subrole, and identifier.
///
/// AX facts are translated to core kinds; the core decides which kinds float.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AxWindowKind {
    #[default]
    Standard,
    /// `AXDialog`.
    Dialog,
    /// `AXFloatingWindow`: palettes and inspectors.
    Floating,
}

impl AxWindowKind {
    /// `None` for a subrole Tessera does not manage.
    #[must_use]
    pub fn from_subrole(subrole: &str) -> Option<Self> {
        Some(match subrole {
            "AXStandardWindow" => Self::Standard,
            "AXSheet" | "AXDrawer" | "AXAttached" => Self::Dialog,
            "AXDialog" => Self::Dialog,
            "AXFloatingWindow" => Self::Floating,
            _ => return None,
        })
    }

    /// The kind of a window from raw Accessibility attributes.
    #[must_use]
    pub fn from_ax(
        role: Option<&str>,
        subrole: Option<&str>,
        identifier: Option<&str>,
    ) -> Option<Self> {
        if matches!(role, Some("AXSheet" | "AXDrawer" | "AXAttached")) {
            return Some(Self::Dialog);
        }
        match (Self::from_subrole(subrole?)?, identifier) {
            (Self::Standard, Some("open-panel" | "save-panel")) => Some(Self::Dialog),
            (kind, _) => Some(kind),
        }
    }

    /// The kind the tiling policy judges this window by.
    #[must_use]
    pub const fn window_kind(self) -> tessera_core::rules::WindowKind {
        use tessera_core::rules::WindowKind;
        match self {
            Self::Standard => WindowKind::Standard,
            Self::Dialog => WindowKind::Dialog,
            Self::Floating => WindowKind::Palette,
        }
    }

    /// The kind the tiling policy judges this window by, given whether it is off screen
    /// (minimized, or its app hidden).
    ///
    /// macOS AX reports `AXDialog` as the subrole of a minimized window and of every window
    /// of a hidden app; treat an off-screen `Dialog` as `Standard`; the core's effective
    /// kind decides the rest. A subrole outside the table is no kind: the core judges it not an
    /// app window.
    #[must_use]
    pub const fn judged_kind(self, off_screen: bool) -> tessera_core::rules::WindowKind {
        match self {
            Self::Dialog if off_screen => tessera_core::rules::WindowKind::Standard,
            _ => tessera_core::rules::effective_window_kind(self.window_kind(), off_screen),
        }
    }

    /// The core's verdict on a window of this kind.
    ///
    /// The adapter maps the AX vocabulary to the core's kind and to the traits it read; the
    /// core decides what they mean.
    #[must_use]
    pub const fn verdict(
        self,
        traits: tessera_core::rules::WindowTraits,
    ) -> tessera_core::rules::ManagedVerdict {
        tessera_core::rules::managed_verdict(self.judged_kind(traits.off_screen), traits)
    }
}

/// The state flags a notification re-reads: what `WindowState` is built from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AxWindowState {
    /// Minimized, or its app is hidden.
    pub minimized: bool,
    pub fullscreen: bool,
    pub modal: bool,
    pub fixed_size: bool,
    /// On another Space: only a replayed scan entry is; a direct re-read never is.
    pub off_space: bool,
}

/// The one construction of a window's `WindowState`, for the snapshot and the notifications.
/// AX has no public zoom state and no public read of "on every Space".
impl From<AxWindowState> for tessera_backend::WindowState {
    fn from(state: AxWindowState) -> Self {
        Self::observed(tessera_backend::WindowFacts {
            iconic: Observed::Known(state.minimized),
            fullscreen: Observed::Known(state.fullscreen),
            maximized: Observed::Unknown(Unobserved::Unsupported),
            modal: Observed::Known(state.modal),
            sticky: Observed::Unknown(Unobserved::Unsupported),
            off_space: Observed::Known(state.off_space),
            fixed_size: Observed::Known(state.fixed_size),
        })
    }
}

impl From<&AxWindowSnapshot> for AxWindowState {
    fn from(window: &AxWindowSnapshot) -> Self {
        Self {
            minimized: window.minimized,
            fullscreen: window.fullscreen,
            modal: window.modal,
            fixed_size: !window.resizable,
            off_space: window.off_space,
        }
    }
}

/// Raw window snapshot obtained through macOS Accessibility.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AxWindowSnapshot {
    pub window_id: WindowId,
    pub pid: Option<u32>,
    /// Bundle identifier; the executable name when the app has none (`pid:<n>` changes at every launch).
    pub app_id: String,
    /// Executable name (`Calculator`), what a user reads as the app's name in a process list.
    pub executable: String,
    /// Localized app name (`Calculadora`), as the Dock shows it.
    pub app_name: String,
    pub title: String,
    pub frame: Rect,
    /// The one active window: the focused window of the frontmost app. It follows
    /// `NSWorkspace`, which moves only once the main run loop turns after an activation.
    pub focused: bool,
    /// `AXFocused` of the window: per app, so also true for a background app's key window,
    /// and true right after `set_focused`, before `NSWorkspace` reports the app frontmost. The
    /// pointer warp and the focus re-read use it together with [`AxClient::app_frontmost`];
    /// `focused` is the inventory's.
    pub focused_in_app: bool,
    /// `AXMinimized`, or the owning app is hidden (`AXHidden`).
    pub minimized: bool,
    /// The window lives but is on another Space: a scan whose app answered did not list it, so
    /// its last state is replayed. A direct read never sets it. Not folded into `minimized`.
    pub off_space: bool,
    /// `AXFullScreen`: the window owns a native-fullscreen Space.
    pub fullscreen: bool,
    pub kind: AxWindowKind,
    pub modal: bool,
    pub resizable: bool,
    pub movable: bool,
    pub settable_attributes: HashSet<AxAttribute>,
}

impl AxWindowSnapshot {
    /// The traits the core judges this window by: one source for the inventory and inspection.
    #[must_use]
    pub const fn traits(&self) -> tessera_core::rules::WindowTraits {
        tessera_core::rules::WindowTraits {
            modal: self.modal,
            fixed_size: !self.resizable,
            off_screen: self.minimized,
        }
    }
}

/// Display geometry captured via CoreGraphics/NSScreen.
#[derive(Clone, Debug, PartialEq)]
pub struct AxDisplaySnapshot {
    pub output_id: OutputId,
    /// `NSScreen.localizedName`; presentation only. The stable identity is `uuid`.
    pub name: String,
    pub full_area: Rect,
    /// Usable area (no menu bar, notch or Dock): `NSScreen.visibleFrame`. `Err` when it could
    /// not be read (`NSScreen` is main-thread only, or has not caught up with a display
    /// reconfiguration yet): the full frame is never substituted.
    pub work_area: Result<Rect, DisplayReadError>,
    pub primary: bool,
    /// Exact rational scale factor of this display (`NSScreen.backingScaleFactor`, 1 on 1×, 2 on Retina).
    /// `Err` when it could not be read or is malformed; it is never substituted with 1×.
    pub scale: Result<tessera_core::geometry::RationalScale, DisplayReadError>,
    /// `CGDisplayIsBuiltin`: the display built into the machine.
    pub builtin: bool,
    /// `CGDisplayRotation`; `Err` when it is not an orthogonal angle.
    pub rotation: Result<Rotation, DisplayReadError>,
    /// `CGDisplayCreateUUIDFromDisplayID`: unlike `CGDirectDisplayID`, kept across reboots and
    /// reconnections. `None` when the system gives none.
    pub uuid: Option<String>,
    /// `CGDisplayVendorNumber`, `CGDisplayModelNumber` and `CGDisplaySerialNumber`.
    pub edid_numbers: tessera_backend::Redacted<[u32; 3]>,
    /// `CGDisplayScreenSize` in whole millimetres; `(0, 0)` when the display reports none.
    pub size_mm: (u32, u32),
}

/// A change the platform announced, already resolved to Tessera identities.
///
/// Produced by `AXObserver` (window notifications), `NSWorkspace` (launch and
/// terminate are folded into created/destroyed windows) and the CoreGraphics
/// display reconfiguration callback.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AxNotification {
    /// `kAXWindowCreatedNotification`.
    WindowCreated(WindowId),
    /// `kAXUIElementDestroyedNotification`, or the owning app terminated.
    WindowDestroyed(WindowId),
    /// `kAXMovedNotification` with the re-read frame.
    WindowMoved(WindowId, Rect),
    /// `kAXResizedNotification` with the re-read frame.
    WindowResized(WindowId, Rect),
    /// `kAXFocusedWindowChangedNotification`; `None` when no managed window has focus.
    FocusedWindowChanged(Option<WindowId>),
    /// `CGDisplayRegisterReconfigurationCallback` fired.
    DisplaysReconfigured,
    /// `kAXWindowMiniaturized`/`Deminiaturized`, or the app hid or unhid, with the re-read flags.
    WindowStateChanged(WindowId, AxWindowState),
    /// `kAXTitleChangedNotification`: window rules may now match differently.
    WindowMetadataChanged(WindowId),
    /// An application started or ended, or the observer attached to one: a window it opened
    /// before the observer attached sent no notification, so the inventory must be read.
    ApplicationsChanged,
    /// `NSWorkspaceActiveSpaceDidChangeNotification`: the visible windows changed.
    SpaceChanged,
    /// `NSWorkspaceDidWake` or `ScreensDidWake`: displays and windows may have changed.
    Awake,
    /// The login session left (`false`) or came back to (`true`) the foreground, as a fast
    /// user switch does; an inactive session gets no Accessibility access.
    SessionActive(bool),
    /// The left mouse button went down; `None` when the pointer could not be read.
    /// `NSEvent` global monitor (no TCC grant).
    LeftButtonDown(Option<(i32, i32)>),
    /// Observer hit for the nth direct left press in this observation, starting at one.
    PressTarget(u64, WindowId),
    /// The left mouse button was released: wakes the loop so the end of a drag is seen at once,
    /// not on the next heartbeat (releasing a button posts no Accessibility notification).
    LeftButtonUp,
}

impl AxNotification {
    /// Whether this reports the mouse button only: no window and no display changed.
    pub(crate) const fn is_button(self) -> bool {
        matches!(
            self,
            Self::LeftButtonDown(_) | Self::PressTarget(..) | Self::LeftButtonUp
        )
    }
}

/// One on-screen window as the window server lists it, owner and frame only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScreenWindow {
    pub pid: u32,
    pub frame: Rect,
}
