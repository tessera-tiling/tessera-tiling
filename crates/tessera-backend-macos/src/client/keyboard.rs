// SPDX-License-Identifier: GPL-3.0-or-later
//! Carbon `CopySymbolicHotKeys` and the Text Input Source layout: public HIToolbox API, no
//! TCC grant.
//!
//! - [`system_hotkeys`] lists the chords the OS reserves for its shortcuts (Spotlight, Mission
//!   Control, screenshots, ...). The entries carry a key code, a modifier mask and an enabled
//!   flag, never an id or an owner.
//! - [`keyboard_layout`] asks what the active layout types (`UCKeyTranslate` over the
//!   `kTISPropertyUnicodeKeyLayoutData` of `TISCopyCurrentKeyboardLayoutInputSource`).
//!   Text Input Sources must be called from the main thread; elsewhere the layout is `None`.
//! - [`watch_layout`] calls a sink when the selected input source changes
//!   (`kTISNotifySelectedKeyboardInputSourceChanged`, a distributed notification delivered
//!   on the run loop of the registering thread).
//!
//! UNRUN in CI: the values depend on the host's settings; the pure resolution is tested in
//! [`crate::hotkeys`].
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr;

use objc2::MainThreadMarker;

use crate::client::AxObservation;
use crate::hotkeys::{HotkeySink, KeyboardLayout, SystemHotkey};

type CfRef = *const c_void;
type OsStatus = i32;

/// `kCFNumberSInt64Type`.
const CF_NUMBER_SINT64_TYPE: isize = 4;
/// `CFNotificationSuspensionBehaviorDeliverImmediately`.
const SUSPENSION_DELIVER_IMMEDIATELY: isize = 4;
/// `kCFStringEncodingUTF8`.
const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
/// `kUCKeyTranslateNoDeadKeysMask`.
const NO_DEAD_KEYS: u32 = 1;
/// `(shiftKey >> 8) & 0xFF`, the modifier layout `UCKeyTranslate` takes.
const UC_SHIFT: u32 = 2;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(cf: CfRef);
    fn CFArrayGetCount(array: CfRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CfRef, index: isize) -> CfRef;
    fn CFDictionaryGetValue(dict: CfRef, key: CfRef) -> CfRef;
    fn CFNumberGetValue(number: CfRef, kind: isize, out: *mut i64) -> u8;
    fn CFBooleanGetValue(boolean: CfRef) -> u8;
    fn CFDataGetBytePtr(data: CfRef) -> *const u8;
    fn CFStringCreateWithCString(
        alloc: CfRef,
        text: *const std::ffi::c_char,
        encoding: u32,
    ) -> CfRef;
    fn CFNotificationCenterGetDistributedCenter() -> CfRef;
    fn CFNotificationCenterAddObserver(
        center: CfRef,
        observer: CfRef,
        callback: extern "C" fn(CfRef, *mut c_void, CfRef, CfRef, CfRef),
        name: CfRef,
        object: CfRef,
        suspension: isize,
    );
    fn CFNotificationCenterRemoveObserver(
        center: CfRef,
        observer: CfRef,
        name: CfRef,
        object: CfRef,
    );
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: CfRef;
    static kTISNotifySelectedKeyboardInputSourceChanged: CfRef;

    fn CopySymbolicHotKeys(out: *mut CfRef) -> OsStatus;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> CfRef;
    fn TISGetInputSourceProperty(source: CfRef, key: CfRef) -> CfRef;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const u8,
        virtual_key: u16,
        action: u16,
        modifier_state: u32,
        keyboard_type: u32,
        options: u32,
        dead_key_state: *mut u32,
        max_len: usize,
        actual_len: *mut usize,
        buffer: *mut u16,
    ) -> OsStatus;
}

/// A new CFString the caller releases.
///
/// # Safety
/// Plain CoreFoundation call; the result is owned by the caller.
unsafe fn cf_string(text: &std::ffi::CStr) -> CfRef {
    // SAFETY: `text` is NUL terminated; a null allocator is the default one.
    unsafe { CFStringCreateWithCString(ptr::null(), text.as_ptr(), CF_STRING_ENCODING_UTF8) }
}

/// The enabled symbolic hotkeys; `None` when the OS refuses to list them.
pub fn system_hotkeys() -> Option<Vec<SystemHotkey>> {
    let mut array: CfRef = ptr::null();
    // SAFETY: `array` is a valid out-pointer; on success it is a CFArray owned by us.
    if unsafe { CopySymbolicHotKeys(&raw mut array) } != 0 || array.is_null() {
        return None;
    }
    let mut found = Vec::new();
    // SAFETY: `array` is a live CFArray of CFDictionary entries; the key statics are valid
    // CFStrings; every value read is checked for null and type-matches the documented entry.
    unsafe {
        // `kHISymbolicHotKey*` are macros for these literals, not linkable symbols.
        let code_key = cf_string(c"kHISymbolicHotKeyCode");
        let modifiers_key = cf_string(c"kHISymbolicHotKeyModifiers");
        let enabled_key = cf_string(c"kHISymbolicHotKeyEnabled");
        for index in 0..CFArrayGetCount(array) {
            let entry = CFArrayGetValueAtIndex(array, index);
            let number = |key: CfRef| {
                let value = CFDictionaryGetValue(entry, key);
                let mut out = 0i64;
                (!value.is_null()
                    && CFNumberGetValue(value, CF_NUMBER_SINT64_TYPE, &raw mut out) != 0)
                    .then_some(out)
            };
            let enabled = CFDictionaryGetValue(entry, enabled_key);
            if enabled.is_null() || CFBooleanGetValue(enabled) == 0 {
                continue;
            }
            if let (Some(code), Some(modifiers)) = (number(code_key), number(modifiers_key))
                && let (Ok(code), Ok(modifiers)) = (u32::try_from(code), u32::try_from(modifiers))
                // 0xFFFF marks an entry without a key (a modifier-only shortcut).
                && code != 0xFFFF
            {
                found.push(SystemHotkey::new(code, modifiers));
            }
        }
        for key in [code_key, modifiers_key, enabled_key] {
            CFRelease(key);
        }
        CFRelease(array);
    }
    tessera_backend::facets::normalize_reserved_shortcuts(&mut found, |h| {
        (h.key_code, h.modifiers)
    });
    Some(found)
}

/// The active layout; `None` off the main thread or when it carries no `uchr` data (an
/// input method that is not a keyboard layout).
pub fn keyboard_layout() -> Option<KeyboardLayout> {
    // TIS crashes the process when called off the main thread on current macOS.
    MainThreadMarker::new()?;
    // SAFETY: main thread; the source is released below and `uchr` is read while it lives.
    unsafe {
        let source = TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return None;
        }
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        let layout = (!data.is_null()).then(|| {
            let uchr = CFDataGetBytePtr(data);
            let keyboard_type = u32::from(LMGetKbdType());
            KeyboardLayout::from_translations(|code, shift| {
                let mut dead = 0u32;
                let mut buffer = [0u16; 4];
                let mut len = 0usize;
                let status = UCKeyTranslate(
                    uchr,
                    u16::try_from(code).ok()?,
                    0,
                    if shift { UC_SHIFT } else { 0 },
                    keyboard_type,
                    NO_DEAD_KEYS,
                    &raw mut dead,
                    buffer.len(),
                    &raw mut len,
                    buffer.as_mut_ptr(),
                );
                (status == 0 && len == 1)
                    .then(|| char::from_u32(u32::from(buffer[0])))
                    .flatten()
            })
        });
        CFRelease(source);
        layout
    }
}

struct LayoutWatch {
    sink: *mut HotkeySink,
}

// SAFETY: the sink pointer is only read by the notification callback and freed in `Drop`
// after the observer is removed; `HotkeySink` is `Send + Sync`.
unsafe impl Send for LayoutWatch {}
// SAFETY: as for `Send`; nothing is mutated through a shared reference.
unsafe impl Sync for LayoutWatch {}

extern "C" fn on_layout_changed(
    _center: CfRef,
    observer: *mut c_void,
    _name: CfRef,
    _object: CfRef,
    _info: CfRef,
) {
    // SAFETY: `observer` is the `Box<HotkeySink>` of a live `LayoutWatch`, freed only after
    // the observer is removed.
    let sink = unsafe { &*observer.cast::<HotkeySink>() };
    sink();
}

impl Drop for LayoutWatch {
    fn drop(&mut self) {
        // SAFETY: same center, observer and name as at registration; the box is freed after.
        unsafe {
            CFNotificationCenterRemoveObserver(
                CFNotificationCenterGetDistributedCenter(),
                self.sink.cast(),
                kTISNotifySelectedKeyboardInputSourceChanged,
                ptr::null(),
            );
            drop(Box::from_raw(self.sink));
        }
    }
}

/// Calls `sink` on every input source change, on the run loop of the calling thread.
pub fn watch_layout(sink: HotkeySink) -> AxObservation {
    let sink = Box::into_raw(Box::new(sink));
    // SAFETY: the callback matches the signature; `sink` outlives the observer (see `Drop`).
    unsafe {
        CFNotificationCenterAddObserver(
            CFNotificationCenterGetDistributedCenter(),
            sink.cast(),
            on_layout_changed,
            kTISNotifySelectedKeyboardInputSourceChanged,
            ptr::null(),
            SUSPENSION_DELIVER_IMMEDIATELY,
        );
    }
    Box::new(LayoutWatch { sink })
}
