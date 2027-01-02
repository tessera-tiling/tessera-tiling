// SPDX-License-Identifier: GPL-3.0-or-later
//! The desktop work area as the live-window tests read and narrow it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tessera_core::geometry::Rect;
use tessera_ui_platform_windows::util::to_logical;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem,
    GetThreadDpiAwarenessContext, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXSCREEN, SPI_GETWORKAREA, SPI_SETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

/// The width of the compact window, in logical pixels.
const COMPACT_WIDTH: i32 = 430;
/// Every width a test gives the work area, in logical pixels.
const TEST_WIDTHS: [i32; 4] = [COMPACT_WIDTH, 640, 853, 1120];

/// The narrowed work area: held until drop, it keeps other live-window tests out, since the
/// preferences window and the work area are shared by the whole test process.
pub struct WorkArea(RECT, MutexGuard<'static, ()>);

/// Whether this process holds the narrowed work area, which `heal_stale_work_area` keeps.
static NARROWED: AtomicBool = AtomicBool::new(false);

impl Drop for WorkArea {
    fn drop(&mut self) {
        NARROWED.store(false, Ordering::SeqCst);
        // A refusal shows in the area read back.
        let _ = set_work_area(self.0);
        let left = work_area();
        // A second panic while the test unwinds would abort and lose its message.
        if std::thread::panicking() {
            if left != self.0 {
                eprintln!(
                    "the test leaves the work area at {left:?}, not {:?}",
                    self.0
                );
            }
            return;
        }
        assert_eq!(left, self.0, "the test leaves the work area as it found it");
    }
}

/// Gives this process the DPI awareness the manifest of `tessera.exe` declares. A test program
/// has no manifest, and the window under test sets the awareness only when it opens: an area
/// read before that is in virtual pixels, and wrong when it is written back after it.
pub fn declare_dpi_awareness() {
    // SAFETY: takes a constant context. It is refused when the awareness is already set, which
    // the check below judges.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    // SAFETY: compares two context values, no pointer is read.
    let aware = unsafe {
        AreDpiAwarenessContextsEqual(
            GetThreadDpiAwarenessContext(),
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        )
    };
    assert!(
        aware.as_bool(),
        "the test process has the DPI awareness of the application"
    );
}

/// The work area of the primary monitor, in physical pixels.
pub fn work_area() -> RECT {
    declare_dpi_awareness();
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
    area
}

/// Sets the work area of the primary monitor, in physical pixels, for this logon only.
pub fn set_work_area(mut area: RECT) -> windows::core::Result<()> {
    declare_dpi_awareness();
    // SAFETY: `SPI_SETWORKAREA` only reads one `RECT` through `pvParam`; `&raw mut area` is a
    // valid, aligned pointer to a `RECT` that lives through the call, and `fWinIni` is 0, so
    // the new work area is not persisted.
    unsafe {
        SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            Some((&raw mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
}

/// The work area of the primary monitor in the logical units of the shared desktop, whose
/// origin is the monitor's top-left: what the composition root hands to
/// `HudSurface::place_within`.
pub fn primary_work_area() -> Rect {
    let area = work_area();
    let dpi = system_dpi();
    let logical = |device: i32| to_logical(u32::try_from(device).unwrap_or(0), dpi);
    Rect::new(
        i32::try_from(logical(area.left)).expect("fits"),
        i32::try_from(logical(area.top)).expect("fits"),
        logical(area.right - area.left),
        logical(area.bottom - area.top),
    )
    .expect("a work area")
}

/// Narrows the work area to a compact window; the guard restores it on drop, and fails the test
/// when the desktop does not have it back.
pub fn narrow_work_area() -> WorkArea {
    work_area_of(COMPACT_WIDTH)
}

/// Makes the work area `width` logical pixels wide, one of [`TEST_WIDTHS`]: the preferences window
/// opens as wide as the area lets it. The guard restores the area as in [`narrow_work_area`].
pub fn work_area_of(width: i32) -> WorkArea {
    assert!(TEST_WIDTHS.contains(&width), "{width} would not heal");
    // One process-wide window and one work area: live-window tests run one at a time.
    static LIVE_WINDOW: Mutex<()> = Mutex::new(());
    let guard = LIVE_WINDOW.lock().unwrap_or_else(PoisonError::into_inner);
    let (old, _) = desktop_work_area();
    let restore = WorkArea(old, guard);
    set_work_area(RECT {
        right: old.left + device(width),
        ..old
    })
    .expect("set the work area");
    NARROWED.store(true, Ordering::SeqCst);
    restore
}

/// The work area of the desktop, and whether the area was stale: a test process killed mid-run
/// never restores the area it narrowed, so an area of exactly a test width reads as the screen's.
fn desktop_work_area() -> (RECT, bool) {
    let mut area = work_area();
    let stale = TEST_WIDTHS.map(device).contains(&(area.right - area.left));
    if stale {
        // SAFETY: `SM_CXSCREEN` reads the primary display width in pixels.
        area.right = area.left + unsafe { GetSystemMetrics(SM_CXSCREEN) };
    }
    (area, stale)
}

/// The width of the compact window in physical pixels.
pub fn compact_width() -> i32 {
    device(COMPACT_WIDTH)
}

fn device(logical: i32) -> i32 {
    logical * system_dpi() as i32 / 96
}

fn system_dpi() -> u32 {
    declare_dpi_awareness();
    // SAFETY: takes no arguments and only reads the system DPI.
    unsafe { GetDpiForSystem() }
}

/// Widens a work area a killed run left at a test width, unless this process narrowed it,
/// so a live window never opens in the compact form by accident.
pub fn heal_stale_work_area() {
    if NARROWED.load(Ordering::SeqCst) {
        return;
    }
    let (area, stale) = desktop_work_area();
    if stale {
        let _ = set_work_area(area);
    }
}
