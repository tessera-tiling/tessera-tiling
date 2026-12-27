// SPDX-License-Identifier: GPL-3.0-or-later

use tessera_core::geometry::Rect;
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::BOOL;

use super::super::stage::{Monitor, Stage};

pub(super) fn pick_stage(work_area: Rect) -> Option<Stage> {
    let mut monitors: Vec<Monitor> = Vec::new();
    // SAFETY: `collect_monitor` only pushes into `monitors`, which outlives the enumeration.
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&raw mut monitors as isize),
        );
    }
    Stage::within(work_area, &monitors)
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _dc: HDC,
    _clip: *mut RECT,
    list: LPARAM,
) -> BOOL {
    if let Some(found) = report(monitor) {
        // SAFETY: `list` is the `&mut Vec<Monitor>` `pick_stage` passes, alive for the call.
        let list = unsafe { &mut *(list.0 as *mut Vec<Monitor>) };
        list.push(found);
    }
    true.into()
}

fn report(monitor: HMONITOR) -> Option<Monitor> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid out-pointer with `cbSize` set.
    unsafe { GetMonitorInfoW(monitor, &mut info) }.ok().ok()?;
    let (mut dpi_x, mut dpi_y) = (0, 0);
    // SAFETY: out-pointers.
    let dpi = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
        .map_or(0, |()| dpi_x);
    let screen = Rect::new(
        info.rcMonitor.left,
        info.rcMonitor.top,
        u32::try_from(info.rcMonitor.right - info.rcMonitor.left).ok()?,
        u32::try_from(info.rcMonitor.bottom - info.rcMonitor.top).ok()?,
    )?;
    Some(Monitor {
        screen,
        dpi,
        primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
    })
}
