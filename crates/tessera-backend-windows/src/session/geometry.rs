// SPDX-License-Identifier: GPL-3.0-or-later
//! Monitor lookup, coordinate conversion and window placement over the desktop layout.

use tessera_backend::facets::OutputInfo;
use tessera_backend::facets::normalize::physical_size_from_report;
use tessera_backend::{BackendError, BackendOperation, EdidIdentity};
use tessera_core::geometry::{
    Edges, Insets, MonitorBounds, Rect, monitor_for, monitor_for_observed,
};
use tessera_core::geometry_policy::replacement_margins;
use tessera_core::{PhysicalSize, PhysicalUnknown};

use super::WindowsUser32Session;
use crate::client::Win32Client;
use crate::error::Win32CallError;
use crate::types::{
    DesktopLayout, Hwnd, MonitorInfoRecord, PlacedMonitor, RawRect, Win32WindowRecord,
};

#[derive(Clone, Copy)]
pub(super) struct LogicalFrame {
    pub rect: Rect,
    pub dpi: (u32, u32),
}

impl<C: Win32Client + 'static> WindowsUser32Session<C> {
    /// Finds the monitor that contains the center of `raw`, or else the one with the largest overlap.
    ///
    /// Overlap ties go to the smallest stable [`OutputId`], never to enumeration order.
    pub(crate) fn monitor_for_raw_rect(
        monitors: &[PlacedMonitor],
        raw: RawRect,
    ) -> Option<&PlacedMonitor> {
        let frame = raw.to_rect()?;
        let facts = monitors
            .iter()
            .map(|p| {
                Some(MonitorBounds {
                    key: p.output.raw(),
                    bounds: p.monitor.monitor_rect.to_rect()?,
                    primary: p.monitor.is_primary,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        monitors.get(monitor_for_observed(frame, &facts)?)
    }

    /// The monitor a window sits on: the one it names, else the one its frame overlaps.
    pub(super) fn placed_for<'a>(
        layout: &'a DesktopLayout,
        win: &Win32WindowRecord,
    ) -> Option<&'a PlacedMonitor> {
        layout
            .placed()
            .iter()
            .find(|p| p.monitor.monitor_id == win.monitor_id)
            .or_else(|| Self::monitor_for_raw_rect(layout.placed(), win.extended_frame_bounds))
    }

    /// The logical frame of a window, `None` when the system reports an empty or invalid one.
    pub(super) fn frame_of(
        placed: Option<&PlacedMonitor>,
        win: &Win32WindowRecord,
    ) -> Option<Rect> {
        placed.and_then(|p| p.logical_rect(win.extended_frame_bounds).ok())
    }

    /// Finds the monitor whose logical frame has the largest intersection with `target`.
    ///
    /// Overlap ties go to the smallest stable [`OutputId`], never to enumeration order.
    pub(crate) fn monitor_for_logical_target(
        monitors: &[PlacedMonitor],
        target: Rect,
    ) -> Option<&PlacedMonitor> {
        let (kept, facts): (Vec<_>, Vec<_>) = monitors
            .iter()
            .filter_map(|p| {
                let bounds = p.logical_frame().ok()?;
                let fact = MonitorBounds {
                    key: p.output.raw(),
                    bounds,
                    primary: p.monitor.is_primary,
                };
                Some((p, fact))
            })
            .unzip();
        kept.get(monitor_for(target, &facts)?).copied()
    }

    /// Returns cached monitor records, or queries `EnumDisplayMonitors` on cache miss.
    pub(super) fn cached_or_enum_monitors(&self) -> Result<Vec<MonitorInfoRecord>, BackendError> {
        if let Some(cached) = self.monitors_cache.borrow().as_ref() {
            return Ok(cached.clone());
        }
        let monitors = self
            .client
            .enum_monitors()
            .map_err(|e| e.backend_error(BackendOperation::OutputEnumerate))?;
        *self.monitors_cache.borrow_mut() = Some(monitors.clone());
        Ok(monitors)
    }

    /// The desktop layout of the cached monitors.
    pub(crate) fn desktop_layout(&self) -> Result<DesktopLayout, BackendError> {
        DesktopLayout::new(&self.cached_or_enum_monitors()?)
    }

    /// Converts a raw observed window frame to logical units on the monitor it is on.
    pub(super) fn window_frame_to_logical(
        &self,
        raw: RawRect,
    ) -> Result<LogicalFrame, BackendError> {
        let layout = self.desktop_layout()?;
        let placed = Self::monitor_for_raw_rect(layout.placed(), raw)
            .ok_or_else(|| BackendError::malformed("monitor", "no monitors found"))?;
        Ok(LogicalFrame {
            rect: placed.logical_rect(raw)?,
            dpi: (placed.monitor.dpi_x, placed.monitor.dpi_y),
        })
    }
    /// Places `hwnd` so its physical visible frame matches `target_physical`, given the invisible
    /// `margins` measured before the move, and returns the physical extended frame bounds observed.
    ///
    /// Per Microsoft documentation ("High DPI Desktop Application Development on Windows",
    /// learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows),
    /// a PerMonitorV2 process observes and positions windows in physical pixels via `GetWindowRect`,
    /// `DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)` and `SetWindowPos`. Logical coordinates
    /// are converted to physical pixels once at the adapter edge before `SetWindowPos`.
    ///
    /// A move onto a monitor of another DPI rescales the invisible margins while `SetWindowPos`
    /// runs, so the first placement lands off by the difference. When the frame is not the
    /// target and the margins measured now differ, the window is placed once more with them;
    /// a window that refuses the size keeps its margins and is not touched again.
    pub(crate) fn place_frame(
        &self,
        hwnd: Hwnd,
        target_physical: RawRect,
        margins: Insets,
    ) -> Result<RawRect, Win32CallError> {
        let place = |margins| {
            let raw = RawRect::from(Edges::from(target_physical).outset(margins));
            self.unless_hung(hwnd, || self.client.set_window_pos(hwnd, raw))
        };
        place(margins)?;
        let mut observed = self.client.get_dwm_extended_frame_bounds(hwnd)?;
        let window = self.client.get_window_rect(hwnd)?;
        if let Some(measured) = replacement_margins(
            Edges::from(target_physical),
            Edges::from(observed),
            Edges::from(window),
            margins,
        ) {
            place(measured)?;
            observed = self.client.get_dwm_extended_frame_bounds(hwnd)?;
        }
        Ok(observed)
    }
}

pub(super) fn output_info(p: &PlacedMonitor) -> OutputInfo {
    let edid = p.monitor.edid.as_ref();
    let identity = edid.and_then(|edid| tessera_backend::parse_edid(&edid.0));
    OutputInfo {
        physical_size: match (p.monitor.size_mm, p.logical_frame(), p.monitor.scale()) {
            (Some((width_mm, height_mm)), Ok(frame), Ok(scale)) => {
                physical_size_from_report(frame, scale, width_mm, height_mm)
            }
            _ => PhysicalSize::Unknown(PhysicalUnknown::NotProvided),
        },
        output: p.output,
        // The Windows monitor API exposes no physical connector.
        connector: None,
        // The display's own name; a monitor without a name and an EDID goes by its device name.
        name: p.monitor.friendly_name.clone().unwrap_or_else(|| {
            let device = p.monitor.name.trim_start_matches(r"\\.\");
            EdidIdentity::name_on_screen(identity.as_ref(), device)
        }),
        identity,
        frame: p.logical_frame().ok(),
        primary: p.monitor.is_primary,
        connected: true,
    }
}
