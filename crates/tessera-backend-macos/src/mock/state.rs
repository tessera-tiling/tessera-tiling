// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared state of the mock: windows, displays, hotkeys, sinks and the scripted faults.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::AxError;
use crate::client::{AxDisplaySnapshot, AxSink, AxWindowSnapshot, ScreenWindow};
use crate::hotkeys::{
    HotkeyError, HotkeyRegistrationHandle, HotkeySink, KeyboardLayout, SystemHotkey,
};
use tessera_backend::WindowId;
use tessera_backend::facets::OutputId;
use tessera_core::geometry::{Rect, Rotation};

use super::{AxWriteAction, PARAM_ERR};

#[derive(Debug)]
pub(super) struct MockAxState {
    pub(super) trusted: bool,
    pub(super) displays: Vec<AxDisplaySnapshot>,
    /// How many times `displays` was called, so a test can prove the session caches.
    pub(super) displays_calls: usize,
    /// How many times `windows` was called.
    pub(super) windows_calls: usize,
    /// `windows_calls` by the thread that made them.
    pub(super) windows_calls_by_thread: HashMap<std::thread::ThreadId, usize>,
    pub(super) fail_warp: bool,
    /// `set_focused` sets `AXFocused` only; the frontmost app (`focused`) follows later, as
    /// `NSWorkspace` does once the main run loop turns.
    pub(super) activation_lags: bool,
    /// `set_focused` writes `AXFocused` but the app declines to become frontmost.
    pub(super) activation_refused: bool,
    /// The pid an accepted activation made frontmost (`AXFrontmost`), ahead of `NSWorkspace`.
    pub(super) activated_pid: Option<u32>,
    pub(super) app_focused: HashMap<u32, WindowId>,
    pub(super) focus_identity_fails: bool,
    pub(super) main_query_fails: bool,
    pub(super) windows: HashMap<WindowId, AxWindowSnapshot>,
    pub(super) min_size: HashMap<WindowId, (u32, u32)>,
    pub(super) max_size: HashMap<WindowId, (u32, u32)>,
    /// Per window: how many `window` reads a write waits before it lands, as an
    /// app applying an AX write asynchronously.
    pub(super) lag: HashMap<WindowId, usize>,
    /// Writes not landed yet: the frame they will produce and the reads left.
    pub(super) pending: HashMap<WindowId, (Rect, usize)>,
    /// Reads of each window through `window`, counted before any pending write lands.
    pub(super) window_reads: HashMap<WindowId, usize>,
    pub(super) write_history: Vec<AxWriteAction>,
    pub(super) enhanced_ui: HashMap<WindowId, bool>,
    pub(super) fail_position: Option<AxError>,
    pub(super) fail_size_write: Option<usize>,
    pub(super) size_writes: usize,
    /// Simulates a panic during `set_size` (to test `AXEnhancedUserInterface` restoration).
    pub(super) panic_on_size: bool,
    /// Simulates a failure when restoring `AXEnhancedUserInterface`.
    pub(super) fail_restore_eui: bool,
    /// Simulates a failure when unregistering a Carbon hotkey.
    pub(super) fail_unregister_hotkey: bool,
    /// Whether this mock advertises live AX observation support.
    pub(super) observable: bool,
    pub(super) sink: SinkSlot,
    pub(super) hotkeys: HotkeyBook,
    /// Whether this mock advertises global hotkey support.
    pub(super) hotkeys_supported: bool,
    /// Whether this mock advertises interactive window picking.
    pub(super) pick_supported: bool,
    /// Whether Stage Manager is reported as active.
    pub(super) stage_manager: bool,
    /// Whether macOS native drag-to-tile is reported as active.
    pub(super) native_drag_tiling: bool,
    /// Chords another registrant holds, so the mock refuses them as `eventHotKeyExistsErr`.
    pub(super) hotkeys_taken: HashSet<(u32, u32)>,
    /// Chords the OS reserves; `None` when unreadable.
    pub(super) system_hotkeys: Option<Vec<SystemHotkey>>,
    /// What the active layout types; `None` when unreadable (ANSI fallback).
    pub(super) keyboard_layout: Option<KeyboardLayout>,
    /// The path each pid reports as its executable; an unset pid reports `None`.
    pub(super) executable_paths: HashMap<u32, String>,
    pub(super) layout_sink: LayoutSlot,
    /// Left button state and pointer position, as `set_pointer` left them.
    pub(super) pointer: (bool, Option<(i32, i32)>),
    /// Whether the client reports pointer reads: set by `set_pointer`, never by a warp, so the
    /// declared operations do not change while a session runs (the real client's support is fixed).
    pub(super) pointer_supported: bool,
    pub(super) pointer_warp_calls: usize,
    /// Whether any pointer button is down, set by tests that need non-left buttons.
    pub(super) any_button_down: bool,
    /// The window server's front-to-back list, as `set_screen_windows` left it.
    pub(super) screen_windows: Option<Vec<ScreenWindow>>,
    /// Whether every other app's window list reads as failed; see `set_foreign_windows_unreadable`.
    pub(super) foreign_unreadable: bool,
    /// Windows the client knows but could never read, so `windows` leaves them out.
    pub(super) unlisted: HashSet<WindowId>,
    /// Windows whose read fails; see `set_window_read_failing`.
    pub(super) stale: HashSet<WindowId>,
    /// Trust readings handed out first, oldest first; see `set_trust_reads`.
    pub(super) trust_reads: std::collections::VecDeque<bool>,
    /// Whether `windows` fails as a whole; see `set_windows_failing`.
    pub(super) windows_failing: bool,
}

impl Default for MockAxState {
    fn default() -> Self {
        Self {
            trusted: true,
            displays: vec![AxDisplaySnapshot {
                size_mm: (0, 0),
                output_id: OutputId::from_stable_key("built-in-retina"),
                name: "Built-in Retina Display".to_owned(),
                full_area: Rect::new(0, 0, 1920, 1080).expect("display rect"),
                work_area: Ok(Rect::new(0, 25, 1920, 1055).expect("work area rect")),
                primary: true,
                scale: Ok(tessera_core::geometry::RationalScale::new(2, 1).expect("scale 2")),
                builtin: true,
                rotation: Ok(Rotation::Normal),
                edid_numbers: tessera_backend::Redacted::default(),
                uuid: Some("37D8832A-2D66-02CA-B9F7-8F30A301B230".to_owned()),
            }],
            displays_calls: 0,
            windows_calls: 0,
            windows_calls_by_thread: HashMap::new(),
            fail_warp: false,
            activation_lags: false,
            activation_refused: false,
            activated_pid: None,
            app_focused: HashMap::new(),
            focus_identity_fails: false,
            main_query_fails: false,
            windows: HashMap::new(),
            min_size: HashMap::new(),
            max_size: HashMap::new(),
            lag: HashMap::new(),
            pending: HashMap::new(),
            window_reads: HashMap::new(),
            write_history: Vec::new(),
            enhanced_ui: HashMap::new(),
            fail_position: None,
            fail_size_write: None,
            size_writes: 0,
            panic_on_size: false,
            fail_restore_eui: false,
            fail_unregister_hotkey: false,
            observable: false,
            sink: SinkSlot(None),
            pointer: (false, None),
            pointer_supported: false,
            pointer_warp_calls: 0,
            any_button_down: false,
            screen_windows: None,
            foreign_unreadable: false,
            unlisted: HashSet::new(),
            stale: HashSet::new(),
            trust_reads: std::collections::VecDeque::new(),
            windows_failing: false,
            hotkeys: HotkeyBook::default(),
            hotkeys_supported: true,
            pick_supported: false,
            stage_manager: false,
            native_drag_tiling: false,
            hotkeys_taken: HashSet::new(),
            system_hotkeys: Some(Vec::new()),
            keyboard_layout: None,
            executable_paths: HashMap::new(),
            layout_sink: LayoutSlot::default(),
        }
    }
}

impl MockAxState {
    /// The frame the next write builds on: a write that has not landed counts.
    pub(super) fn current_frame(&self, id: WindowId) -> Option<Rect> {
        self.pending
            .get(&id)
            .map(|pending| pending.0)
            .or_else(|| self.windows.get(&id).map(|window| window.frame))
    }

    /// Applies a written frame now, or after the window's configured lag.
    pub(super) fn commit(&mut self, id: WindowId, frame: Rect) {
        match self.lag.get(&id) {
            Some(&reads) => {
                self.pending.insert(id, (frame, reads));
            }
            None => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.frame = frame;
                }
            }
        }
    }

    /// One read of `id`: a pending write lands once its lag is spent.
    pub(super) fn land_pending(&mut self, id: WindowId) {
        let landed = match self.pending.get_mut(&id) {
            Some((frame, 0)) => Some(*frame),
            Some((_, reads)) => {
                *reads -= 1;
                None
            }
            None => None,
        };
        if let Some(frame) = landed {
            self.pending.remove(&id);
            if let Some(window) = self.windows.get_mut(&id) {
                window.frame = frame;
            }
        }
    }
}

/// Live mock hotkeys: `(id, key code, modifiers, sink)`.
#[derive(Default)]
pub(super) struct HotkeyBook {
    pub(super) next_id: u32,
    pub(super) live: Vec<(u32, u32, u32, HotkeySink)>,
}

impl std::fmt::Debug for HotkeyBook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HotkeyBook({} live)", self.live.len())
    }
}

/// Dropping it unregisters the chord, as dropping the Carbon registration does.
pub(super) struct MockHotkey(pub(super) Arc<Mutex<MockAxState>>, pub(super) u32);

impl HotkeyRegistrationHandle for MockHotkey {
    fn unregister(&mut self) -> Result<(), HotkeyError> {
        let mut guard = lock_state(&self.0);
        let id = self.1;
        if id == 0 {
            return Ok(());
        }
        if guard.fail_unregister_hotkey {
            return Err(HotkeyError::Failed(PARAM_ERR));
        }
        self.1 = 0;
        guard.hotkeys.live.retain(|&(live, ..)| live != id);
        Ok(())
    }
}

impl Drop for MockHotkey {
    fn drop(&mut self) {
        let _ = self.unregister();
    }
}

/// The sink handed to [`MockAxClient::watch_keyboard_layout`], held until the watch drops.
#[derive(Default)]
pub(super) struct LayoutSlot(pub(super) Option<HotkeySink>);

impl std::fmt::Debug for LayoutSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "LayoutSlot(set)"
        } else {
            "LayoutSlot(none)"
        })
    }
}

/// Detaches a sink on drop, as removing the notification observer or stopping the real observers does.
pub(super) struct DetachOnDrop(
    pub(super) Arc<Mutex<MockAxState>>,
    pub(super) fn(&mut MockAxState),
);

impl Drop for DetachOnDrop {
    fn drop(&mut self) {
        (self.1)(&mut lock_state(&self.0));
    }
}

/// The sink handed to [`MockAxClient::observe`], held until the observation drops.
#[derive(Default)]
pub(super) struct SinkSlot(pub(super) Option<AxSink>);

impl std::fmt::Debug for SinkSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "SinkSlot(set)"
        } else {
            "SinkSlot(none)"
        })
    }
}

pub(super) fn lock_state(state: &Mutex<MockAxState>) -> std::sync::MutexGuard<'_, MockAxState> {
    state.lock().expect("mock ax state lock")
}
