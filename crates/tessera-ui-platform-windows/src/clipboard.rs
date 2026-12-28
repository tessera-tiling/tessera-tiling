// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts text on the system clipboard, for the tray's "Copy report".

use tessera_ui::application::{OPEN_ATTEMPTS, OPEN_RETRY_DELAY};

use crate::error::{NativeFailure, Win32NativeError};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

/// The `CF_UNICODETEXT` clipboard format: NUL-terminated UTF-16 text.
const CF_UNICODETEXT: u32 = 13;

/// Replaces the clipboard content with `text`, owned by `owner`.
///
/// The clipboard is opened with an owner window: with none, `EmptyClipboard`
/// succeeds but leaves the clipboard without an owner, and `SetClipboardData`
/// then fails.
pub fn copy_text(owner: HWND, text: &str) -> Result<(), Win32NativeError> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = std::mem::size_of_val(wide.as_slice());

    open_clipboard(owner)?;
    let copied = fill_clipboard(&wide, bytes);
    // SAFETY: the clipboard was opened by this thread above.
    let closed = unsafe { CloseClipboard() }.map_err(Win32NativeError::from);
    copied.and(closed)
}

/// Opens the clipboard for `owner`, trying again while another process holds it.
fn open_clipboard(owner: HWND) -> Result<(), Win32NativeError> {
    let mut last = None;
    for attempt in 0..OPEN_ATTEMPTS {
        if attempt > 0 {
            std::thread::sleep(OPEN_RETRY_DELAY);
        }
        // SAFETY: `owner` is the live window of this thread's runtime, which
        // becomes the owner of the clipboard content.
        match unsafe { OpenClipboard(Some(owner)) } {
            Ok(()) => return Ok(()),
            Err(error) => last = Some(error),
        }
    }
    Err(last.expect("at least one clipboard open attempt").into())
}

/// Empties the open clipboard and hands it `wide` in a movable block.
fn fill_clipboard(wide: &[u16], bytes: usize) -> Result<(), Win32NativeError> {
    // SAFETY: the clipboard is open on this thread.
    unsafe { EmptyClipboard() }?;
    // SAFETY: `GMEM_MOVEABLE` is the flag `SetClipboardData` requires of the block.
    let block = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) }?;
    if let Err(error) = write_block(block, wide) {
        free(block);
        return Err(error);
    }
    // SAFETY: `block` is a movable global block holding NUL-terminated UTF-16; on success the
    // clipboard owns it and it is not touched again.
    match unsafe { SetClipboardData(CF_UNICODETEXT, Some(HANDLE(block.0))) } {
        Ok(_) => Ok(()),
        Err(error) => {
            free(block);
            Err(error.into())
        }
    }
}

/// Copies `wide` into `block`, which holds at least `wide.len()` code units.
fn write_block(block: HGLOBAL, wide: &[u16]) -> Result<(), Win32NativeError> {
    // SAFETY: `block` is a live movable block of `size_of_val(wide)` bytes.
    let target = unsafe { GlobalLock(block) }.cast::<u16>();
    if target.is_null() {
        return Err(NativeFailure::ClipboardBlockLock.into());
    }
    // SAFETY: `target` points to a locked block of `wide.len()` code units that cannot overlap
    // `wide`, and the block is unlocked right after.
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
        // A zero return with no error only says the lock count reached zero.
        let _ = GlobalUnlock(block);
    }
    Ok(())
}

/// Releases a block the clipboard did not take.
fn free(block: HGLOBAL) {
    // SAFETY: `block` came from `GlobalAlloc` and was not handed to the clipboard.
    let _ = unsafe { GlobalFree(Some(block)) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::Runtime;
    use windows::Win32::System::DataExchange::GetClipboardData;

    /// The clipboard is one per desktop: tests that open it take turns.
    static CLIPBOARD: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Reads `CF_UNICODETEXT` back through the same Win32 calls a consumer makes,
    /// closing the clipboard before any assertion can fail.
    fn read_back(owner: HWND) -> Result<String, String> {
        // SAFETY: the clipboard opens for this thread and every handle below is
        // valid for the duration of this block: the block the clipboard owns is
        // locked only to copy its NUL-terminated UTF-16 out, and the clipboard is
        // closed before the block is unlocked result is returned.
        unsafe {
            OpenClipboard(Some(owner)).map_err(|error| format!("OpenClipboard: {error}"))?;
            let handle = match GetClipboardData(CF_UNICODETEXT) {
                Ok(handle) => handle,
                Err(error) => {
                    let _ = CloseClipboard();
                    return Err(format!("GetClipboardData: {error}"));
                }
            };
            let block = HGLOBAL(handle.0);
            let locked = GlobalLock(block);
            if locked.is_null() {
                let error = std::io::Error::last_os_error();
                let _ = CloseClipboard();
                return Err(format!("GlobalLock: {error}"));
            }
            let mut length = 0;
            while *locked.cast::<u16>().add(length) != 0 {
                length += 1;
            }
            let text = String::from_utf16(std::slice::from_raw_parts(locked.cast::<u16>(), length));
            let _ = GlobalUnlock(block);
            let _ = CloseClipboard();
            text.map_err(|error| format!("UTF-16 decoding: {error}"))
        }
    }

    /// The tray's "Copy report" must survive the read a consumer makes: the same
    /// NUL-terminated UTF-16 (a surrogate pair included) comes back from the clipboard.
    #[test]
    fn the_clipboard_hands_back_the_text_copy_text_put() {
        let _turn = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
        let runtime = Runtime::default();
        let owner = runtime.ensure_window().expect("the runtime window opens");
        let sent = "tessera \u{1F600}";
        copy_text(owner, sent).expect("the clipboard takes the text");
        assert_eq!(
            read_back(owner).as_deref(),
            Ok(sent),
            "the clipboard hands the text back"
        );
    }

    /// A clipboard another thread holds open is refused with the OS error: the failure keeps the OS text
    /// (`Win32NativeError::text`), which the tray shows behind the catalog line `error-ui-clipboard-failed`.
    #[test]
    fn a_clipboard_held_open_elsewhere_is_refused_with_the_os_error() {
        let _turn = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
        let runtime = Runtime::default();
        let owner = runtime.ensure_window().expect("the runtime window opens");
        let (opened, held) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let holder = std::thread::spawn(move || {
            // SAFETY: opens and closes the clipboard on this thread only.
            let open = unsafe { OpenClipboard(None) }.is_ok();
            opened.send(open).expect("the test waits for the holder");
            let _ = released.recv();
            // SAFETY: closes what this thread opened.
            let _ = unsafe { CloseClipboard() };
        });
        assert!(
            held.recv().expect("the holder reports"),
            "the holder opens the clipboard"
        );
        // SAFETY: owner is this thread's live window and the holder has the clipboard open.
        let expected = unsafe { OpenClipboard(Some(owner)) }
            .unwrap_err()
            .to_string();
        let read_error = read_back(owner).unwrap_err();
        let refused = copy_text(owner, "locked");
        release.send(()).expect("the holder waits for the release");
        holder.join().expect("the holder ends");
        assert!(read_error.contains("OpenClipboard"), "{read_error}");
        assert!(read_error.contains(&expected), "{read_error}");
        let error = refused.expect_err("a held clipboard refuses the copy");
        let localizer = tessera_i18n::Localizer::with_locale("pt-BR");
        assert!(!error.text(&localizer).is_empty(), "{error:?}");
    }

    /// With the process out of USER handles, `CreateWindowExW` really fails: the runtime window cannot be made
    /// and `copy_text` names the catalog failure, in Portuguese when the locale is pt-BR.
    #[test]
    fn a_runtime_window_that_cannot_be_created_is_reported_from_the_catalog() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WS_OVERLAPPED,
        };
        let mut hogs = Vec::new();
        // SAFETY: message-only windows of the predefined STATIC class, destroyed below.
        while let Ok(hwnd) = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("STATIC"),
                windows::core::w!(""),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        } {
            hogs.push(hwnd);
            assert!(hogs.len() < 100_000, "the handle quota never ran out");
        }
        let refused = Runtime::default().copy_text("x");
        for hwnd in hogs {
            // SAFETY: each window was created above on this thread.
            let _ = unsafe { DestroyWindow(hwnd) };
        }
        let error = refused.expect_err("no window can be created at the quota");
        let pt = tessera_i18n::Localizer::with_locale("pt-BR");
        let en = tessera_i18n::Localizer::with_locale("en");
        let shown = error.text(&pt);
        assert_eq!(
            shown,
            pt.text(tessera_i18n::ids::ERROR_UI_WIN32_RUNTIME_WINDOW_CREATE)
        );
        assert_ne!(
            shown,
            en.text(tessera_i18n::ids::ERROR_UI_WIN32_RUNTIME_WINDOW_CREATE)
        );
    }
}
