// SPDX-License-Identifier: GPL-3.0-or-later
//! While a recorder listens, Win+arrow never reaches WinUI: the shell snaps the window first.
//! A low-level hook swallows that press and posts it through the component completion, which
//! is `Send`. The hook can run on a thread other than the one that installed it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tessera_ui::preferences::chord::ChordMods;
use tessera_ui_platform_windows::Win32KeyEvent;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HHOOK, KBDLLHOOKSTRUCT, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WM_KEYDOWN, WM_SYSKEYDOWN,
};
use windows_reactor::{ComponentCompletion, InputModifiers, KeyEventInfo};

use super::Message;

/// Set when this hook swallows a Win key-down. `GetAsyncKeyState` does not see a key the hook ate.
static WIN_DOWN: AtomicBool = AtomicBool::new(false);

struct Armed {
    completion: ComponentCompletion<Message>,
    seen: Arc<AtomicBool>,
    hook: HHOOK,
}

// `completion` and `seen` are `Send`. The handle is only unhooked on the installing thread.
// SAFETY: `hook` is an opaque `HHOOK` and is never dereferenced.
unsafe impl Send for Armed {}

static HOOK: Mutex<Option<Armed>> = Mutex::new(None);

/// Starts swallowing Win chords, or points the installed hook at the current recorder.
pub(super) fn install(completion: ComponentCompletion<Message>, seen: Arc<AtomicBool>) {
    let mut hook = HOOK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(armed) = hook.as_mut() {
        armed.completion = completion;
        armed.seen = seen;
        return;
    }
    // SAFETY: `on_key` only locks `HOOK`, which outlives the hook until `uninstall`.
    let Ok(handle) = (unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0) }) else {
        return;
    };
    *hook = Some(Armed {
        completion,
        seen,
        hook: handle,
    });
}

/// Drops the hook when no recorder is listening.
pub(super) fn uninstall() {
    let mut hook = HOOK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(armed) = hook.take() {
        // SAFETY: `armed.hook` is the handle `install` set.
        let _ = unsafe { UnhookWindowsHookEx(armed.hook) };
    }
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        // SAFETY: a negative code must be passed on unchanged.
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }
    // SAFETY: for `WH_KEYBOARD_LL`, `lparam` is a `KBDLLHOOKSTRUCT` alive for this call.
    let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
    let down = wparam.0 == WM_KEYDOWN as usize || wparam.0 == WM_SYSKEYDOWN as usize;
    let win = key.vkCode == VK_LWIN.0 as u32 || key.vkCode == VK_RWIN.0 as u32;
    if win {
        WIN_DOWN.store(down, Ordering::Relaxed);
    }
    let logo_held = win || WIN_DOWN.load(Ordering::Relaxed) || held(VK_LWIN.0) || held(VK_RWIN.0);
    if !win && !logo_held {
        // SAFETY: this key is not a Win chord, so the chain keeps it.
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }
    let event = Win32KeyEvent {
        virtual_key: key.vkCode,
        mods: ChordMods {
            control: held(VK_CONTROL.0),
            alt: held(VK_MENU.0),
            shift: held(VK_SHIFT.0),
            super_key: logo_held || win,
        },
        pressed: down,
    };
    let mut hook = HOOK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(armed) = hook.as_mut() else {
        drop(hook);
        // SAFETY: no recorder is listening, so the chain keeps the key.
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    };
    armed.seen.store(true, Ordering::Relaxed);
    let sent = armed
        .completion
        .clone()
        .complete(Message::ShellChord(event));
    let handle = armed.hook;
    drop(hook);
    if sent {
        LRESULT(1)
    } else {
        // SAFETY: the recorder did not take the message, so the chain keeps the key.
        unsafe { CallNextHookEx(Some(handle), code, wparam, lparam) }
    }
}

fn held(vk: u16) -> bool {
    // SAFETY: a state query of one virtual key.
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

/// The WinUI key press as the core's translator reads it.
pub(super) fn key_event(info: &KeyEventInfo, pressed: bool) -> Win32KeyEvent {
    Win32KeyEvent {
        virtual_key: info.key.0,
        mods: ChordMods {
            control: info.modifiers.contains(InputModifiers::CONTROL),
            alt: info.modifiers.contains(InputModifiers::ALT),
            shift: info.modifiers.contains(InputModifiers::SHIFT),
            super_key: info.modifiers.contains(InputModifiers::WINDOWS),
        },
        pressed,
    }
}
