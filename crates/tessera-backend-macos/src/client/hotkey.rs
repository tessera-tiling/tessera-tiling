// SPDX-License-Identifier: GPL-3.0-or-later
//! Carbon `RegisterEventHotKey`: public API, no TCC grant.
//!
//! One `kEventHotKeyPressed` handler is installed on the application event target the first
//! time a chord registers; it routes the pressed id to the sink registered under it. Carbon
//! delivers hotkey events on the main run loop (the AppKit loop the app already runs), so a
//! process without a running main loop registers fine but is never called back.
//! Registration uses options `0`, never `kEventHotKeyExclusive`: Tessera takes no chord
//! another process holds exclusively, and the OS does not report chords other processes hold
//! non-exclusively, so only same-process duplicates surface as [`HotkeyError::Taken`].
#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};

use crate::error::lock;
use crate::hotkeys::{HotkeyError, HotkeyRegistration, HotkeyRegistrationHandle, HotkeySink};

type OsStatus = i32;
type EventRef = *mut c_void;
type EventHotKeyRef = *mut c_void;

const NO_ERR: OsStatus = 0;
/// `eventHotKeyExistsErr`, `CarbonEventsCore.h`.
const EVENT_HOT_KEY_EXISTS_ERR: OsStatus = -9878;
/// `kEventClassKeyboard` = 'keyb'.
const EVENT_CLASS_KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
/// `kEventHotKeyPressed`.
const EVENT_HOT_KEY_PRESSED: u32 = 5;
/// `kEventParamDirectObject` = '----'.
const EVENT_PARAM_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
/// `typeEventHotKeyID` = 'hkid'.
const TYPE_EVENT_HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
/// Signature of every Tessera hotkey ('tssr'); only used to fill `EventHotKeyID`.
const SIGNATURE: u32 = u32::from_be_bytes(*b"tssr");

#[repr(C)]
#[derive(Clone, Copy)]
struct EventHotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventTypeSpec {
    event_class: u32,
    event_kind: u32,
}

type EventHandler =
    extern "C" fn(call_ref: *mut c_void, event: EventRef, user_data: *mut c_void) -> OsStatus;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: EventHandler,
        num_types: usize,
        list: *const EventTypeSpec,
        user_data: *mut c_void,
        out_ref: *mut *mut c_void,
    ) -> OsStatus;
    fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        id: EventHotKeyId,
        target: *mut c_void,
        options: u32,
        out_ref: *mut EventHotKeyRef,
    ) -> OsStatus;
    fn UnregisterEventHotKey(hot_key: EventHotKeyRef) -> OsStatus;
    fn GetEventParameter(
        event: EventRef,
        name: u32,
        desired_type: u32,
        actual_type: *mut u32,
        buffer_size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> OsStatus;
}

static NEXT_ID: AtomicU32 = AtomicU32::new(1);

static SINKS: LazyLock<Mutex<HashMap<u32, HotkeySink>>> = LazyLock::new(Mutex::default);

extern "C" fn on_hot_key_pressed(
    _call_ref: *mut c_void,
    event: EventRef,
    _user_data: *mut c_void,
) -> OsStatus {
    let mut id = EventHotKeyId {
        signature: 0,
        id: 0,
    };
    // SAFETY: `event` is the live event Carbon passed in; `id` is a writable `EventHotKeyID`
    // of the exact size asked for.
    let status = unsafe {
        GetEventParameter(
            event,
            EVENT_PARAM_DIRECT_OBJECT,
            TYPE_EVENT_HOT_KEY_ID,
            std::ptr::null_mut(),
            size_of::<EventHotKeyId>(),
            std::ptr::null_mut(),
            (&raw mut id).cast(),
        )
    };
    if status == NO_ERR && id.signature == SIGNATURE {
        // Cloned out so the sink runs without the lock held.
        let sink = lock(&SINKS).get(&id.id).cloned();
        if let Some(sink) = sink {
            sink();
        }
    }
    NO_ERR
}

/// Installs the process-wide handler once; its failure is remembered and reported every time.
fn ensure_handler() -> Result<(), HotkeyError> {
    static INSTALLED: LazyLock<OsStatus> = LazyLock::new(|| {
        let spec = EventTypeSpec {
            event_class: EVENT_CLASS_KEYBOARD,
            event_kind: EVENT_HOT_KEY_PRESSED,
        };
        // SAFETY: `spec` outlives the call (Carbon copies it); the handler is a `'static`
        // function and takes no user data; the handler ref is not needed (never removed).
        unsafe {
            InstallEventHandler(
                GetApplicationEventTarget(),
                on_hot_key_pressed,
                1,
                &spec,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        }
    });
    let status = *INSTALLED;
    if status == NO_ERR {
        Ok(())
    } else {
        Err(HotkeyError::Failed(status))
    }
}

/// One live `EventHotKeyRef`; dropping it unregisters the chord and forgets its sink.
struct Registered {
    id: u32,
    hot_key: EventHotKeyRef,
}

// SAFETY: `EventHotKeyRef` is an opaque token Carbon accepts from any thread; it is only
// used to unregister, once, in `drop`.
unsafe impl Send for Registered {}
// SAFETY: as for `Send`; the token is never dereferenced, only handed back to Carbon.
unsafe impl Sync for Registered {}

impl Registered {
    fn unregister_internal(&mut self) -> Result<(), HotkeyError> {
        if self.hot_key.is_null() {
            return Ok(());
        }
        // SAFETY: `hot_key` came from a successful `RegisterEventHotKey` and is released once.
        let status = unsafe { UnregisterEventHotKey(self.hot_key) };
        if status != NO_ERR {
            // Still live in Carbon: keep the token and the sink so a retry, or `Drop`, can
            // release it, and a press still reaches its sink meanwhile.
            return Err(HotkeyError::Failed(status));
        }
        self.hot_key = std::ptr::null_mut();
        lock(&SINKS).remove(&self.id);
        Ok(())
    }
}

impl HotkeyRegistrationHandle for Registered {
    fn unregister(&mut self) -> Result<(), HotkeyError> {
        self.unregister_internal()
    }
}

impl Drop for Registered {
    fn drop(&mut self) {
        if let Err(e) = self.unregister_internal() {
            tessera_backend::trace::log_lost_integration(
                crate::adapter::MACOS_SLUG,
                &format_args!("UnregisterEventHotKey failed on drop error={}", e),
            );
        }
    }
}

/// Registers `key_code` + `modifiers` and calls `sink` on every press until dropped.
pub fn register(
    key_code: u32,
    modifiers: u32,
    sink: HotkeySink,
) -> Result<HotkeyRegistration, HotkeyError> {
    ensure_handler()?;
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    // The sink is in place before the chord goes live, so no press is dropped.
    lock(&SINKS).insert(id, sink);
    let mut hot_key: EventHotKeyRef = std::ptr::null_mut();
    // SAFETY: plain value arguments plus a writable out-pointer; the target is the
    // application event target the handler is installed on.
    let status = unsafe {
        RegisterEventHotKey(
            key_code,
            modifiers,
            EventHotKeyId {
                signature: SIGNATURE,
                id,
            },
            GetApplicationEventTarget(),
            0,
            &mut hot_key,
        )
    };
    if status == NO_ERR && !hot_key.is_null() {
        return Ok(HotkeyRegistration::new(Registered { id, hot_key }));
    }
    lock(&SINKS).remove(&id);
    Err(if status == EVENT_HOT_KEY_EXISTS_ERR {
        HotkeyError::Taken
    } else {
        HotkeyError::Failed(status)
    })
}
