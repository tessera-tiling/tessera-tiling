// SPDX-License-Identifier: GPL-3.0-or-later
//! A window of another process that stands in front of the window under test.

use std::time::Duration;

use tessera_app_test_support::live_client::{Client, spawn};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::{HSTRING, PCWSTR};

use crate::common::uia;

/// Dropping it closes the window.
pub struct Witness {
    window: HWND,
    _client: Client,
}

impl Witness {
    /// Opens the window and waits until it is the foreground window.
    pub fn in_front() -> Self {
        let title = format!("Tessera witness {}", std::process::id());
        let client = spawn(&std::env::temp_dir(), &title, false).expect("PowerShell starts");
        let name = HSTRING::from(title.as_str());
        let window = uia::wait_until(Duration::from_secs(60), || {
            // SAFETY: plain queries; the title lives through the call.
            unsafe { FindWindowW(PCWSTR::null(), &name) }
                .ok()
                // SAFETY: a plain query about the window just found.
                .filter(|&window| unsafe { IsWindowVisible(window) }.as_bool())
        })
        .expect("the window of the other process appears");
        let mut owner = 0;
        // SAFETY: a plain query into a local.
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut owner)) };
        assert_eq!(owner, client.0.id(), "the window is of the other process");
        assert!(
            uia::bring_to_foreground(window),
            "the window of the other process takes the foreground"
        );
        Self {
            window,
            _client: client,
        }
    }

    pub fn is_in_front(&self) -> bool {
        // SAFETY: reads the foreground window.
        unsafe { GetForegroundWindow() == self.window }
    }
}
