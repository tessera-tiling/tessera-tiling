// SPDX-License-Identifier: GPL-3.0-or-later
//! Undo of a setting on the Windows desktop (`tessera_app_test_support::undo_live`): the WinUI
//! window over the real session, driven through UI Automation, with two windows of the test.

use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

use tessera_app_test_support::undo_live::{Desk, GapPage, TITLES, undo_moves_the_windows_back};
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
use windows::core::{HSTRING, PCWSTR};

use crate::common::uia;

/// The number box of the gap, by its accessible name.
const GAP: &str = "Gap size (px)";

/// A window of the test, stopped with it.
pub(super) struct Form(Child);

impl Drop for Form {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(super) fn open_form(title: &str) -> (Form, HWND) {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form; \
         $f.Text = '{title}'; $f.Width = 500; $f.Height = 400; \
         [System.Windows.Forms.Application]::Run($f)"
    );
    let form = Form(
        Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &script])
            .stdout(Stdio::null())
            .spawn()
            .expect("powershell.exe"),
    );
    let name = HSTRING::from(title);
    // SAFETY: plain lookup of a top-level window by its title, which outlives the call.
    let window = uia::wait_until(Duration::from_secs(30), || unsafe {
        FindWindowW(PCWSTR::null(), &name)
            .ok()
            .filter(|window| !window.0.is_null())
    })
    .unwrap_or_else(|| panic!("the window {title} never appeared"));
    (form, window)
}

pub(super) fn frame(window: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    // SAFETY: a plain read of the rectangle of a window of this test.
    unsafe { GetWindowRect(window, &raw mut rect) }.ok()?;
    Rect::new(
        rect.left,
        rect.top,
        u32::try_from(rect.right - rect.left).ok()?,
        u32::try_from(rect.bottom - rect.top).ok()?,
    )
}

/// The controls of the WinUI window, by their accessible names.
struct WinUiPage {
    undo: String,
}

impl GapPage for WinUiPage {
    fn set_gap(&self, pixels: u32) -> bool {
        uia::process_window()
            .is_some_and(|window| uia::set_named_number(window, GAP, f64::from(pixels)))
    }

    fn shown_gap(&self) -> Option<u32> {
        uia::named_number(uia::process_window()?, GAP, false).map(|value| value.round() as u32)
    }

    fn offers_undo(&self) -> bool {
        uia::process_window().is_some_and(|window| uia::has_named_element(window, &self.undo))
    }

    fn focus_undo(&self) -> bool {
        uia::process_window()
            .and_then(|window| {
                uia::with_uia(window, |automation, root| {
                    // SAFETY: one focus call on a live element of the UI Automation tree.
                    unsafe { uia::named_element(automation, root, &self.undo)?.SetFocus() }
                })
            })
            .is_some()
    }

    fn press_undo(&self) -> bool {
        uia::process_window().is_some_and(|window| uia::invoke_named(window, &self.undo))
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn windows_undo_of_the_gap_moves_the_windows_back() {
    let _live = uia::live_window();
    let forms = TITLES.map(open_form);
    let windows: Vec<HWND> = forms.iter().map(|(_, window)| *window).collect();
    let page = WinUiPage {
        undo: Localizer::with_locale("en").text("ui-toast-undo"),
    };
    let desk = Desk::live().expect("the Windows session");
    let result = undo_moves_the_windows_back(
        Rc::new(Win32RuntimeAdapter::new()),
        &desk,
        page,
        move || windows.iter().map(|window| frame(*window)).collect(),
    );
    drop(forms);
    assert_eq!(result, Ok(()));
}
