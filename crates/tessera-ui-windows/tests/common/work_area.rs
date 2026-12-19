// SPDX-License-Identifier: GPL-3.0-or-later
//! Narrows the desktop work area for the live-window tests of the compact layout.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use windows::Win32::Foundation::RECT;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXSCREEN, SPI_GETWORKAREA, SPI_SETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
/// The narrowed work area: held until drop, it keeps other live-window tests out, since the
/// preferences window and the work area are shared by the whole test process.
pub struct WorkArea(RECT, MutexGuard<'static, ()>);

/// Whether this process holds the narrowed work area, which `heal_stale_work_area` keeps.
static NARROWED: AtomicBool = AtomicBool::new(false);

impl Drop for WorkArea {
    fn drop(&mut self) {
        NARROWED.store(false, Ordering::SeqCst);
        // SAFETY: restores the work area captured before the test.
        let _ = unsafe {
            SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                Some((&raw mut self.0).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
    }
}

/// Narrows the work area to a compact window; the guard restores it on drop.
pub fn narrow_work_area() -> WorkArea {
    // One process-wide window and one work area: live-window tests run one at a time.
    static LIVE_WINDOW: Mutex<()> = Mutex::new(());
    let guard = LIVE_WINDOW.lock().unwrap_or_else(PoisonError::into_inner);
    let (old, narrow_width, _) = desktop_work_area();
    let restore = WorkArea(old, guard);
    let mut narrow = old;
    narrow.right = old.left + narrow_width;
    // SAFETY: `SPI_SETWORKAREA` only reads one `RECT` through `pvParam`; `&raw mut
    // narrow` is a valid, aligned pointer to a `RECT` that lives through the call, and
    // `fWinIni` is 0, so the new work area is not persisted and `WorkArea` restores
    // the captured one on drop.
    unsafe {
        SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some((&raw mut narrow).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .expect("set compact work area");
    NARROWED.store(true, Ordering::SeqCst);
    restore
}

/// The work area of the desktop, the compact width, and whether the area was stale: a test
/// process killed mid-run never restores the area it narrowed, so an area of exactly the
/// compact width reads as the screen's.
fn desktop_work_area() -> (RECT, i32, bool) {
    let mut area = RECT::default();
    // SAFETY: `SPI_GETWORKAREA` writes one `RECT` through `pvParam`; `&raw mut area` is a
    // valid, aligned, exclusive pointer to a `RECT` that lives through the call, and
    // `fWinIni` is 0, so nothing is persisted or broadcast.
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .expect("read work area");
    // SAFETY: `GetDpiForSystem` takes no arguments and only reads the system DPI.
    let narrow_width = 430 * unsafe { GetDpiForSystem() } as i32 / 96;
    let stale = area.right - area.left == narrow_width;
    if stale {
        // SAFETY: `SM_CXSCREEN` reads the primary display width in pixels.
        area.right = area.left + unsafe { GetSystemMetrics(SM_CXSCREEN) };
    }
    (area, narrow_width, stale)
}

/// Widens a work area a killed run left at the compact width, unless this process narrowed it,
/// so a live window never opens in the compact form by accident.
pub fn heal_stale_work_area() {
    if NARROWED.load(Ordering::SeqCst) {
        return;
    }
    let (mut area, _, stale) = desktop_work_area();
    if !stale {
        return;
    }
    // SAFETY: `SPI_SETWORKAREA` only reads one `RECT` through `pvParam`; `&raw mut area` is
    // a valid, aligned pointer to a `RECT` that lives through the call, and `fWinIni` is 0.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some((&raw mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
}
