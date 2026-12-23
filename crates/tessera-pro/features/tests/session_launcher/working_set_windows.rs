// SPDX-License-Identifier: Elastic-2.0
#![allow(unsafe_code)]
use super::{LaunchHandle, Launcher};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
use tessera_pro::launcher::windows::{Applications, System};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, WPARAM},
        System::Threading::{
            OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::{
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
                VIRTUAL_KEY, VK_CONTROL, VK_F1, VK_SHIFT,
            },
            WindowsAndMessaging::{
                EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
            },
        },
    },
    core::{BOOL, PWSTR},
};

pub(super) const PROFILES: &[&str] = &["windows"];

pub(super) fn press(key: u8) -> Result<(), String> {
    let keys = [
        VK_CONTROL,
        VK_SHIFT,
        VIRTUAL_KEY(VK_F1.0 + u16::from(key) - 1),
    ];
    let inputs: Vec<_> = keys
        .iter()
        .chain(keys.iter().rev())
        .enumerate()
        .map(|(index, &key)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: if index >= keys.len() {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    ..Default::default()
                },
            },
        })
        .collect();
    // SAFETY: fully initialized keyboard records, borrowed only for this call.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) } as usize;
    if sent != inputs.len() {
        if sent > 0 {
            // SAFETY: the release half of the same initialized slice.
            unsafe { SendInput(&inputs[keys.len()..], size_of::<INPUT>() as i32) };
        }
        return Err(format!(
            "SendInput delivered {sent} of {} events",
            inputs.len()
        ));
    }
    Ok(())
}

pub(super) fn fixtures() -> Result<(Rc<dyn Launcher>, [String; 2]), String> {
    let entries = System.entries();
    let installed = |package: &str, exe: &str| {
        entries
            .iter()
            .find(|e| e.id.to_ascii_lowercase().starts_with(package))
            .map(|e| e.id.clone())
            .or_else(|| {
                entries
                    .iter()
                    .find(|e| e.program.eq_ignore_ascii_case(exe))
                    .map(|e| e.program.clone())
            })
            .ok_or_else(|| format!("{exe} absent from the Windows Applications folder"))
    };
    Ok((
        tessera_pro::launcher::session_launcher(),
        [
            installed("microsoft.windowsnotepad_8wekyb3d8bbwe!", "notepad.exe")?,
            installed("microsoft.paint_8wekyb3d8bbwe!", "mspaint.exe")?,
        ],
    ))
}

fn visible() -> Result<Vec<HWND>, String> {
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: EnumWindows calls synchronously with the vector below.
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                (*(data.0 as *mut Vec<HWND>)).push(hwnd);
            }
        }
        BOOL(1)
    }
    let mut result = Vec::<HWND>::new();
    // SAFETY: result lives through the enumeration and only collect accesses it.
    unsafe {
        EnumWindows(
            Some(collect),
            LPARAM(std::ptr::from_mut(&mut result) as isize),
        )
    }
    .map_err(|e| e.to_string())?;
    Ok(result)
}

fn identity(hwnd: HWND, launcher: &dyn Launcher) -> Option<String> {
    let mut pid = 0;
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    // SAFETY: the OS writes into bounded live storage. Close our handle on either result.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let read = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_FORMAT(0),
            PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        read.ok()?;
    }
    let path = String::from_utf16_lossy(&path[..len as usize]);
    launcher.application_id(Some(pid), path.rsplit('\\').next()?)
}

// Activation returns no child handle. Keep the pre-launch window set and
// consume at most one new matching window per requested activation.
pub(super) struct Windows {
    launcher: Rc<dyn Launcher>,
    before: Vec<HWND>,
    started: RefCell<Vec<LaunchHandle>>,
}

impl Windows {
    pub(super) fn new(launcher: Rc<dyn Launcher>) -> Result<Self, String> {
        Ok(Self {
            launcher,
            before: visible()?,
            started: RefCell::default(),
        })
    }

    pub(super) fn started(&self, handle: &LaunchHandle) {
        self.started.borrow_mut().push(handle.clone());
    }

    pub(super) fn close(&self) -> Result<(), String> {
        use super::{AppKey, IdentityField, Resolution};
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut started = self.started.borrow_mut();
        let mut closing = Vec::new();
        while Instant::now() < deadline {
            let windows = visible()?;
            closing.retain(|h| windows.contains(h));
            if started.is_empty() && closing.is_empty() {
                return Ok(());
            }
            for hwnd in windows {
                if self.before.contains(&hwnd) || closing.contains(&hwnd) || started.is_empty() {
                    continue;
                }
                let Some(value) = identity(hwnd, self.launcher.as_ref()) else {
                    continue;
                };
                let key = AppKey {
                    field: IdentityField::AppUserModelId,
                    value,
                };
                let Resolution::Launchable(handle) = self.launcher.resolve(&key) else {
                    continue;
                };
                if let Some(index) = started.iter().position(|h| *h == handle) {
                    // SAFETY: no payload or pointers, only a new matching top-level window.
                    if unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok() {
                        closing.push(hwnd);
                        started.swap_remove(index);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err("fixture windows did not close".into())
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

#[test]
#[ignore = "live session: resolve both Windows identity forms through the installed launcher"]
fn working_set_system_launcher() {
    use super::Resolution;
    use tessera_backend_test_support::live_session::{
        needs_disposable_desktop, require_profile, unrun,
    };
    const TEST: &str = "working_set_system_launcher";
    if !require_profile(TEST, &["windows"]) {
        unrun(TEST, "profile", "requires Windows");
    }
    needs_disposable_desktop(TEST);
    let launcher = tessera_pro::launcher::session_launcher();
    let saved = tessera_app_test_support::launcher::windows_system_session();
    let installed = System.entries();
    let guard = Windows::new(launcher.clone()).unwrap();
    let mut targets = Vec::new();
    for entry in saved.entries {
        let key = entry.app;
        let matches = |item: &&tessera_pro::launcher::windows::Installed| {
            if key.value.contains('!') {
                item.id.eq_ignore_ascii_case(&key.value)
            } else {
                item.program.eq_ignore_ascii_case(&key.value)
            }
        };
        if installed.iter().filter(matches).count() != 1
            || guard.before.iter().any(|&hwnd| {
                identity(hwnd, launcher.as_ref())
                    .is_some_and(|id| id.eq_ignore_ascii_case(&key.value))
            })
        {
            unrun(
                TEST,
                &key.value,
                "need one installed entry and no existing window",
            );
        }
        let Resolution::Launchable(handle) = launcher.resolve(&key) else {
            panic!("unresolved installed application {key:?}");
        };
        targets.push((key, handle));
    }
    for (key, handle) in targets {
        launcher.launch(&handle).unwrap();
        guard.started(&handle);
        let deadline = Instant::now() + Duration::from_secs(15);
        while !visible().unwrap().into_iter().any(|hwnd| {
            !guard.before.contains(&hwnd)
                && identity(hwnd, launcher.as_ref())
                    .is_some_and(|id| id.eq_ignore_ascii_case(&key.value))
        }) {
            assert!(Instant::now() < deadline, "no new window for {key:?}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    guard.close().unwrap();
}
