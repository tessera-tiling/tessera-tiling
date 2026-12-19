// SPDX-License-Identifier: GPL-3.0-or-later
//! Process-level OS services: the per-session named mutex that makes the controller a single
//! instance, and the error box of a start that failed, for a process that has no console and no
//! window yet.

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

use crate::error::Win32NativeError;
use crate::util::instance_mutex_name;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW};

/// Claims the mutex `Local\<name>`; `Ok(false)` when another process of this
/// logon session already holds it.
///
/// The winning handle is deliberately never closed: the claim must last as long
/// as the process, and Windows releases the mutex when the process exits.
pub fn claim(name: &str) -> Result<bool, Win32NativeError> {
    acquire(name).map(|held| held.is_some())
}

/// The handle of the mutex this call created, or `None` when it already existed.
fn acquire(name: &str) -> Result<Option<HANDLE>, Win32NativeError> {
    let mutex_name = HSTRING::from(instance_mutex_name(name));
    // SAFETY: `mutex_name` is a valid NUL-terminated wide string that outlives the call.
    let created = unsafe { CreateMutexW(None, false, &mutex_name) };
    // SAFETY: reads the calling thread's last-error value, set by the call above.
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let handle = created?;
    if already_exists {
        // `CreateMutexW` also hands out a handle to the existing mutex, and the object lives as
        // long as any handle does: keeping it would make a relaunching process, which retries
        // while its predecessor exits, keep the mutex alive and refuse itself for good.
        // SAFETY: `handle` came from the call above and is not used again.
        let _ = unsafe { CloseHandle(handle) };
        return Ok(None);
    }
    Ok(Some(handle))
}

/// Shows `text` under `title` in a modal error box with an OK button and returns when it is
/// closed. The box has no owner: the process failed before it had a window.
pub fn show_fatal(title: &str, text: &str) -> Result<(), tessera_ui::FatalAlertError> {
    let title = HSTRING::from(title);
    let text = HSTRING::from(text);
    // SAFETY: both strings are NUL-terminated wide strings that outlive the call, which runs
    // to its end.
    let result =
        unsafe { MessageBoxW(None, &text, &title, MB_OK | MB_ICONERROR | MB_SETFOREGROUND) };
    if result.0 == 0 {
        Err(tessera_ui::FatalAlertError::Failed)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_claim_does_not_keep_the_mutex_alive_for_the_retry() {
        let name = format!("tessera-test-{}", std::process::id());
        let holder = acquire(&name).unwrap().expect("the first claim wins");
        assert!(acquire(&name).unwrap().is_none(), "held by the first claim");
        // SAFETY: `holder` is the live handle returned above and is closed once.
        unsafe { CloseHandle(holder) }.unwrap();
        assert!(
            acquire(&name).unwrap().is_some(),
            "the retry wins once the holder is gone"
        );
    }
}
