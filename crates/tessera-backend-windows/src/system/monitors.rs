// SPDX-License-Identifier: GPL-3.0-or-later
//! Monitor enumeration, monitor records and per-monitor DPI awareness.
use std::mem::size_of;

use windows::Devices::Display::DisplayMonitor;
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo,
    GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    DPI_AWARENESS_PER_MONITOR_AWARE, GetAwarenessFromDpiAwarenessContext, GetDpiForMonitor,
    GetThreadDpiAwarenessContext, MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::{BOOL, HSTRING};

use super::conv::*;
use crate::error::Win32CallError;
use crate::types::MonitorInfoRecord;

pub(super) fn monitor_handles() -> windows::core::Result<Vec<HMONITOR>> {
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _dc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        // SAFETY: `lparam` is the `&mut Vec<HMONITOR>` passed below, alive for the whole
        // synchronous `EnumDisplayMonitors` call.
        let monitors = unsafe { &mut *(lparam.0 as *mut Vec<HMONITOR>) };
        monitors.push(monitor);
        BOOL(1)
    }
    let mut monitors: Vec<HMONITOR> = Vec::new();
    // SAFETY: `collect` matches `MONITORENUMPROC` and only touches the Vec behind `lparam`.
    unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM((&raw mut monitors) as isize),
        )
    }
    .ok()?;
    Ok(monitors)
}

pub(super) fn monitor_record(monitor: HMONITOR) -> Result<MonitorInfoRecord, Win32CallError> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `MONITORINFOEXW` starts with a `MONITORINFO` whose `cbSize` names the larger
    // struct, which is exactly what `GetMonitorInfoW` accepts; `info` outlives the call.
    unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()) }
        .ok()
        .map_err(|e| fail_without_window(&e))?;
    let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
    // SAFETY: both outputs are live, writable u32.
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y) }
        .map_err(|e| fail_without_window(&e))?;
    let name_len = info
        .szDevice
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(info.szDevice.len());
    let target = display_target(&info.szDevice[..name_len]);
    let display = target.as_ref().and_then(open_display);
    Ok(MonitorInfoRecord {
        identity: display
            .as_ref()
            .and_then(|m| {
                m.GetDescriptor(windows::Devices::Display::DisplayMonitorDescriptorKind::Edid)
                    .ok()
            })
            .and_then(|bytes| tessera_backend::parse_edid(&bytes))
            .map(Into::into),
        monitor_id: monitor.0 as usize as u64,
        name: String::from_utf16_lossy(&info.szDevice[..name_len]),
        friendly_name: target.as_ref().and_then(friendly_name),
        monitor_rect: raw_rect(info.monitorInfo.rcMonitor),
        work_area: raw_rect(info.monitorInfo.rcWork),
        is_primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        dpi_x,
        dpi_y,
        size_mm: display.as_ref().and_then(physical_size_mm),
    })
}

/// The name the display reports (`DELL U2720Q`), or `None` when it gives none.
fn friendly_name(target: &DISPLAYCONFIG_TARGET_DEVICE_NAME) -> Option<String> {
    Some(String::from_utf16_lossy(until_nul(
        &target.monitorFriendlyDeviceName,
    )))
    .filter(|name| !name.is_empty())
}

/// The monitor's size from `DisplayMonitor.PhysicalSizeInInches`, in whole millimetres.
///
/// The target's device interface path opens the monitor; any failure on the way, or a
/// monitor with no reported size, is `None`.
fn open_display(target: &DISPLAYCONFIG_TARGET_DEVICE_NAME) -> Option<DisplayMonitor> {
    let path = until_nul(&target.monitorDevicePath);
    if path.is_empty() {
        return None;
    }
    DisplayMonitor::FromInterfaceIdAsync(&HSTRING::from_wide(path))
        .ok()?
        .join()
        .ok()
}
fn physical_size_mm(monitor: &DisplayMonitor) -> Option<(u32, u32)> {
    let inches = monitor.PhysicalSizeInInches().ok()?.Value().ok()?;
    let mm = |v: f32| (f64::from(v) * 25.4).round();
    let (w, h) = (mm(inches.Width), mm(inches.Height));
    let in_range = |v: f64| (0.0..=f64::from(u32::MAX)).contains(&v);
    (in_range(w) && in_range(h)).then_some((w as u32, h as u32))
}

/// The display `QueryDisplayConfig` attaches to GDI device `gdi_name`, or `None` when the
/// display configuration has no active path to it.
fn display_target(gdi_name: &[u16]) -> Option<DISPLAYCONFIG_TARGET_DEVICE_NAME> {
    let (mut path_count, mut mode_count) = (0u32, 0u32);
    // SAFETY: both outputs are live, writable u32.
    unsafe {
        GetDisplayConfigBufferSizes(
            QDC_ONLY_ACTIVE_PATHS,
            &raw mut path_count,
            &raw mut mode_count,
        )
    }
    .ok()
    .ok()?;
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
    // SAFETY: the buffers hold the counts passed in, which the call may only shrink.
    unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &raw mut path_count,
            paths.as_mut_ptr(),
            &raw mut mode_count,
            modes.as_mut_ptr(),
            None,
        )
    }
    .ok()
    .ok()?;
    paths.truncate(path_count as usize);
    paths.iter().find_map(|path| {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: the header names the full struct it heads and its size.
        if unsafe { DisplayConfigGetDeviceInfo(&raw mut source.header) } != 0
            || until_nul(&source.viewGdiDeviceName) != gdi_name
        {
            return None;
        }
        let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: as above.
        (unsafe { DisplayConfigGetDeviceInfo(&raw mut target.header) } == 0).then_some(target)
    })
}

fn until_nul(wide: &[u16]) -> &[u16] {
    &wide[..wide.iter().position(|&c| c == 0).unwrap_or(wide.len())]
}

/// Per-monitor DPI awareness (v1 or v2) decides whether `GetWindowRect` and the DWM bounds are
/// physical pixels; a virtualised answer would make every reread lie. The application manifest
/// sets it, and a host such as an SSH session may already have fixed v1; when neither holds,
/// set v2 for the process once, and refuse to run if that fails too.
pub(super) fn require_per_monitor_dpi() -> Result<(), Win32CallError> {
    // SAFETY: no preconditions.
    let aware = is_per_monitor(unsafe { GetThreadDpiAwarenessContext() });
    if aware {
        return Ok(());
    }
    // SAFETY: no preconditions; fails when awareness is already fixed to another mode.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }
        .map_err(|e| fail_without_window(&e))
}

/// True for both per-monitor modes: v2 only adds non-client scaling, the coordinates agree.
fn is_per_monitor(context: DPI_AWARENESS_CONTEXT) -> bool {
    // SAFETY: takes a plain context value and has no preconditions.
    let awareness = unsafe { GetAwarenessFromDpiAwarenessContext(context) };
    awareness == DPI_AWARENESS_PER_MONITOR_AWARE
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        DPI_AWARENESS_CONTEXT_SYSTEM_AWARE, DPI_AWARENESS_CONTEXT_UNAWARE,
    };

    use super::is_per_monitor;

    #[test]
    fn both_per_monitor_modes_count_and_the_others_do_not() {
        assert!(is_per_monitor(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE));
        assert!(is_per_monitor(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2));
        assert!(!is_per_monitor(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE));
        assert!(!is_per_monitor(DPI_AWARENESS_CONTEXT_UNAWARE));
    }
}
