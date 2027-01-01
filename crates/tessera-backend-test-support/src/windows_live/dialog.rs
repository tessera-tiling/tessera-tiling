// SPDX-License-Identifier: GPL-3.0-or-later
//! A modal dialog of this process that one thread opens and a second one answers.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, IDCANCEL, IsWindowVisible, PostMessageW,
    WM_COMMAND,
};
use windows::core::BOOL;

const POLL: Duration = Duration::from_millis(50);
/// How long an answered dialog may take to close.
const CLOSING: Duration = Duration::from_secs(10);

/// Runs `open`, which returns after its dialog closes, and gives that dialog to `answer` on a
/// second thread. No dialog of this process stays open, also when `answer` fails. A second
/// dialog, and an answer that leaves the first one open, are failures.
pub fn answer_dialog<R, T: Send>(
    open: impl FnOnce() -> R,
    answer: impl FnOnce(HWND) -> T + Send,
) -> (R, T) {
    let thread = std::thread::current();
    crate::live_session::needs_disposable_desktop(thread.name().unwrap_or("answer_dialog"));
    let returned = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let answered = scope.spawn(|| answer_and_close(&returned, answer));
        let opened = catch_unwind(AssertUnwindSafe(open));
        returned.store(true, Ordering::SeqCst);
        let answered = answered.join();
        (
            opened.unwrap_or_else(|panic| resume_unwind(panic)),
            answered.unwrap_or_else(|panic| resume_unwind(panic)),
        )
    })
}

fn answer_and_close<T>(returned: &AtomicBool, answer: impl FnOnce(HWND) -> T) -> T {
    let first = loop {
        if let Some(dialog) = uppermost_dialog() {
            break dialog;
        }
        assert!(
            !returned.load(Ordering::SeqCst),
            "the call returned and no dialog was seen"
        );
        std::thread::sleep(POLL);
    };
    let answered = catch_unwind(AssertUnwindSafe(|| answer(first)));
    let since = Instant::now();
    let (mut stayed, mut second) = (false, false);
    while !returned.load(Ordering::SeqCst) {
        // A message box over the chooser is the uppermost one, and blocks the chooser.
        if let Some(dialog) = uppermost_dialog() {
            let late = since.elapsed() > CLOSING;
            second |= dialog != first;
            stayed |= dialog == first && late;
            if dialog != first || late || answered.is_err() {
                cancel_dialog(dialog);
            }
        }
        std::thread::sleep(POLL);
    }
    let answer = answered.unwrap_or_else(|panic| resume_unwind(panic));
    assert!(!second, "a second dialog opened");
    assert!(!stayed, "the dialog stayed open after its answer");
    answer
}

/// Presses Cancel in `dialog` without waiting for it.
pub fn cancel_dialog(dialog: HWND) {
    let cancel = WPARAM(IDCANCEL.0 as usize);
    // SAFETY: plain data, posted to a dialog of this process; a closed one only makes it fail.
    let _ = unsafe { PostMessageW(Some(dialog), WM_COMMAND, cancel, LPARAM(0)) };
}

/// The visible dialog of this process that is above the others.
fn uppermost_dialog() -> Option<HWND> {
    unsafe extern "system" fn find(window: HWND, param: LPARAM) -> BOOL {
        let mut process = 0;
        let mut class = [0; 16];
        // SAFETY: plain queries about `window` into local buffers.
        let (visible, length) = unsafe {
            GetWindowThreadProcessId(window, Some(&raw mut process));
            (
                IsWindowVisible(window).as_bool(),
                GetClassNameW(window, &mut class).max(0) as usize,
            )
        };
        let dialog = visible
            && process == std::process::id()
            && String::from_utf16_lossy(&class[..length]) == "#32770";
        if dialog {
            // SAFETY: `param` carries the `Option<HWND>` below, which lives through the call.
            unsafe { *(param.0 as *mut Option<HWND>) = Some(window) };
        }
        BOOL::from(!dialog)
    }
    let mut found: Option<HWND> = None;
    // SAFETY: `find` stores one handle in `found`. A walk that it stops counts as an error.
    let _ = unsafe { EnumWindows(Some(find), LPARAM((&raw mut found) as isize)) };
    found
}
