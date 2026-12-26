// SPDX-License-Identifier: GPL-3.0-or-later
//! In-memory [`AxClient`](crate::client::AxClient) test double for the macOS
//! adapter.

use std::collections::HashSet;
use std::sync::{Arc, Condvar, Mutex};

use crate::client::{AxAttribute, AxDisplaySnapshot, AxWindowKind, AxWindowSnapshot, PickSink};
use crate::{AxError, error::DisplayReadError};
use tessera_backend::WindowId;
use tessera_backend::facets::{OutputId, PickMachine};
use tessera_core::geometry::{Rect, Rotation};

/// `kAXErrorIllegalArgument`, the failure code a refused hotkey call reports.
const PARAM_ERR: i32 = -50;

mod client;
mod script;
mod state;

use state::{MockAxState, lock_state};

/// A focusable standard window of `com.example.app`; tests override what they exercise.
pub fn ax_window(id: u64) -> AxWindowSnapshot {
    AxWindowSnapshot {
        window_id: WindowId::new(id),
        pid: Some(1),
        app_id: "com.example.app".to_owned(),
        executable: "app".to_owned(),
        app_name: "App".to_owned(),
        title: "w".to_owned(),
        frame: Rect::new(0, 0, 100, 100).expect("non-empty frame"),
        focused: false,
        focused_in_app: false,
        minimized: false,
        off_space: false,
        fullscreen: false,
        kind: AxWindowKind::Standard,
        modal: false,
        resizable: true,
        movable: true,
        settable_attributes: HashSet::from([AxAttribute::Position, AxAttribute::Size]),
    }
}

/// Recorded write action for contract verification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AxWriteAction {
    SetPosition {
        window: WindowId,
        x: i32,
        y: i32,
    },
    SetSize {
        window: WindowId,
        width: u32,
        height: u32,
    },
    SetFocused {
        window: WindowId,
    },
    SetMinimized {
        window: WindowId,
        minimized: bool,
    },
    SetFullscreen {
        window: WindowId,
        fullscreen: bool,
    },
    SetEnhancedUserInterface {
        window: WindowId,
        enabled: bool,
    },
}

/// In-memory mock implementing [`AxClient`](crate::client::AxClient) for
/// behavioral tests and Linux CI.
#[derive(Clone, Debug, Default)]
pub struct MockAxClient {
    state: Arc<Mutex<MockAxState>>,
    /// The sink of the pick that runs, if any.
    pick: Arc<Mutex<PickSlot>>,
    /// Signalled by every `windows` call, for `wait_windows_calls`.
    windows_called: Arc<Condvar>,
    /// Wraps every `windows` read, for tests that observe or hold the enumeration.
    windows_hook: Arc<Mutex<Option<WindowsHook>>>,
}

/// Wraps a window read: receives the read itself and returns its outcome.
pub type WindowsHookFn = dyn Fn(
        &dyn Fn() -> Result<Vec<AxWindowSnapshot>, AxError>,
    ) -> Result<Vec<AxWindowSnapshot>, AxError>
    + Send
    + Sync;

#[derive(Clone)]
struct WindowsHook(Arc<WindowsHookFn>);

impl std::fmt::Debug for WindowsHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WindowsHook")
    }
}

/// The sink and the decision of the mock pick that runs.
#[derive(Default)]
struct PickSlot {
    sink: Option<PickSink>,
    machine: PickMachine,
}

impl std::fmt::Debug for PickSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "PickSlot({})",
            if self.sink.is_some() {
                "running"
            } else {
                "idle"
            }
        )
    }
}

impl MockAxClient {
    /// Wraps every `windows` read in `hook`, which receives the read and returns its outcome.
    pub fn set_windows_hook(
        &self,
        hook: impl Fn(
            &dyn Fn() -> Result<Vec<AxWindowSnapshot>, AxError>,
        ) -> Result<Vec<AxWindowSnapshot>, AxError>
        + Send
        + Sync
        + 'static,
    ) {
        *self.windows_hook.lock().expect("windows hook lock") = Some(WindowsHook(Arc::new(hook)));
    }

    fn read_windows(&self) -> Result<Vec<AxWindowSnapshot>, AxError> {
        let mut guard = self.state();
        guard.windows_calls += 1;
        *guard
            .windows_calls_by_thread
            .entry(std::thread::current().id())
            .or_default() += 1;
        self.windows_called.notify_all();
        if guard.windows_failing {
            return Err(AxError::Failure);
        }
        let pending: Vec<WindowId> = guard.pending.keys().copied().collect();
        for id in pending {
            guard.land_pending(id);
        }
        Ok(guard.windows.values().cloned().collect())
    }

    fn state(&self) -> std::sync::MutexGuard<'_, MockAxState> {
        lock_state(&self.state)
    }

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a mock client whose one display reports `scale`: `Err` is the fail-closed path.
    #[must_use]
    pub fn with_display(
        output_id: OutputId,
        name: impl Into<String>,
        full_area: Rect,
        work_area: Rect,
        primary: bool,
        scale: Result<tessera_core::geometry::RationalScale, DisplayReadError>,
    ) -> Self {
        let client = Self::default();
        client.state().displays = vec![AxDisplaySnapshot {
            size_mm: (0, 0),
            output_id,
            name: name.into(),
            full_area,
            work_area: Ok(work_area),
            primary,
            scale,
            builtin: false,
            rotation: Ok(Rotation::Normal),
            edid_numbers: tessera_backend::Redacted::default(),
            uuid: None,
        }];
        client
    }

    /// A client whose `observe` works, standing in for the `AXObserver` producer.
    #[must_use]
    pub fn observable() -> Self {
        let client = Self::default();
        client.state().observable = true;
        client
    }
}
