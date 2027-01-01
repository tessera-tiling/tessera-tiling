// SPDX-License-Identifier: GPL-3.0-or-later
//! Live: the owner of the folder chooser on Windows.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use tessera_ui::application::ICED_PANE_TITLE;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::windows_live::{answer_dialog, cancel_dialog, wait_for_clear_desktop};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, FindWindowExW, GW_OWNER, GetMessageW, GetWindow,
    GetWindowThreadProcessId, MSG, WINDOW_EX_STYLE, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::*;

/// Set in the second process of the test, which only shows a window.
const OTHER_PROGRAM: &str = "TESSERA_TEST_OTHER_PROGRAM";

/// The test program once more, with a window that has the title of Preferences and stays above.
struct OtherProgram(Child);

impl OtherProgram {
    fn open() -> Self {
        let test = std::thread::current();
        let mut child = Command::new(std::env::current_exe().expect("the test program"))
            .args(["--exact", "--ignored", "--nocapture"])
            .arg(test.name().expect("the name of the test"))
            .env(OTHER_PROGRAM, "1")
            .stdout(Stdio::piped())
            .spawn()
            .expect("the second process starts");
        let output = child.stdout.take().expect("the output is piped");
        let other = Self(child);
        let shown = BufReader::new(output)
            .lines()
            .map_while(Result::ok)
            .any(|line| line.ends_with("shown"));
        assert!(shown, "the other window opens");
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

/// Shows the window of the second process until the first one ends this process.
fn be_the_other_program() {
    window(WS_EX_TOPMOST);
    println!("shown");
    let mut message = MSG::default();
    // SAFETY: `message` lives through the calls and is filled before it is dispatched.
    unsafe {
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
}

fn window(style: WINDOW_EX_STYLE) -> HWND {
    // SAFETY: the class is one of the system, and the title lives through the call.
    unsafe {
        CreateWindowExW(
            style,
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
    .expect("a window")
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
    if std::env::var_os(OTHER_PROGRAM).is_some() {
        return be_the_other_program();
    }
    wait_for_clear_desktop();
    let ((preferences, choice), owner) = answer_dialog(
        || {
            let preferences = window(WINDOW_EX_STYLE::default());
            let _other = OtherProgram::open();
            let found = crate::platform::own_windows(ICED_PANE_TITLE);
            assert_eq!(found, [preferences], "the windows of this process alone");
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
