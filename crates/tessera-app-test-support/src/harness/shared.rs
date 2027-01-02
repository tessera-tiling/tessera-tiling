// SPDX-License-Identifier: GPL-3.0-or-later
//! What the fake backend observed and what it will report next.

use std::collections::{BTreeMap, HashMap, HashSet};
#[cfg(unix)]
use std::io::Read;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tessera_app::wiring::Clock;
use tessera_backend::{
    BackendEvent, GeometryStatus, KeyBinding, OutputId, ScreenSpace, Snapshot, WindowId,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, Rect};

use super::{Faults, ManualClock, snapshot};

/// What the fake backend observed and what it will report next.
pub struct Shared {
    pub log: Mutex<Vec<String>>,
    pub events: Mutex<Vec<BackendEvent>>,
    /// Overrides the default three-window inventory.
    pub inventory: Mutex<Option<Snapshot>>,
    /// The failures, refusals and hidden facets a test switches on.
    pub faults: Faults,
    /// The operations the last opening probe declared: the fake serves only their facets, as
    /// an adapter serves what it declares. `None` before the first opening.
    pub declared: Mutex<Option<tessera_backend::OperationSet>>,
    /// What the fake window manager does with a frame request for a window. A
    /// window without an entry takes the requested frame; see
    /// [`answered_frame`](super::answered_frame). The answer is what the
    /// inventory shows after the request.
    pub geometry_answers: Mutex<HashMap<WindowId, GeometryStatus>>,
    /// Every window takes the frame it is asked to, is seen there, and then
    /// goes back to the frame it had, as a client that moves itself does. Off
    /// by default: a window stays where a request put it.
    pub windows_go_back: Mutex<bool>,
    /// The inventory the session of a [`Fixture`](super::Fixture) started with.
    pub opening: Mutex<Option<Snapshot>>,
    /// Windows the fake window manager holds under a pointer drag. Like
    /// xfwm4, it reports them through `held_windows` and swallows an
    /// asynchronous frame request for one of them: `submit` answers `Ok`
    /// and sends nothing (logged as `swallowed:<id>`).
    pub held: Mutex<HashSet<WindowId>>,
    /// Off: the system hides the windows of other workspaces from a new process, as macOS.
    pub lists_every_window: Mutex<bool>,
    pub shortcut_registrations: Mutex<Vec<Vec<KeyBinding>>>,
    pub on_shortcut_register: Mutex<Option<Box<dyn FnMut() + Send + 'static>>>,
    /// The space the fake window manager considers active.
    pub active_workspace: Mutex<WorkspaceId>,
    pub metadata:
        Mutex<std::collections::HashMap<WindowId, tessera_backend::facets::WindowMetadata>>,
    /// The output the fake backend reports as the display built into the
    /// machine.
    pub builtin_output: Mutex<Option<OutputId>>,
    /// What the system calls each output, when it is not the name the session shows, as the
    /// display UUID of macOS, and the keys of earlier builds.
    pub handles: Mutex<HashMap<OutputId, tessera_backend::OutputHandle>>,
    /// Whether the system names its workspaces and numbers none, as Windows does.
    pub names_workspaces: Mutex<bool>,
    /// The ids the session restored, and the first one for a new workspace.
    pub restored_workspaces: Mutex<Option<(BTreeMap<String, WorkspaceId>, WorkspaceId)>>,
    /// The coordinate space the fake backend declares: `Root`, like the X11
    /// adapter, unless a test changes it.
    pub screen_space: Mutex<ScreenSpace>,
    /// The read end of the fake connection: `wake_fd` hands it out, and a
    /// drain or a frame request reads it, as a reply wait reads the X
    /// socket. Unset: the fake has no descriptor. Set it non-blocking.
    #[cfg(unix)]
    pub socket: std::sync::OnceLock<UnixStream>,
    /// Events a request read off the socket while it waited for its reply.
    /// They wait in the connection's buffer, with the socket no longer
    /// readable, until the next drain (`events()`).
    pub buffered: Mutex<Vec<BackendEvent>>,
    /// Set: the connection carries the presses of a menu of the system, and each drain that
    /// finds bytes on the socket makes this press.
    pub surface_press: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>,
    /// Events that reach the socket while the next frame request waits for
    /// its reply, so that request reads them into `buffered`.
    pub arrive_during_request: Mutex<Vec<BackendEvent>>,
    /// The fake's own deadline (a debounce); `next_deadline` also reports a
    /// non-empty `buffered` as due now.
    pub next_deadline: Mutex<Option<Instant>>,
    /// Where the fake reports the pointer. `None`: the fake has no pointer
    /// facet, as a backend that cannot tell where the pointer is.
    pub pointer: Mutex<Option<Point>>,
    /// Work areas the fake reports instead of the output frame, as the
    /// struts of a panel inset them on X11.
    pub work_areas: Mutex<HashMap<OutputId, Rect>>,
    /// The output's own area, read from its frame when first observed and
    /// again after each `OutputsChanged`: the `work_area` fallback while no
    /// override is set. A frame that changes without that event does not move
    /// it, as a window manager's strut reservation does not without a
    /// property change.
    pub own_work_areas: Mutex<HashMap<OutputId, Rect>>,
    /// Who keeps frames out of the struts (`OutputGeometry::work_area_source`);
    /// the window manager, as xfwm4 does, by default.
    pub work_area_source: Mutex<tessera_backend::WorkAreaSource>,
    /// Outputs that show the same windows on every workspace (`OutputGeometry::spans_workspaces`).
    pub spanning: Mutex<HashSet<OutputId>>,
    /// Per-output scale factors reported by `OutputGeometry::scale`.
    pub scales: Mutex<HashMap<OutputId, tessera_core::geometry::RationalScale>>,
    /// The session's manual clock, once a test hands it one
    /// ([`Fixture::manual_clock`](super::Fixture::manual_clock)); pending requests and delayed frames read time from it.
    pub clock: Mutex<Option<ManualClock>>,
    /// How long the fake keeps a geometry request pending before a test supplies its outcome.
    pub pending_confirmation: Mutex<HashMap<WindowId, Duration>>,
    /// How late a window applies a frame request, as a slow client does: the
    /// request is answered at once with the frame the window still has, and
    /// the inventory changes this long after (needs the manual clock).
    pub apply_delay: Mutex<HashMap<WindowId, Duration>>,
    /// A window that cannot be wider than this: a wider request is answered `Clamped` at the
    /// ceiling, as a width-fixed window (System Settings) does.
    pub max_widths: Mutex<HashMap<WindowId, u32>>,
    /// The maximum height a fake client currently accepts.
    pub max_heights: Mutex<HashMap<WindowId, u32>>,
    /// Observed frame for a clamp that also changes the window's position.
    pub clamped_frames: Mutex<HashMap<WindowId, Rect>>,
    /// A window that cannot be narrower than this: a narrower request is answered `Clamped` at the
    /// minimum, and a request at or above it is applied, as a real minimum size does.
    pub min_widths: Mutex<HashMap<WindowId, u32>>,
    /// A window's minimum height, applied independently of its minimum width.
    pub min_heights: Mutex<HashMap<WindowId, u32>>,
    /// Frames accepted but not applied yet: when each lands, for which window.
    pub late_frames: Mutex<Vec<(Instant, WindowId, Rect)>>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            log: Mutex::new(Vec::new()),
            events: Mutex::new(Vec::new()),
            inventory: Mutex::new(None),
            faults: Faults::default(),
            declared: Mutex::new(None),
            geometry_answers: Mutex::new(HashMap::new()),
            windows_go_back: Mutex::new(false),
            opening: Mutex::new(None),
            held: Mutex::new(HashSet::new()),
            lists_every_window: Mutex::new(true),
            shortcut_registrations: Mutex::new(Vec::new()),
            on_shortcut_register: Mutex::new(None),
            active_workspace: Mutex::new(WorkspaceId::new(0)),
            metadata: Mutex::new(std::collections::HashMap::new()),
            builtin_output: Mutex::new(None),
            handles: Mutex::new(HashMap::new()),
            names_workspaces: Mutex::new(false),
            restored_workspaces: Mutex::new(None),
            screen_space: Mutex::new(ScreenSpace::Root),
            spanning: Mutex::new(HashSet::new()),
            #[cfg(unix)]
            socket: std::sync::OnceLock::new(),
            buffered: Mutex::new(Vec::new()),
            surface_press: std::sync::OnceLock::new(),
            arrive_during_request: Mutex::new(Vec::new()),
            next_deadline: Mutex::new(None),
            pointer: Mutex::new(None),
            work_areas: Mutex::new(HashMap::new()),
            own_work_areas: Mutex::new(HashMap::new()),
            work_area_source: Mutex::new(
                tessera_backend::WorkAreaSource::PlatformEnforcedReservation,
            ),
            scales: Mutex::new(HashMap::new()),
            clock: Mutex::new(None),
            pending_confirmation: Mutex::new(HashMap::new()),
            apply_delay: Mutex::new(HashMap::new()),
            max_widths: Mutex::new(HashMap::new()),
            max_heights: Mutex::new(HashMap::new()),
            clamped_frames: Mutex::new(HashMap::new()),
            min_widths: Mutex::new(HashMap::new()),
            min_heights: Mutex::new(HashMap::new()),
            late_frames: Mutex::new(Vec::new()),
        }
    }
}

impl Shared {
    pub fn record(&self, entry: String) {
        self.log.lock().unwrap().push(entry);
    }

    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().unwrap())
    }

    /// Reads whatever reached the fake socket, as a reply wait reads the X
    /// socket: the bytes are consumed and the events they stand for move to
    /// the connection's buffer.
    pub fn read_socket(&self) {
        #[cfg(unix)]
        if let Some(mut socket) = self.socket.get() {
            let mut bytes = [0_u8; 64];
            let mut heard = false;
            while matches!(socket.read(&mut bytes), Ok(read) if read > 0) {
                heard = true;
            }
            if let Some(press) = self.surface_press.get().filter(|_| heard) {
                press();
            }
        }
        let arrived = std::mem::take(&mut *self.events.lock().unwrap());
        self.buffered.lock().unwrap().extend(arrived);
    }

    /// Lands the frames whose delay has passed on the manual clock.
    pub fn land_late_frames(&self) {
        let Some(now) = self.clock.lock().unwrap().as_ref().map(Clock::now) else {
            return;
        };
        let mut late = self.late_frames.lock().unwrap();
        let mut inventory = self.inventory.lock().unwrap();
        late.retain(|(due, window, frame)| {
            if *due > now {
                return true;
            }
            Self::apply_frame(&mut inventory, *window, *frame);
            false
        });
    }

    /// The frame the inventory shows for `window`; `None` for a window it does not list, as one
    /// of Tessera's own.
    pub(super) fn frame(&self, window: WindowId) -> Option<Rect> {
        self.land_late_frames();
        let inventory = self.inventory.lock().unwrap();
        let shown = |desktop: &Snapshot| desktop.window(window).map(|info| info.frame);
        inventory.as_ref().map_or_else(|| shown(&snapshot()), shown)
    }

    pub(super) fn apply_frame(inventory: &mut Option<Snapshot>, window: WindowId, frame: Rect) {
        let desktop = inventory.get_or_insert_with(snapshot);
        let Some(info) = desktop
            .windows
            .iter_mut()
            .find(|info| info.window == window)
        else {
            return;
        };
        info.frame = frame;
        info.client = frame;
        // Keep the previous output for a tie or a frame outside the desktop.
        if let Some((_, _, output)) = desktop
            .outputs
            .iter()
            .filter_map(|screen| {
                let overlap = frame.intersection(screen.frame?)?;
                let area = u64::from(overlap.width()) * u64::from(overlap.height());
                Some((area, info.output == Some(screen.output), screen.output))
            })
            .max_by_key(|&(area, current, _)| (area, current))
        {
            info.output = Some(output);
        }
    }
}
