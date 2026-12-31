// SPDX-License-Identifier: GPL-3.0-or-later
//! Live: the owner of the folder chooser on Windows.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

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
             $form.TopMost = $true; \
             $form.Add_Shown({{ [Console]::WriteLine('shown') }}); [void]$form.ShowDialog()"
        );
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdout(Stdio::piped())
            .spawn()
            .expect("PowerShell starts");
        let output = child.stdout.take().expect("the output is piped");
        let other = Self(child);
        let mut line = String::new();
        BufReader::new(output)
            .read_line(&mut line)
            .expect("PowerShell answers");
        assert_eq!(line.trim(), "shown", "the other window opens");
        assert_eq!(uppermost_process(), other.0.id(), "it is above");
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
