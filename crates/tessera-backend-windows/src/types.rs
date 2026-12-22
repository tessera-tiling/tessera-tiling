// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol-neutral types, Win32 error codes, and Desktop GUID newtypes.

use std::fmt;

use tessera_backend::OutputId;
use tessera_backend::facets::{MaximumClientSize, MinimumClientSize, WindowType};
use tessera_core::geometry::{CoordinateError, CoordinateSpace, Edges, Point, Rect};
use tessera_core::geometry_policy::MonitorSpace;
use tessera_core::layout::WindowId;
use tessera_core::observed::Observed;
/// Win32 `ERROR_ACCESS_DENIED` error code (5).
///
/// On Windows, User Interface Privilege Isolation (UIPI) returns this error
/// when a lower-integrity process attempts to manipulate an elevated window.
pub const ERROR_ACCESS_DENIED: u32 = 5;

/// Win32 `ERROR_HOTKEY_ALREADY_REGISTERED` (1409): another application owns the chord.
pub const ERROR_HOTKEY_ALREADY_REGISTERED: u32 = 1409;

/// `WS_OVERLAPPEDWINDOW`: the decorated style a managed window normally has.
pub const OVERLAPPED_STYLE: u32 = 0x00CF_0000;
/// `WS_POPUP | WS_VISIBLE`: the borderless style the real fullscreen mode uses.
pub const BORDERLESS_STYLE: u32 = 0x9400_0000;

/// How a window is shown, as `IsIconic`/`IsZoomed` report it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShowState {
    Normal,
    Minimized,
    Maximized,
}

/// A change the system reported since the last drain (`SetWinEventHook`, `WM_HOTKEY`,
/// `WM_DISPLAYCHANGE`). Carries identities only: the session rereads what it needs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WinEvent {
    /// `EVENT_OBJECT_SHOW` on a top-level window.
    Created(Hwnd),
    /// `EVENT_OBJECT_DESTROY` or `EVENT_OBJECT_HIDE` on a top-level window.
    Destroyed(Hwnd),
    /// `EVENT_SYSTEM_FOREGROUND`; `None` when the foreground window is not a top-level window.
    Foreground(Option<Hwnd>),
    /// `EVENT_OBJECT_LOCATIONCHANGE`.
    Moved(Hwnd),
    /// `EVENT_SYSTEM_MOVESIZESTART`: the user's pointer took the window (move or resize loop).
    DragStarted(Hwnd),
    /// `EVENT_SYSTEM_MOVESIZEEND`: the pointer let the window go.
    DragEnded(Hwnd),
    /// `EVENT_SYSTEM_MINIMIZESTART`/`END`.
    StateChanged(Hwnd),
    /// `EVENT_OBJECT_CLOAKED`: the shell hid the window without destroying it (another virtual
    /// desktop, a UWP frame not yet shown).
    Cloaked(Hwnd),
    /// `EVENT_OBJECT_UNCLOAKED`: the shell showed the window again.
    Uncloaked(Hwnd),
    /// `EVENT_OBJECT_NAMECHANGE` on a window Tessera lists: its title changed.
    Renamed(Hwnd),
    /// `WM_DISPLAYCHANGE`, `WM_DPICHANGED`, or `WM_SETTINGCHANGE` with `SPI_SETWORKAREA`.
    DisplayChanged,
    /// `WM_HOTKEY` for the id given to `register_hotkey`.
    Hotkey(i32),
    /// The pick by click ended (`Win32Client::begin_pick`): the top-level window under the click,
    /// or `None` when it ended without one (Escape, another button, `cancel_pick`). Exactly one
    /// per `begin_pick` that returned `Ok`, never coalesced or dropped by the sink.
    PickEnded(Option<Hwnd>),
    /// The shell announced `TaskbarCreated`: explorer restarted, and what the session knew of
    /// the shell (cloaks, virtual desktops, the taskbar's work area) is stale.
    ShellRestarted,
    /// The hook thread dropped events (queue full) or stopped.
    Lost,
}

/// Raw Win32 HWND wrapper.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Hwnd(u64);

impl Hwnd {
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    #[must_use]
    pub const fn to_window_id(self) -> WindowId {
        WindowId::new(self.0)
    }

    #[must_use]
    pub fn from_window_id(id: WindowId) -> Self {
        Self(id.raw())
    }
}

impl fmt::Display for Hwnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HWND({:#010x})", self.0)
    }
}

/// 128-bit GUID for Windows 10/11 Virtual Desktops (`IVirtualDesktopManager`).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct DesktopGuid(pub [u8; 16]);

impl DesktopGuid {
    #[must_use]
    pub const fn new(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// Reads the text that [`Display`](fmt::Display) writes.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let hex = text.replace('-', "");
        if text.len() != 36 || hex.len() != 32 || !hex.is_ascii() {
            return None;
        }
        let mut b = [0; 16];
        for (byte, at) in b.iter_mut().zip((0..32).step_by(2)) {
            *byte = u8::from_str_radix(&hex[at..at + 2], 16).ok()?;
        }
        // The first three groups are written as little-endian numbers.
        b[..4].reverse();
        b[4..6].reverse();
        b[6..8].reverse();
        Some(Self(b))
    }
}

impl fmt::Display for DesktopGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let b = &self.0;
        write!(
            f,
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            b[3],
            b[2],
            b[1],
            b[0],
            b[5],
            b[4],
            b[7],
            b[6],
            b[8],
            b[9],
            b[10],
            b[11],
            b[12],
            b[13],
            b[14],
            b[15]
        )
    }
}

/// Raw Win32 RECT (left, top, right, bottom).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RawRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RawRect {
    #[must_use]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    #[must_use]
    pub fn to_rect(self) -> Option<Rect> {
        Edges::from(self).to_rect()
    }
}

impl From<RawRect> for Edges {
    fn from(raw: RawRect) -> Self {
        Self::new(raw.left, raw.top, raw.right, raw.bottom)
    }
}

impl From<Edges> for RawRect {
    fn from(edges: Edges) -> Self {
        Self::new(edges.left, edges.top, edges.right, edges.bottom)
    }
}

/// Win32 Window observation record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Win32WindowRecord {
    pub hwnd: Hwnd,
    pub title: String,
    pub class_name: String,
    pub process_id: u32,
    pub is_visible: bool,
    pub is_minimized: bool,
    pub is_maximized: bool,
    pub window_rect: RawRect,
    pub extended_frame_bounds: RawRect,
    /// `Known(None)`: pinned to every desktop, or not placed yet; `Unknown`: the read failed.
    pub desktop_id: Observed<Option<DesktopGuid>>,
    pub monitor_id: u64,
}

/// Native window metadata read from User32.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Win32WindowMetadata {
    pub transient_for: Option<Hwnd>,
    pub window_type: Option<WindowType>,
    pub accepts_input: Option<bool>,
    pub minimum_size: Option<MinimumClientSize>,
    pub maximum_size: Option<MaximumClientSize>,
}

/// The client-area maximum a window declared through `ptMaxTrackSize`.
///
/// `track` is the answer of `WM_GETMINMAXINFO`, `frame` the width and height
/// the non-client area adds, and `system_default` the largest track size the
/// system gives a window that sets none (`SM_CXMAXTRACK`, `SM_CYMAXTRACK`).
/// An axis at or above the default, or zero, declares no maximum (`0`); a window
/// with no limited axis declares nothing.
#[must_use]
pub fn declared_maximum(
    track: (i32, i32),
    frame: (i64, i64),
    system_default: (i32, i32),
) -> Option<MaximumClientSize> {
    let axis = |track: i32, frame: i64, default: i32| {
        if track <= 0 || track >= default {
            return 0;
        }
        u32::try_from(i64::from(track) - frame).unwrap_or(0)
    };
    let width = axis(track.0, frame.0, system_default.0);
    let height = axis(track.1, frame.1, system_default.1);
    (width != 0 || height != 0).then_some(MaximumClientSize { width, height })
}

#[cfg(test)]
mod declared_maximum_tests {
    use super::declared_maximum;
    use tessera_backend::facets::MaximumClientSize;

    #[test]
    fn a_limited_width_is_declared_in_client_pixels_and_the_default_height_is_not() {
        assert_eq!(
            declared_maximum((541, 1700), (16, 39), (1936, 1056)),
            Some(MaximumClientSize {
                width: 525,
                height: 0
            })
        );
    }

    #[test]
    fn the_system_default_and_zero_declare_nothing() {
        assert_eq!(declared_maximum((1936, 1056), (16, 39), (1936, 1056)), None);
        assert_eq!(declared_maximum((0, 0), (16, 39), (1936, 1056)), None);
    }
}

/// Win32 Monitor observation record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorInfoRecord {
    pub monitor_id: u64,
    /// The GDI device name (`\\.\DISPLAY1`): the stable key of the monitor.
    pub name: String,
    /// The name the display reports (`DELL U2720Q`), when Windows knows one.
    pub friendly_name: Option<String>,
    pub monitor_rect: RawRect,
    pub work_area: RawRect,
    pub is_primary: bool,
    pub dpi_x: u32,
    pub dpi_y: u32,
    /// Width and height in millimetres from `DisplayMonitor.PhysicalSizeInInches`; `None` when
    /// Windows reports no size for the monitor.
    pub size_mm: Option<(u32, u32)>,
}

impl MonitorInfoRecord {
    /// Computes the exact rational scale `dpi/96` for this monitor.
    ///
    /// # Errors
    /// Returns `BackendError::Malformed` when horizontal and vertical DPI differ (anisotropic DPI
    /// is rejected, never averaged), or when either DPI is zero.
    pub fn scale(
        &self,
    ) -> Result<tessera_core::geometry::RationalScale, tessera_backend::BackendError> {
        tessera_core::geometry::RationalScale::from_dpi(self.dpi_x, self.dpi_y)
            .map_err(|e| tessera_backend::BackendError::malformed("dpi", e.to_string()))
    }
}

/// One monitor placed on the shared logical desktop by [`DesktopLayout`].
///
/// The conversions are `tessera_core::geometry_policy::MonitorSpace`'s; this type only carries the
/// raw Win32 facts in and out.
#[derive(Clone, Debug)]
pub struct PlacedMonitor {
    /// Stable identity from [`disambiguate_monitor_keys`].
    pub output: OutputId,
    pub monitor: MonitorInfoRecord,
    space: MonitorSpace,
}

fn malformed(what: &'static str, e: CoordinateError) -> tessera_backend::BackendError {
    tessera_backend::BackendError::malformed(what, format!("{e:?}"))
}

impl PlacedMonitor {
    /// The whole monitor frame, in logical units.
    ///
    /// # Errors
    /// Returns `BackendError::Malformed` when the physical frame cannot be converted.
    pub fn logical_frame(&self) -> Result<Rect, tessera_backend::BackendError> {
        self.space.logical_frame().map_err(|e| malformed("rect", e))
    }

    /// Converts a physical rectangle lying on this monitor into the shared logical desktop.
    ///
    /// # Errors
    /// Returns `BackendError::Malformed` when the rectangle is empty or does not convert.
    pub fn logical_rect(&self, raw: RawRect) -> Result<Rect, tessera_backend::BackendError> {
        let physical = raw.to_rect().ok_or_else(|| {
            tessera_backend::BackendError::malformed("rect", "empty physical rect")
        })?;
        self.space
            .logical_rect(physical)
            .map_err(|e| malformed("rect", e))
    }

    /// Whether the physical pixel `point` is on this monitor.
    #[must_use]
    pub fn holds(&self, point: Point) -> bool {
        self.monitor
            .monitor_rect
            .to_rect()
            .is_some_and(|frame| frame.contains_point(point))
    }

    /// Converts a physical pixel on this monitor into the shared logical desktop: the logical
    /// unit that holds it, so the result never leaves [`Self::logical_frame`].
    ///
    /// # Errors
    /// Returns `BackendError::Malformed` when the frame or the DPI does not convert.
    pub fn logical_point(&self, point: Point) -> Result<Point, tessera_backend::BackendError> {
        self.space
            .logical_point(point)
            .map_err(|e| malformed("point", e))
    }

    /// Converts a logical rectangle of the shared desktop into physical pixels of this monitor.
    ///
    /// # Errors
    /// Returns `BackendError::Malformed` when the rectangle does not convert.
    pub fn physical_rect(&self, logical: Rect) -> Result<RawRect, tessera_backend::BackendError> {
        self.space
            .physical_rect(logical)
            .map(|rect| RawRect::from(Edges::from(rect)))
            .map_err(|e| malformed("rect", e))
    }
}

/// All monitors on one logical desktop, each with an origin derived from physical adjacency.
///
/// Rule (contract §3.5):
/// - The primary monitor's origin is logical `(0, 0)`.
/// - A monitor that shares a physical edge with an already placed monitor is placed so the shared
///   edge is at the same logical position on both sides: no overlap and no gap. The offset along
///   the edge uses the placed-to-new monitor's own DPI and is quantized once, so nothing drifts.
/// - A monitor that touches no placed monitor is rejected: a gap has no defined logical origin.
/// - Monitors are visited in `(top, left, handle)` order, so enumeration order does not matter.
#[derive(Clone, Debug)]
pub struct DesktopLayout {
    placed: Vec<PlacedMonitor>,
}

impl DesktopLayout {
    /// Places `monitors` on one logical desktop.
    ///
    /// # Errors
    /// Returns `BackendError::Malformed` for an unsupported DPI or a coordinate overflow.
    pub fn new(monitors: &[MonitorInfoRecord]) -> Result<Self, tessera_backend::BackendError> {
        use tessera_core::geometry::{LayoutMonitor, MonitorBounds};

        let ids = disambiguate_monitor_keys(monitors);
        let facts = monitors
            .iter()
            .map(|m| {
                let bounds = m.monitor_rect.to_rect().ok_or_else(|| {
                    tessera_backend::BackendError::malformed("layout", "empty monitor rectangle")
                })?;
                Ok(LayoutMonitor {
                    monitor: MonitorBounds {
                        key: m.monitor_id,
                        bounds,
                        primary: m.is_primary,
                    },
                    scale: m.scale()?,
                })
            })
            .collect::<Result<Vec<_>, tessera_backend::BackendError>>()?;
        let placed = tessera_core::geometry::place_layout(&facts)
            .map_err(|e| tessera_backend::BackendError::malformed("layout", e.to_string()))?
            .into_iter()
            .map(|origin| {
                let monitor = &monitors[origin.index];
                PlacedMonitor {
                    output: ids[&monitor.monitor_id],
                    monitor: monitor.clone(),
                    space: MonitorSpace::new(
                        facts[origin.index].monitor.bounds,
                        CoordinateSpace::new_with_rotation(
                            origin.origin,
                            facts[origin.index].scale,
                            None,
                        ),
                    ),
                }
            })
            .collect();
        Ok(Self { placed })
    }

    /// Every placed monitor, in `(top, left, handle)` order.
    #[must_use]
    pub fn placed(&self) -> &[PlacedMonitor] {
        &self.placed
    }
}

/// Derives stable [`OutputId`]s for a list of Windows monitors.
///
/// An `HMONITOR` is a dynamic session handle that changes across sleep/wake,
/// display reconfiguration, and dock/undock cycles. In contrast, the GDI
/// device name (`szDevice`, e.g. `\\.\DISPLAY1`) identifies the display output
/// stably across handle changes.
///
/// When multiple monitors report the same device name (mirror / clone modes,
/// or multi-panel displays), deterministic disambiguation appends a `#<N>`
/// suffix ordered by top-left coordinate `(top, left)` so identical layouts
/// produce identical identities.
pub fn disambiguate_monitor_keys(
    monitors: &[MonitorInfoRecord],
) -> std::collections::HashMap<u64, OutputId> {
    let named: Vec<(u64, &str, tessera_core::geometry::Point)> = monitors
        .iter()
        .map(|m| {
            (
                m.monitor_id,
                m.name.as_str(),
                tessera_core::geometry::Point::new(m.monitor_rect.left, m.monitor_rect.top),
            )
        })
        .collect();
    tessera_core::geometry::disambiguate_monitor_names(&named)
        .into_iter()
        .map(|(id, key)| (id, OutputId::from_stable_key(&key)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(id: u64, name: &str, top: i32, left: i32) -> MonitorInfoRecord {
        MonitorInfoRecord {
            monitor_id: id,
            name: name.to_string(),
            friendly_name: None,
            monitor_rect: RawRect::new(left, top, left + 1920, top + 1080),
            work_area: RawRect::new(left, top, left + 1920, top + 1040),
            is_primary: id == 1,
            dpi_x: 96,
            dpi_y: 96,
            size_mm: None,
        }
    }

    #[test]
    fn single_monitor_key_is_derived_from_device_name() {
        let list = [mon(1001, r"\\.\DISPLAY1", 0, 0)];
        let map = disambiguate_monitor_keys(&list);
        let expected = OutputId::from_stable_key(r"\\.\DISPLAY1");
        assert_eq!(map.get(&1001), Some(&expected));
        // The raw handle does NOT equal the stable OutputId (unless FNV collides with 1001).
        assert_ne!(expected, OutputId::new(1001));
    }

    #[test]
    fn handle_change_keeps_same_output_id() {
        let before = [mon(1001, r"\\.\DISPLAY1", 0, 0)];
        let after = [mon(2002, r"\\.\DISPLAY1", 0, 0)]; // New HMONITOR after sleep/wake
        let id_before = disambiguate_monitor_keys(&before)[&1001];
        let id_after = disambiguate_monitor_keys(&after)[&2002];
        assert_eq!(id_before, id_after);
    }

    #[test]
    fn duplicate_device_names_disambiguate_deterministically_by_geometry() {
        // Two cloned/mirrored or duplicate-reporting monitors
        let a = mon(10, r"\\.\DISPLAY1", 0, 0);
        let b = mon(20, r"\\.\DISPLAY1", 0, 1920);
        let map1 = disambiguate_monitor_keys(&[a.clone(), b.clone()]);
        let map2 = disambiguate_monitor_keys(&[b, a]);

        // Order of input does not change the assignment:
        assert_eq!(map1[&10], map2[&10]);
        assert_eq!(map1[&20], map2[&20]);

        // And each receives a distinct #1 / #2 identity:
        assert_ne!(map1[&10], map1[&20]);
        assert_eq!(map1[&10], OutputId::from_stable_key(r"\\.\DISPLAY1#1"));
        assert_eq!(map1[&20], OutputId::from_stable_key(r"\\.\DISPLAY1#2"));
    }

    #[test]
    fn empty_device_name_falls_back_to_display_key() {
        let list = [mon(42, "", 0, 0)];
        let map = disambiguate_monitor_keys(&list);
        assert_eq!(map[&42], OutputId::from_stable_key("DISPLAY"));
    }

    /// A 150 % primary monitor (2880x1620 physical, 1920x1080 logical) with a 100 % one on its right.
    fn scaled_pair() -> DesktopLayout {
        let primary = MonitorInfoRecord {
            monitor_rect: RawRect::new(0, 0, 2880, 1620),
            work_area: RawRect::new(0, 0, 2880, 1580),
            dpi_x: 144,
            dpi_y: 144,
            size_mm: None,
            ..mon(1, r"\\.\DISPLAY1", 0, 0)
        };
        let right = MonitorInfoRecord {
            is_primary: false,
            ..mon(2, r"\\.\DISPLAY2", 0, 2880)
        };
        DesktopLayout::new(&[primary, right]).unwrap()
    }

    #[test]
    fn a_pixel_on_a_scaled_monitor_lands_on_the_logical_unit_that_holds_it() {
        let layout = scaled_pair();
        let primary = &layout.placed()[0];
        assert_eq!(
            primary.logical_point(Point::new(1500, 600)).unwrap(),
            Point::new(1000, 400)
        );
        assert_eq!(
            primary.logical_point(Point::new(0, 0)).unwrap(),
            Point::new(0, 0)
        );
        // The last physical pixel stays inside the logical frame.
        assert_eq!(
            primary.logical_point(Point::new(2879, 1619)).unwrap(),
            Point::new(1919, 1079)
        );
    }

    #[test]
    fn a_pixel_on_the_second_monitor_is_offset_by_its_logical_origin() {
        let layout = scaled_pair();
        let right = &layout.placed()[1];
        assert!(right.holds(Point::new(2883, 10)));
        assert!(!right.holds(Point::new(2879, 10)));
        assert_eq!(
            right.logical_point(Point::new(2883, 10)).unwrap(),
            Point::new(1923, 10)
        );
    }
}
