// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixtures the integration tests share. Each test binary uses a part of them.
#![allow(dead_code)]

#[cfg(windows)]
pub mod keys;
#[cfg(windows)]
pub mod scheme;
#[cfg(windows)]
pub mod spoken;
#[cfg(windows)]
pub mod uia;
#[cfg(windows)]
pub mod work_area;

use std::cell::RefCell;
use std::rc::Rc;

use tessera_ui::preferences::{OpenWindowRow, PreferencesChange, WindowPlacement};

/// The changes a board sent to its sink.
pub type Sent = Rc<RefCell<Vec<PreferencesChange>>>;

/// A window of `app` with the id `id`, placed on `area`.
pub fn window(id: u64, app: &str, area: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.into(),
        instance: String::new(),
        title: Some(format!("{app} title")),
        placement: Some(WindowPlacement {
            output: Some(1),
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(id), area)
        }),
        workspace: Some(area),
    }
}

/// Each attached monitor handle with its own effective DPI as `GetDpiForMonitor` reports it for
/// that handle. Preferences/tiling runs print this snapshot beside their per-window reads; it
/// never replaces or infers them.
#[cfg(windows)]
pub fn monitor_dpi_by_handle() -> Vec<(u64, u32, u32)> {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::core::BOOL;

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
    work_area::declare_dpi_awareness();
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
    .ok()
    .expect("monitors can be enumerated");
    monitors
        .into_iter()
        .map(|monitor| {
            let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
            // SAFETY: both outputs are live, writable u32.
            unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y) }
                .expect("every enumerated monitor has a dpi");
            (monitor.0 as usize as u64, dpi_x, dpi_y)
        })
        .collect()
}
