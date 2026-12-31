// SPDX-License-Identifier: GPL-3.0-or-later
//! Live: the owner of the folder chooser on Windows.

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use tessera_ui::application::ICED_PANE_TITLE;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::windows_live::{answer_dialog, cancel_dialog, wait_for_clear_desktop};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, FindWindowExW, GW_OWNER, GetWindow, GetWindowThreadProcessId,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::*;

/// Another program whose window has the title of Preferences and stays above.
struct OtherProgram(Child);

impl OtherProgram {
    fn open() -> Self {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $form = New-Object Windows.Forms.Form; $form.Text = '{ICED_PANE_TITLE}'; \
             $form.TopMost = $true; [void]$form.ShowDialog()"
        );
        let child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .spawn()
            .expect("PowerShell starts");
        let other = Self(child);
        let end = Instant::now() + Duration::from_secs(30);
        while uppermost_process() != other.0.id() {
            assert!(Instant::now() < end, "the other window is not above");
            std::thread::sleep(Duration::from_millis(100));
        }
        other
    }
}

impl Drop for OtherProgram {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The process of the uppermost window with the title of Preferences.
fn uppermost_process() -> u32 {
    let title = HSTRING::from(ICED_PANE_TITLE);
    let mut process = 0;
    // SAFETY: `title` and `process` live through the calls.
    unsafe {
        if let Ok(window) = FindWindowExW(None, None, PCWSTR::null(), &title) {
            GetWindowThreadProcessId(window, Some(&raw mut process));
        }
    }
    process
}

#[test]
#[ignore = "live: opens the folder dialog on a disposable Windows desktop"]
fn the_chooser_belongs_to_preferences_and_not_to_another_program() {
    wait_for_clear_desktop();
    let ((preferences, choice), owner) = answer_dialog(
        || {
            // SAFETY: the class is one of the system, and the title lives through the call.
            let preferences = unsafe {
                CreateWindowExW(
                    Default::default(),
                    w!("STATIC"),
                    &HSTRING::from(ICED_PANE_TITLE),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    100,
                    100,
                    400,
                    300,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .expect("a window of this process");
            let _other = OtherProgram::open();
            (preferences.0 as usize, choose_windows(None))
        },
        |dialog| {
            // SAFETY: a plain query about the live dialog.
            let owner = unsafe { GetWindow(dialog, GW_OWNER) };
            cancel_dialog(dialog);
            owner.map(|owner| owner.0 as usize).ok()
        },
    );
    assert_eq!(owner, Some(preferences), "the owner of the chooser");
    assert!(matches!(choice, FolderChoice::Cancelled), "{choice:?}");
}
