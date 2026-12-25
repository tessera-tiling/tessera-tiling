// SPDX-License-Identifier: GPL-3.0-or-later
//! Keeps a press on a card from activating it, despite `WS_EX_NOACTIVATE`. The window of the
//! iced card answers `WM_MOUSEACTIVATE` with `MA_ACTIVATE`, so a subclass answers for it. WinUI
//! gets no such message and focuses its input island, which a CBT hook of the window's own
//! thread refuses. The hook alone would take the click from the iced card.

use std::cell::{OnceCell, RefCell};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GA_ROOT, GetAncestor, GetCursorPos, GetWindowRect, HCBT_ACTIVATE,
    HCBT_SETFOCUS, HHOOK, IsWindow, MA_NOACTIVATE, SetWindowsHookExW, WH_CBT, WM_MOUSEACTIVATE,
    WM_NCDESTROY,
};

thread_local! {
    /// The card windows of this thread.
    static CARDS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    static HOOK: OnceCell<Option<HHOOK>> = const { OnceCell::new() };
}

/// Refuses activation and focus to `card` while the pointer is on it, on the thread that owns it.
pub fn keep_inactive_under_pointer(card: HWND) {
    CARDS.with_borrow_mut(|cards| {
        // SAFETY: a query that accepts any handle value.
        cards.retain(|&old| unsafe { IsWindow(Some(HWND(old as *mut _))) }.as_bool());
        if !cards.contains(&(card.0 as isize)) {
            cards.push(card.0 as isize);
        }
    });
    // SAFETY: a window of this thread and a static procedure that removes itself with it.
    if !unsafe { SetWindowSubclass(card, Some(answer), 1, 0) }.as_bool() {
        tracing::warn!("a press on the card takes the focus");
    }
    HOOK.with(|hook| {
        hook.get_or_init(|| {
            // SAFETY: a hook of this thread alone with a static procedure; the system removes it
            // when the thread ends.
            unsafe { SetWindowsHookExW(WH_CBT, Some(veto), None, GetCurrentThreadId()) }
                .inspect_err(|error| tracing::warn!(%error, "a press on the card takes the focus"))
                .ok()
        });
    });
}

/// Whether the pointer stands on `window`, as it does for a press. A screen reader that focuses
/// the card leaves the pointer elsewhere and is not refused.
fn pointed_at(window: HWND) -> bool {
    let (mut at, mut area) = (POINT::default(), RECT::default());
    // SAFETY: both are live out-parameters.
    let read = unsafe {
        GetCursorPos(&raw mut at).is_ok() && GetWindowRect(window, &raw mut area).is_ok()
    };
    read && (area.left..area.right).contains(&at.x) && (area.top..area.bottom).contains(&at.y)
}

unsafe extern "system" fn answer(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // Only a pointer sends this message.
    if message == WM_MOUSEACTIVATE && !tessera_ui::card_may_take_focus(true) {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    if message == WM_NCDESTROY {
        // SAFETY: the subclass registered with this procedure and id.
        let _ = unsafe { RemoveWindowSubclass(window, Some(answer), id) };
    }
    // SAFETY: the arguments the system passed in.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

unsafe extern "system" fn veto(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if matches!(code as u32, HCBT_ACTIVATE | HCBT_SETFOCUS) {
        // SAFETY: a query on the window that is about to be activated or focused, if any.
        let root = unsafe { GetAncestor(HWND(wparam.0 as *mut _), GA_ROOT) };
        if !root.is_invalid()
            && CARDS.with_borrow(|cards| cards.contains(&(root.0 as isize)))
            && !tessera_ui::card_may_take_focus(pointed_at(root))
        {
            return LRESULT(1);
        }
    }
    // SAFETY: the arguments the system passed in.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetActiveWindow, GetFocus, SetActiveWindow, SetFocus,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetCursorPos, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
        SWP_NOZORDER, SendMessageW, SetWindowPos, WINDOW_EX_STYLE, WM_MOUSEACTIVATE, WS_POPUP,
    };
    use windows::core::w;

    #[test]
    #[ignore = "needs an interactive desktop: it reads the pointer"]
    fn a_card_is_not_activated_while_the_pointer_is_on_it() {
        let mut at = POINT::default();
        // SAFETY: a live out-parameter.
        unsafe { GetCursorPos(&raw mut at) }.expect("an interactive desktop");
        let window = |left, top| {
            // SAFETY: a hidden window of a system class, destroyed below.
            unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!(""),
                    WS_POPUP,
                    left,
                    top,
                    10,
                    10,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .expect("a window")
        };
        // The windows are placed around the pointer, which the test does not move.
        let (other, card) = (window(at.x + 100, at.y), window(at.x - 5, at.y - 5));
        super::keep_inactive_under_pointer(card);
        // A second card does not take the protection from the first one.
        let second = window(at.x + 300, at.y);
        super::keep_inactive_under_pointer(second);
        // SAFETY: both windows are live and belong to this thread.
        unsafe {
            assert_eq!(
                SendMessageW(card, WM_MOUSEACTIVATE, None, None).0,
                MA_NOACTIVATE as isize,
                "a click is delivered without activation"
            );
            let _ = SetActiveWindow(other);
            assert_eq!(
                GetActiveWindow(),
                other,
                "another window is activated as usual"
            );
            let _ = SetActiveWindow(card);
            assert_eq!(GetActiveWindow(), other, "not by a press");
            let _ = SetFocus(Some(card));
            assert_ne!(GetFocus(), card);
            SetWindowPos(
                card,
                None,
                at.x + 200,
                at.y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .expect("the card moves away");
            let _ = SetActiveWindow(card);
            assert_eq!(GetActiveWindow(), card, "a screen reader still reaches it");
            let _ = DestroyWindow(card);
            let _ = DestroyWindow(other);
            let _ = DestroyWindow(second);
        }
    }
}
