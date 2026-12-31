// SPDX-License-Identifier: GPL-3.0-or-later
//! Desktop observations shared only by Windows integration tests.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetClassNameW, GetForegroundWindow, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, SPI_GETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW, WindowFromPoint,
};
use windows::core::PWSTR;

const CORE: &str = "Windows.UI.Core.CoreWindow";

pub fn is_banner(visible: bool, cloak: u32, class: &str, image: &str) -> bool {
    visible
        && cloak == 0
        && class == CORE
        && image
            .rsplit('\\')
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case("ShellExperienceHost.exe"))
}

fn process_image(window: HWND) -> Option<String> {
    let mut pid = 0;
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    // SAFETY: pid and path are writable for the supplied sizes. Close the owned
    // handle even when the process exits between the two queries.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        Some(String::from_utf16_lossy(&path[..len as usize]))
    }
}

fn notification_points(area: RECT, dpi: u32) -> impl Iterator<Item = POINT> {
    (0..10).flat_map(move |row| {
        (0..10).filter_map(move |column| {
            let x = area.right - ((20 + 40 * column) * dpi as i32 / 96);
            let y = area.bottom - ((20 + 40 * row) * dpi as i32 / 96);
            (x >= area.left && y >= area.top).then_some(POINT { x, y })
        })
    })
}

fn visible_banner() -> Option<HWND> {
    let mut area = RECT::default();
    // SAFETY: SPI_GETWORKAREA writes one RECT to the provided pointer.
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(std::ptr::from_mut(&mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .expect("read the primary work area");
    // This test helper checks the primary monitor's default notification corner only.
    // SAFETY: GetDpiForSystem only reads the system DPI.
    let dpi = unsafe { GetDpiForSystem() };
    notification_points(area, dpi).find_map(|point| {
        // SAFETY: these APIs read desktop window state and write to local buffers.
        unsafe {
            let window = GetAncestor(WindowFromPoint(point), GA_ROOT);
            if window.is_invalid() || !IsWindowVisible(window).as_bool() {
                return None;
            }
            let mut class = [0u16; 256];
            let len = GetClassNameW(window, &mut class) as usize;
            let class = String::from_utf16_lossy(&class[..len]);
            if class != CORE {
                return None;
            }
            let mut cloak = 0u32;
            (DwmGetWindowAttribute(
                window,
                DWMWA_CLOAKED,
                std::ptr::from_mut(&mut cloak).cast(),
                size_of::<u32>() as u32,
            )
            .is_ok()
                && process_image(window)
                    .is_some_and(|image| is_banner(true, cloak, &class, &image)))
            .then_some(window)
        }
    })
}

pub fn banner_visible() -> bool {
    visible_banner().is_some()
}

pub fn banner_description() -> Option<String> {
    let window = visible_banner()?;
    let script = format!(
        r#"
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$e = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]{})
$all = $e.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
$names = @($all | Where-Object {{ $_.Current.Name }} | ForEach-Object {{ $_.Current.Name }} | Select-Object -Unique)
[Console]::WriteLine(($names -join ' | '))
"#,
        window.0 as isize
    );
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Whether the texts of a banner, as [`banner_description`] joins them, name Tessera or the sender
/// of a test. Another application's banner is never dismissed.
pub fn is_test_banner(description: &str) -> bool {
    description
        .split(" | ")
        .any(|text| matches!(text, "Tessera" | "Tessera test"))
}

fn log_and_close_banner(window: HWND) -> bool {
    let script = format!(
        "$bannerHandle = [IntPtr]{}\n{}",
        window.0 as isize,
        include_str!("windows_live/dismiss_banner.ps1")
    );
    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .status()
        .is_ok_and(|status| status.success())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    Wait(Duration),
    TimedOut,
}

pub fn readiness(banner: bool, elapsed: Duration) -> Readiness {
    let remaining = Duration::from_secs(30).saturating_sub(elapsed);
    if !banner {
        Readiness::Ready
    } else if remaining.is_zero() {
        Readiness::TimedOut
    } else {
        Readiness::Wait(remaining.min(Duration::from_millis(100)))
    }
}

pub fn wait_for_clear_desktop() {
    let start = Instant::now();
    let disposable = std::env::var_os("TESSERA_DISPOSABLE_DESKTOP").is_some_and(|flag| flag == "1");
    let mut tried_close = false;
    let mut closed = false;
    let mut clear_since = None;
    loop {
        let banner = visible_banner();
        if let Some(window) = banner {
            assert!(
                clear_since.is_none(),
                "a Windows notification returned immediately after dismissal"
            );
            if disposable && !tried_close {
                tried_close = true;
                let description = banner_description().unwrap_or_default();
                closed = is_test_banner(&description) && log_and_close_banner(window);
                if !closed {
                    eprintln!(
                        "Windows notification not dismissed ({description:?}); waiting for it to clear"
                    );
                }
            }
        }
        match readiness(banner.is_some(), start.elapsed()) {
            Readiness::Ready if closed => {
                let clear = clear_since.get_or_insert_with(Instant::now);
                if clear.elapsed() >= Duration::from_millis(300) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Readiness::Ready => return,
            Readiness::Wait(delay) => std::thread::sleep(delay),
            Readiness::TimedOut => {
                let mut title = [0u16; 512];
                // SAFETY: the writable slice gives its length to the API. A
                // missing foreground window yields an empty title.
                let len = unsafe { GetWindowTextW(GetForegroundWindow(), &mut title) };
                panic!(
                    "Windows notification still visible after 30s, foreground title {:?}",
                    String::from_utf16_lossy(&title[..len as usize])
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assert_eq;

    #[test]
    fn only_a_banner_of_tessera_or_its_test_sender_is_dismissed() {
        for description in [
            "New notification | Tessera | A layout suggestion for DISPLAY2 is waiting in Preferences",
            "Tessera test | Foreground test",
        ] {
            assert!(is_test_banner(description), "{description}");
        }
        for description in [
            "",
            "Outlook | Tessera release notes",
            "Tessera Weekly | News",
        ] {
            assert!(!is_test_banner(description), "{description}");
        }
    }

    #[test]
    fn notification_grid_covers_the_work_area_corner_at_each_scale() {
        let area = RECT {
            left: 100,
            top: 50,
            right: 2100,
            bottom: 1250,
        };
        for (dpi, first, last) in [
            (96, (2080, 1230), (1720, 870)),
            (144, (2070, 1220), (1530, 680)),
            (192, (2060, 1210), (1340, 490)),
        ] {
            let points: Vec<_> = notification_points(area, dpi).collect();
            assert_eq!(points.len(), 100);
            assert_eq!(points.first().map(|p| (p.x, p.y)), Some(first));
            assert_eq!(points.last().map(|p| (p.x, p.y)), Some(last));
            assert!(points.iter().all(|p| p.x >= area.left && p.y >= area.top));
        }
    }
}
