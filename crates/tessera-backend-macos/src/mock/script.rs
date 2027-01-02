// SPDX-License-Identifier: GPL-3.0-or-later
//! The test-facing knobs and probes of [`MockAxClient`]: scripted faults, events and counters.

use std::time::{Duration, Instant};

use crate::AxError;
use crate::client::{AxDisplaySnapshot, AxNotification, AxWindowSnapshot, ScreenWindow};
use crate::hotkeys::{KeyboardLayout, SystemHotkey};
use tessera_backend::WindowId;
use tessera_backend::facets::{PickInput, PickStep};

use super::{AxWriteAction, MockAxClient};

impl MockAxClient {
    /// Delivers one notification to the attached sink, if any.
    pub fn emit(&self, notification: AxNotification) {
        let sink = self.state().sink.0.clone();
        if let Some(sink) = sink {
            sink(notification);
        }
    }

    /// Whether an observation is currently attached.
    #[must_use]
    pub fn is_observed(&self) -> bool {
        self.state().sink.0.is_some()
    }

    /// Sets whether `AXIsProcessTrusted` returns true.
    pub fn set_trusted(&self, trusted: bool) {
        self.state().trusted = trusted;
    }

    /// The next `AXIsProcessTrusted` readings, oldest first; once spent it reads `set_trusted`
    /// again. Lets a test flip trust between two reads of one poll.
    pub fn set_trust_reads(&self, reads: impl IntoIterator<Item = bool>) {
        self.state().trust_reads = reads.into_iter().collect();
    }

    /// Makes `windows` fail as a whole (a window list that cannot be enumerated at all).
    pub fn set_windows_failing(&self, failing: bool) {
        self.state().windows_failing = failing;
    }
    /// Makes the application's focused-window read fail.
    pub fn set_focus_identity_failing(&self, failing: bool) {
        self.state().focus_identity_fails = failing;
    }
    /// Makes the `AXMain` settability read fail.
    pub fn set_main_query_failing(&self, failing: bool) {
        self.state().main_query_fails = failing;
    }

    /// Sets whether Stage Manager reads as on.
    pub fn set_stage_manager(&self, on: bool) {
        self.state().stage_manager = on;
    }

    /// Sets whether the system's drag-to-tile organizer reads as on.
    pub fn set_native_drag_tiling(&self, on: bool) {
        self.state().native_drag_tiling = on;
    }

    /// Makes writes to `window` land only after `reads` reads of it, through `window` or
    /// `windows`, as an app that applies an Accessibility write asynchronously does.
    pub fn set_apply_lag(&self, window: WindowId, reads: usize) {
        self.state().lag.insert(window, reads);
    }

    /// Replaces the displays the client reports, as a monitor change would.
    pub fn set_displays(&self, displays: Vec<AxDisplaySnapshot>) {
        self.state().displays = displays;
    }

    /// Number of `displays` calls the session has made so far.
    #[must_use]
    pub fn displays_calls(&self) -> usize {
        self.state().displays_calls
    }

    /// Sets the left button state and the pointer position the session reads.
    pub fn set_pointer(&self, left_button_down: bool, x: i32, y: i32) {
        let mut state = self.state();
        state.pointer = (left_button_down, Some((x, y)));
        state.pointer_supported = true;
    }

    /// Sets whether any mouse button is down, independent of `set_pointer`'s left-button state.
    pub fn set_any_button_down(&self, down: bool) {
        self.state().any_button_down = down;
    }

    /// Sets the front-to-back on-screen window list the session hit-tests the pointer with.
    pub fn set_screen_windows(&self, windows: Vec<ScreenWindow>) {
        self.state().screen_windows = Some(windows);
    }

    /// Sets the path `pid` reports as its executable, as `proc_pidpath` would.
    pub fn set_executable_path(&self, pid: u32, path: impl Into<String>) {
        self.state().executable_paths.insert(pid, path.into());
    }

    /// A client with no hotkey registrar, as a platform without Carbon would be.
    #[must_use]
    pub fn without_hotkeys() -> Self {
        let client = Self::default();
        client.state().hotkeys_supported = false;
        client
    }

    /// Sets the chords the OS reserves; `None` makes them unreadable, as a failed
    /// `CopySymbolicHotKeys` would.
    pub fn set_system_hotkeys(&self, system: Option<Vec<SystemHotkey>>) {
        self.state().system_hotkeys = system;
    }

    /// Sets what the active keyboard layout types; `None` makes it unreadable.
    pub fn set_keyboard_layout(&self, layout: Option<KeyboardLayout>) {
        self.state().keyboard_layout = layout;
    }

    /// Switches the keyboard layout and announces it, as a changed input source does.
    pub fn change_keyboard_layout(&self, layout: Option<KeyboardLayout>) {
        let sink = {
            let mut guard = self.state();
            guard.keyboard_layout = layout;
            guard.layout_sink.0.clone()
        };
        if let Some(sink) = sink {
            sink();
        }
    }

    /// Whether a keyboard layout watch is attached.
    #[must_use]
    pub fn is_watching_keyboard_layout(&self) -> bool {
        self.state().layout_sink.0.is_some()
    }

    /// [`Self::with_pick`] without a hotkey registrar, so only the pick path can wake the loop.
    #[must_use]
    pub fn with_pick_without_hotkeys() -> Self {
        let client = Self::with_pick();
        client.state().hotkeys_supported = false;
        client
    }

    /// A client that can run a pick by click, which a test then ends with [`Self::end_pick`].
    #[must_use]
    pub fn with_pick() -> Self {
        let client = Self::default();
        client.state().pick_supported = true;
        client
    }

    /// Ends the running mock pick as a click on `window` (`None`: on no managed window).
    /// Returns whether a pick was running.
    pub fn end_pick(&self, window: Option<WindowId>) -> bool {
        let sink = self.pick.lock().expect("mock pick lock").sink.take();
        sink.map(|sink| sink(window)).is_some()
    }

    /// Feeds one input to the running mock pick, with the same decision as the overlay: a click
    /// ends it on `window` at the release, other buttons and Escape end it on none. Returns
    /// whether the pick ended.
    pub fn pick_input(&self, input: PickInput, window: Option<WindowId>) -> bool {
        let step = self
            .pick
            .lock()
            .expect("mock pick lock")
            .machine
            .step(input);
        self.end_pick_as(step, window)
    }

    /// [`AxClient::cancel_pick`] at `now`: a button still down delays the end to its release.
    pub fn cancel_pick_at(&self, now: Instant) -> bool {
        let step = self
            .pick
            .lock()
            .expect("mock pick lock")
            .machine
            .cancel(now);
        self.end_pick_as(step, None)
    }

    fn end_pick_as(&self, step: PickStep, window: Option<WindowId>) -> bool {
        match step {
            PickStep::Pass | PickStep::Swallow => false,
            PickStep::Clicked(_) => self.end_pick(window),
            PickStep::Cancelled => self.end_pick(None),
        }
    }

    /// Makes the mock refuse `(key_code, modifiers)` as already registered by another client.
    pub fn set_hotkey_taken(&self, key_code: u32, modifiers: u32) {
        self.state().hotkeys_taken.insert((key_code, modifiers));
    }

    /// The `(key code, modifiers)` pairs currently registered, sorted.
    #[must_use]
    pub fn live_hotkeys(&self) -> Vec<(u32, u32)> {
        let guard = self.state();
        let mut live: Vec<_> = guard
            .hotkeys
            .live
            .iter()
            .map(|&(_, c, m, _)| (c, m))
            .collect();
        live.sort_unstable();
        live
    }

    /// Presses a registered chord; false when nothing is registered on it.
    pub fn press_hotkey(&self, key_code: u32, modifiers: u32) -> bool {
        let sink = self
            .state()
            .hotkeys
            .live
            .iter()
            .find(|&&(_, c, m, _)| (c, m) == (key_code, modifiers))
            .map(|(.., sink)| sink.clone());
        sink.map(|sink| sink()).is_some()
    }

    /// Makes `warp_pointer` fail, as when CoreGraphics refuses the warp.
    pub fn set_fail_warp(&self, fail: bool) {
        self.state().fail_warp = fail;
    }

    /// Makes `set_focused` leave `focused` (the frontmost app) behind `focused_in_app`.
    pub fn set_activation_lags(&self, lags: bool) {
        self.state().activation_lags = lags;
    }

    /// Makes `set_focused` write `AXFocused` while the app refuses to become frontmost; other
    /// apps' key windows keep their `AXFocused`.
    pub fn set_activation_refused(&self, refused: bool) {
        self.state().activation_refused = refused;
    }

    /// Makes unregistering a hotkey fail.
    pub fn set_fail_unregister_hotkey(&self, fail: bool) {
        self.state().fail_unregister_hotkey = fail;
    }

    /// How many full window enumerations were requested, so a test can prove the session
    /// does not enumerate on idle ticks.
    #[must_use]
    pub fn windows_calls(&self) -> usize {
        self.state().windows_calls
    }

    /// How many `windows` calls the calling thread made, so a test can prove a path reads
    /// no AX inventory on the thread that asks.
    #[must_use]
    pub fn windows_calls_on_current_thread(&self) -> usize {
        let guard = self.state();
        guard
            .windows_calls_by_thread
            .get(&std::thread::current().id())
            .copied()
            .unwrap_or(0)
    }

    /// Blocks until `windows` was called `reads` times in all, or `limit` passes; whether it
    /// was. Waits on a condition variable the enumeration signals.
    #[must_use]
    pub fn wait_windows_calls(&self, reads: usize, limit: Duration) -> bool {
        let guard = self.state();
        let (guard, _) = self
            .windows_called
            .wait_timeout_while(guard, limit, |state| state.windows_calls < reads)
            .expect("mock ax windows wait");
        guard.windows_calls >= reads
    }

    /// Number of `window` reads of `id` so far.
    #[must_use]
    pub fn window_reads(&self, id: WindowId) -> usize {
        self.state().window_reads.get(&id).copied().unwrap_or(0)
    }

    /// Makes the window list of every app other than Tessera unreadable, as a macOS that
    /// denies the Accessibility read although the process is trusted.
    pub fn set_foreign_windows_unreadable(&self, unreadable: bool) {
        self.state().foreign_unreadable = unreadable;
    }

    /// Makes `stale_windows` name window `id` (a busy app) or stop naming it. Fakes only that
    /// report: `windows()` and `window()` still return fresh snapshots.
    pub fn set_window_read_failing(&self, id: WindowId, failing: bool) {
        let mut guard = self.state();
        if failing {
            guard.stale.insert(id);
        } else {
            guard.stale.remove(&id);
        }
    }

    /// Makes the client know window `id` of an app that never answered: `windows` leaves it out.
    pub fn track_unread_window(&self, id: WindowId) {
        self.state().unlisted.insert(id);
    }

    /// Adds or updates a window snapshot.
    pub fn add_window(&self, window: AxWindowSnapshot) {
        let mut state = self.state();
        if window.focused
            && let Some(pid) = window.pid
        {
            state.app_focused.insert(pid, window.window_id);
        }
        state.windows.insert(window.window_id, window);
    }

    /// Removes a window snapshot, as when the window closes; a closed window is no longer stale.
    pub fn remove_window(&self, window: WindowId) {
        let mut guard = self.state();
        guard.app_focused.retain(|_, id| *id != window);
        guard.windows.remove(&window);
        guard.stale.remove(&window);
    }

    /// Sets size clamping constraints for testing partial results.
    pub fn set_window_size_constraints(
        &self,
        window: WindowId,
        min: Option<(u32, u32)>,
        max: Option<(u32, u32)>,
    ) {
        let mut guard = self.state();
        if let Some(min) = min {
            guard.min_size.insert(window, min);
        }
        if let Some(max) = max {
            guard.max_size.insert(window, max);
        }
    }

    /// Number of write actions recorded.
    #[must_use]
    pub fn write_count(&self) -> usize {
        self.state().write_history.len()
    }

    /// Number of pointer warp attempts that reached the client.
    #[must_use]
    pub fn pointer_warp_calls(&self) -> usize {
        self.state().pointer_warp_calls
    }

    /// Read-only snapshot of write history.
    #[must_use]
    pub fn write_history(&self) -> Vec<AxWriteAction> {
        self.state().write_history.clone()
    }

    /// Sets the initial enhanced-UI state for a window's application in the mock.
    pub fn set_mock_enhanced_ui(&self, id: WindowId, enabled: bool) {
        self.state().enhanced_ui.insert(id, enabled);
    }

    /// Injects a failure into `set_position` to test error recovery in `write_frame`.
    pub fn set_fail_position(&self, fail: bool) {
        self.set_position_error(fail.then_some(AxError::Failure));
    }

    /// Makes `set_position` fail with `error` (e.g. `CannotComplete`, the AX messaging timeout).
    pub fn set_position_error(&self, error: Option<AxError>) {
        self.state().fail_position = error;
    }

    /// Makes the `nth` (0-based) `set_size` call fail, to label the failing step of `write_frame`.
    pub fn set_fail_size_write(&self, nth: usize) {
        self.state().fail_size_write = Some(nth);
    }

    /// Injects a panic into `set_size` to test RAII drop-guard unwind safety.
    pub fn set_panic_on_size(&self, should_panic: bool) {
        self.state().panic_on_size = should_panic;
    }

    /// Injects a failure into restoring enhanced UI to verify non-fatal reporting.
    pub fn set_fail_restore_eui(&self, fail: bool) {
        self.state().fail_restore_eui = fail;
    }
}
