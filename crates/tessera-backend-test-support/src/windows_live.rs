// SPDX-License-Identifier: GPL-3.0-or-later
//! Desktop observations shared only by Windows integration tests.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible,
};
use windows::core::{BOOL, PWSTR};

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

pub fn banner_visible() -> bool {
    unsafe extern "system" fn inspect(window: HWND, data: LPARAM) -> BOOL {
        let mut class = [0u16; 256];
        let mut cloak = 0u32;
        // SAFETY: EnumWindows calls synchronously with a live bool pointer.
        // The class buffer and cloak out-parameter have the advertised sizes.
        unsafe {
            let visible = IsWindowVisible(window).as_bool();
            if !visible {
                return BOOL(1);
            }
            let len = GetClassNameW(window, &mut class) as usize;
            let class = String::from_utf16_lossy(&class[..len]);
            // Avoid opening unrelated processes during a desktop scan.
            if class == CORE
                && DwmGetWindowAttribute(
                    window,
                    DWMWA_CLOAKED,
                    std::ptr::from_mut(&mut cloak).cast(),
                    size_of::<u32>() as u32,
                )
                .is_ok()
                && let Some(image) = process_image(window)
                && is_banner(visible, cloak, &class, &image)
            {
                *(data.0 as *mut bool) = true;
            }
        }
        BOOL(1)
    }

    let mut found = false;
    // SAFETY: inspect only writes found during this synchronous enumeration.
    unsafe {
        EnumWindows(
            Some(inspect),
            LPARAM(std::ptr::from_mut(&mut found) as isize),
        )
    }
    .expect("enumerate desktop windows");
    found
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
    loop {
        match readiness(banner_visible(), start.elapsed()) {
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
