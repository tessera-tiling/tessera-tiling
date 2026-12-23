// SPDX-License-Identifier: GPL-3.0-or-later
//! Desktop observations shared only by Windows integration tests.

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::{BOOL, PWSTR};

fn shell_host(window: HWND) -> bool {
    let mut pid = 0;
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    // SAFETY: pid and path are writable for the supplied sizes. Close the owned
    // handle even when the process exits between the two queries.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        result.is_ok()
            && String::from_utf16_lossy(&path[..len as usize])
                .rsplit('\\')
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case("ShellExperienceHost.exe"))
    }
}

pub fn banner_visible() -> bool {
    unsafe extern "system" fn inspect(window: HWND, data: LPARAM) -> BOOL {
        let mut class = [0u16; 256];
        let mut cloak = 0u32;
        // SAFETY: EnumWindows calls synchronously with a live bool pointer.
        // The class buffer and cloak out-parameter have the advertised sizes.
        unsafe {
            if IsWindowVisible(window).as_bool() {
                let len = GetClassNameW(window, &mut class) as usize;
                if class[..len]
                    .iter()
                    .copied()
                    .eq("Windows.UI.Core.CoreWindow".encode_utf16())
                    && DwmGetWindowAttribute(
                        window,
                        DWMWA_CLOAKED,
                        std::ptr::from_mut(&mut cloak).cast(),
                        size_of::<u32>() as u32,
                    )
                    .is_ok()
                    && cloak == 0
                    && shell_host(window)
                {
                    *(data.0 as *mut bool) = true;
                }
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
