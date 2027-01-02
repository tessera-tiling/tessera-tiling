// SPDX-License-Identifier: GPL-3.0-or-later
//! The session inventory: identities, windows, outputs and their metadata.

use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::observed::{Observed, ParentRelation, Unobserved, WindowMembership};
use tessera_core::{PhysicalSize, WorkspaceId};

/// Logical monitor index used when the platform cannot report its primary output.
pub const PRIMARY_OUTPUT_FALLBACK_INDEX: i32 = 0;

/// Opaque, stable identity of an output.
///
/// Derived from the panel EDID when one is readable and from the connector name
/// otherwise, so re-ordering outputs does not renumber them. Every adapter
/// derives it from a key that survives a re-order, an unplug of another monitor
/// and a reboot (connector name, display UUID), through [`Self::from_stable_key`];
/// a positional index or a per-boot system handle is never the identity
/// (`contract::output_identity_violations`).
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct OutputId(u64);

impl OutputId {
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u64 {
        self.0
    }

    /// FNV-1a 64 over a stable key, so every adapter derives identities the same
    /// way and tests can predict them.
    pub fn from_stable_key(key: &str) -> Self {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for byte in key.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Self(hash)
    }
}

/// The coordinate space of every frame a backend reports and accepts.
///
/// Each backend declares its own through [`SessionDriver::screen_space`], so
/// an adapter never has to assume the space of another. Pattern: none; a
/// closed set of spaces with no behaviour of its own.
///
/// [`SessionDriver::screen_space`]: crate::registry::SessionDriver::screen_space
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ScreenSpace {
    /// One plane for the whole screen: output frames, window frames and
    /// client rectangles share one origin, and a position on any output is
    /// absolute (outputs left of or above the primary one have negative
    /// coordinates). An adapter reports the root window's space.
    Root,
    /// Each output has its own origin: a window's frame and client rectangle
    /// are relative to the output that holds the window, and moving a window
    /// to another output is a change of output, not of coordinates.
    OutputRelative,
}

/// One output as the backend sees it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutputInfo {
    /// What the EDID says about the monitor; `None` where the adapter cannot read one.
    pub identity: Option<crate::EdidIdentity>,
    pub output: OutputId,
    /// The name for the screen; never a key.
    pub name: String,
    /// The physical connector (`DP-2`, `eDP-1`) as the backend observes it; `None` where the
    /// platform exposes none. Never the storage key.
    pub connector: Option<String>,
    /// Output frame in screen-root coordinates; `None` when disconnected.
    pub frame: Option<Rect>,
    /// The physical size from the platform API, or why it is unknown. Every
    /// adapter declares it; there is no default.
    pub physical_size: PhysicalSize,
    pub primary: bool,
    pub connected: bool,
}

/// The output of a window with `frame`: `native`, the one the platform itself names, when it
/// names one; otherwise the output holding the largest part of the frame (a tie goes to the
/// smallest id, no overlap to the primary output). `None` only when no output has a frame.
#[must_use]
pub fn assign_output(
    frame: Rect,
    outputs: &[OutputInfo],
    native: Option<OutputId>,
) -> Option<OutputId> {
    if native.is_some() {
        return native;
    }
    let framed: Vec<(OutputId, tessera_core::geometry::MonitorBounds)> = outputs
        .iter()
        .filter_map(|output| {
            output.frame.map(|bounds| {
                (
                    output.output,
                    tessera_core::geometry::MonitorBounds {
                        key: output.output.raw(),
                        bounds,
                        primary: output.primary,
                    },
                )
            })
        })
        .collect();
    let bounds: Vec<_> = framed.iter().map(|(_, bounds)| *bounds).collect();
    tessera_core::geometry::monitor_for(frame, &bounds).map(|index| framed[index].0)
}

/// How one output is keyed in files that outlive the session.
///
/// The backend output id is not kept across sessions on every platform, and the display name is
/// presentation. `key` is written. `names` has every name of the output, `key` first, and the first
/// one with an entry is read: entries of earlier builds stay in the file and in effect. A name can
/// hold the serial number of the monitor, so a log line shows none.
#[derive(Clone, Eq, PartialEq)]
pub struct OutputStorageKey {
    pub key: String,
    pub names: Vec<String>,
    /// `key` with the handle of the output, when `key` has none. The output reads this name first
    /// once an equal one is connected.
    pub with_handle: Option<String>,
}

impl std::fmt::Debug for OutputStorageKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OutputStorageKey([redacted])")
    }
}

/// Window-manager decoration sizes around the client area.
///
/// Order: `[left, right, top, bottom]`, as the window manager publishes them on the
/// client window.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FrameExtents {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

impl FrameExtents {
    pub const fn new(left: u32, right: u32, top: u32, bottom: u32) -> Self {
        Self {
            left,
            right,
            top,
            bottom,
        }
    }

    /// Derives decorations when the client rectangle lies inside the frame.
    pub fn between(frame: Rect, client: Rect) -> Option<Self> {
        if frame.intersection(client) != Some(client) {
            return None;
        }
        let left = i64::from(client.x()) - i64::from(frame.x());
        let top = i64::from(client.y()) - i64::from(frame.y());
        let right = i64::from(frame.width()) - i64::from(client.width()) - left;
        let bottom = i64::from(frame.height()) - i64::from(client.height()) - top;
        Some(Self::new(
            u32::try_from(left).ok()?,
            u32::try_from(right).ok()?,
            u32::try_from(top).ok()?,
            u32::try_from(bottom).ok()?,
        ))
    }
    /// Whether the window has no frame decoration.
    pub const fn is_zero(self) -> bool {
        self.left == 0 && self.right == 0 && self.top == 0 && self.bottom == 0
    }

    pub const fn horizontal(self) -> u32 {
        self.left + self.right
    }

    pub const fn vertical(self) -> u32 {
        self.top + self.bottom
    }

    /// Expands a client rectangle into the outer frame rectangle.
    pub fn expand(self, client: Rect) -> Option<Rect> {
        Rect::new(
            client.x() - i32::try_from(self.left).ok()?,
            client.y() - i32::try_from(self.top).ok()?,
            client.width().checked_add(self.horizontal())?,
            client.height().checked_add(self.vertical())?,
        )
    }
}

#[cfg(test)]
mod window_state_tests {
    use super::{WindowFacts, WindowState};
    use tessera_core::observed::{Observed, Unobserved};

    fn facts(fullscreen: Observed<bool>, maximized: Observed<bool>) -> WindowFacts {
        let unsupported = Observed::Unknown(Unobserved::Unsupported);
        WindowFacts {
            iconic: Observed::Known(false),
            fullscreen,
            maximized,
            modal: unsupported,
            sticky: unsupported,
            off_space: Observed::Unknown(Unobserved::Unread),
            fixed_size: Observed::Known(true),
        }
    }

    #[test]
    fn window_state_of_a_fullscreen_window_is_not_maximized() {
        let state = WindowState::observed(facts(Observed::Known(true), Observed::Known(true)));
        assert_eq!(state.fullscreen, Observed::Known(true));
        assert_eq!(state.maximized, Observed::Known(false));
    }

    #[test]
    fn window_state_keeps_every_other_fact_as_read() {
        let unread = Observed::Unknown(Unobserved::Unread);
        let read = facts(Observed::Known(false), Observed::Known(true));
        let state = WindowState::observed(read);
        assert_eq!(state.maximized, Observed::Known(true));
        assert_eq!(state.modal, Observed::Unknown(Unobserved::Unsupported));
        assert_eq!(state.sticky, Observed::Unknown(Unobserved::Unsupported));
        assert_eq!(state.off_space, unread);
        assert_eq!(state.fixed_size, Observed::Known(true));
        let unknown = WindowState::observed(facts(unread, Observed::Known(true)));
        assert_eq!(unknown.maximized, Observed::Known(true));
    }
}

#[cfg(test)]
mod frame_extents_tests {
    use super::FrameExtents;
    use tessera_core::geometry::Rect;

    #[test]
    fn the_extents_of_a_client_inside_its_frame_give_the_frame_back() {
        let frame = Rect::new(10, 20, 500, 528).unwrap();
        for (client, extents) in [
            ((10, 48, 500, 500), Some(FrameExtents::new(0, 0, 28, 0))),
            ((12, 44, 495, 500), Some(FrameExtents::new(2, 3, 24, 4))),
            ((10, 20, 500, 528), Some(FrameExtents::default())),
            ((9, 20, 500, 528), None),
            ((10, 48, 500, 501), None),
        ] {
            let client = Rect::new(client.0, client.1, client.2, client.3).unwrap();
            let between = FrameExtents::between(frame, client);
            assert_eq!(between, extents);
            if let Some(between) = between {
                assert_eq!(between.expand(client), Some(frame));
            }
        }
    }

    #[test]
    fn zero_extents_means_every_side_is_zero() {
        assert!(FrameExtents::default().is_zero());
        for extents in [
            FrameExtents::new(1, 0, 0, 0),
            FrameExtents::new(0, 1, 0, 0),
            FrameExtents::new(0, 0, 1, 0),
            FrameExtents::new(0, 0, 0, 1),
        ] {
            assert!(!extents.is_zero());
        }
    }
}

/// Window states that change how tiling must treat a window.
///
/// Every state is an [`Observed`] fact: `Known` when the adapter read it, `Unknown` when the
/// platform offers no read (`Unsupported`) or the read or update did not carry it (`Unread`).
/// The consumer decides what an unknown means for placement
/// ([`tessera_core::rules::placement_verdict`]). An adapter builds it only through
/// [`Self::observed`], so it names every fact it did or did not read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowState {
    /// Minimized (`WM_STATE` iconic or `_NET_WM_STATE_HIDDEN`).
    pub iconic: Observed<bool>,
    /// A true fullscreen window, and nothing else: a maximized window is not
    /// fullscreen (`contract::window_state_violations`).
    pub fullscreen: Observed<bool>,
    /// Maximized on both axes and not fullscreen. Tessera leaves it alone until
    /// it leaves the state.
    pub maximized: Observed<bool>,
    /// Modal dialog: tiling geometry must not be imposed.
    pub modal: Observed<bool>,
    /// Sticky across every workspace. Only `Known(true)` makes the window's membership
    /// [`WindowMembership::All`].
    pub sticky: Observed<bool>,
    /// The window lives on another workspace that is not visible in the current
    /// observation. An adapter that cannot identify the other workspace reports
    /// this fact instead. It is neither iconic nor a verdict: the consumer
    /// decides what it means for the layout.
    pub off_space: Observed<bool>,
    /// `WM_NORMAL_HINTS` pins minimum and maximum size.
    pub fixed_size: Observed<bool>,
}

/// Every fact an adapter read, or why it did not, for [`WindowState::observed`]. No field has
/// a default: a fact the platform cannot report is `Unknown(Unsupported)` on purpose.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowFacts {
    pub iconic: Observed<bool>,
    pub fullscreen: Observed<bool>,
    /// Maximized on both axes; a fullscreen window is reported not maximized whatever this is.
    pub maximized: Observed<bool>,
    pub modal: Observed<bool>,
    pub sticky: Observed<bool>,
    pub off_space: Observed<bool>,
    pub fixed_size: Observed<bool>,
}

impl WindowState {
    /// The state of a window from what its adapter read. A known fullscreen window is never
    /// maximized, whatever the platform reported, so every adapter applies the same rule.
    pub const fn observed(facts: WindowFacts) -> Self {
        Self {
            iconic: facts.iconic,
            fullscreen: facts.fullscreen,
            maximized: if facts.fullscreen.is_known_true() {
                Observed::Known(false)
            } else {
                facts.maximized
            },
            modal: facts.modal,
            sticky: facts.sticky,
            off_space: facts.off_space,
            fixed_size: facts.fixed_size,
        }
    }
}

/// Whether a window is off-space, the one rule every adapter applies: a window on a concrete
/// workspace other than `active` is off-space, a window on all workspaces (or on `active`)
/// is not, and a window whose membership is unknown has an off-space fact unknown for the
/// same reason. A window on several workspaces is off-space only when none of them is active.
pub fn off_space(membership: &WindowMembership, active: WorkspaceId) -> Observed<bool> {
    match membership {
        WindowMembership::All => Observed::Known(false),
        WindowMembership::One(workspace) => Observed::Known(*workspace != active),
        WindowMembership::Set(members) => Observed::Known(!members.contains(&active)),
        WindowMembership::Unknown(reason) => Observed::Unknown(*reason),
    }
}

#[cfg(test)]
mod off_space_tests {
    use super::off_space;
    use tessera_core::WorkspaceId;
    use tessera_core::observed::{Observed, Unobserved, WindowMembership};

    const ACTIVE: WorkspaceId = WorkspaceId::new(1);

    #[test]
    fn off_space_of_a_window_on_another_workspace_is_known_true() {
        let other = WindowMembership::One(WorkspaceId::new(2));
        assert_eq!(off_space(&other, ACTIVE), Observed::Known(true));
    }

    #[test]
    fn off_space_of_a_window_on_the_active_workspace_is_known_false() {
        let here = WindowMembership::One(ACTIVE);
        assert_eq!(off_space(&here, ACTIVE), Observed::Known(false));
    }

    #[test]
    fn off_space_of_a_window_on_all_workspaces_is_known_false() {
        assert_eq!(
            off_space(&WindowMembership::All, ACTIVE),
            Observed::Known(false)
        );
    }

    #[test]
    fn off_space_of_a_window_on_several_workspaces_follows_the_active_one() {
        let with = WindowMembership::set([ACTIVE, WorkspaceId::new(3)]);
        let without = WindowMembership::set([WorkspaceId::new(2), WorkspaceId::new(3)]);
        assert_eq!(off_space(&with, ACTIVE), Observed::Known(false));
        assert_eq!(off_space(&without, ACTIVE), Observed::Known(true));
    }

    #[test]
    fn off_space_of_an_unread_membership_is_unread() {
        let unread = WindowMembership::Unknown(Unobserved::Unread);
        assert_eq!(
            off_space(&unread, ACTIVE),
            Observed::Unknown(Unobserved::Unread)
        );
    }
}

/// One managed window, as reported by the session inventory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WindowInfo {
    pub window: WindowId,
    /// Outer frame in screen-root coordinates.
    pub frame: Rect,
    /// Client area in screen-root coordinates.
    pub client: Rect,
    /// Decoration sizes around the client area.
    ///
    /// `None` means the session cannot report server-side decoration extents or
    /// they have not been published yet; it is not the same as
    /// `Some(FrameExtents::default())`, which says the frame has no
    /// decoration. An adapter reports `Some` when it read the extents (zeros
    /// included) and `None` when the session publishes none.
    pub extents: Option<FrameExtents>,
    pub state: WindowState,
    /// The workspaces the window shows on: `All` for a sticky window, `Set` for a
    /// window the adapter saw on several workspaces, `One` otherwise.
    pub membership: WindowMembership,
    /// The output [`assign_output`] names for the frame.
    pub output: Option<OutputId>,
}

/// Complete observation of one session moment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    /// The open windows the adapter knows and `windows` leaves out. A window it listed before
    /// that is in neither is closed.
    pub elsewhere: Observed<Vec<WindowId>>,
    /// Root window geometry.
    pub screen: Rect,
    pub active_window: Option<WindowId>,
    pub windows: Vec<WindowInfo>,
    /// Active workspace for the session (global, never per-output).
    pub workspace: WorkspaceId,
    pub workspaces: Vec<WorkspaceId>,
    /// The names the window manager gave the workspaces. A workspace it did
    /// not name has an empty name: the adapter does not know the language the
    /// user chose, so the application words the fallback. Names are
    /// presentation-only; the workspace identity remains the opaque index.
    pub workspace_names: Vec<String>,
    /// What tells a workspace from every other one while the session runs, in the order of
    /// `workspaces`: a number can pass to another workspace when one is removed. Empty where the
    /// system gives a workspace no identity, or never gives a number twice.
    pub workspace_keys: Vec<String>,
    pub outputs: Vec<OutputInfo>,
}

impl Snapshot {
    pub fn set_elsewhere(&mut self, ids: Option<Vec<WindowId>>) {
        self.elsewhere = match ids {
            Some(mut ids) => {
                ids.retain(|id| self.window(*id).is_none());
                Observed::Known(ids)
            }
            None => Observed::Unknown(Unobserved::Unread),
        };
    }
    pub fn window(&self, window: WindowId) -> Option<&WindowInfo> {
        self.windows.iter().find(|info| info.window == window)
    }
}

/// Protocol-neutral discovery data, kept separate to preserve `WindowInfo` literals.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WindowMetadata {
    pub title: String,
    pub instance: String,
    pub class: String,
    /// Further names the application uses (for example, its localized name); see
    /// `WindowIdentity::app_names`.
    pub app_names: Vec<String>,
    /// The process that owns the window, when the adapter can name it. The composition root
    /// resolves it to an executable; an absent pid means no executable fact, never an error.
    pub pid: Option<u32>,
    /// Whether the reported process is the application's own; unknown when the adapter named
    /// no process.
    pub own_process: Observed<bool>,
    /// The window this one is transient for, as far as the platform reported it.
    pub parent: ParentRelation,
    pub window_types: Vec<WindowType>,
    /// ICCCM input hint; None means the client did not express a preference.
    pub accepts_input: Option<bool>,
    /// Smallest client-area size the window declares it can be laid out at
    /// (the declared minimum, base and resize increment), in
    /// pixels of the client area, decoration excluded. `None` means the
    /// window declared nothing or the adapter cannot read it; it is not the
    /// same as `Some` of zero.
    pub minimum_size: Option<MinimumClientSize>,
    /// Largest client-area size the window declares it can grow to (`0` means
    /// unlimited on that axis), in pixels of the client area, decoration
    /// excluded. `None` means the window declared no maximum or the adapter
    /// cannot read it.
    pub maximum_size: Option<MaximumClientSize>,
}

/// A window's declared minimum client-area size, already reduced to the
/// smallest size the window accepts (base size and resize increments applied).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MinimumClientSize {
    pub width: u32,
    pub height: u32,
}

/// A window's declared maximum client-area size (`0` means unlimited on that axis).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MaximumClientSize {
    pub width: u32,
    pub height: u32,
}

impl Default for WindowMetadata {
    /// Metadata with nothing read: empty names, and a parent relation not observed.
    fn default() -> Self {
        Self {
            title: String::new(),
            instance: String::new(),
            class: String::new(),
            app_names: Vec::new(),
            pid: None,
            own_process: Observed::Unknown(Unobserved::Unread),
            parent: ParentRelation::Unknown,
            window_types: Vec::new(),
            accepts_input: None,
            minimum_size: None,
            maximum_size: None,
        }
    }
}

impl WindowMetadata {
    /// Marks metadata as Tessera's own: the daemon's `own_pid`, a helper it spawned (see
    /// `tessera_core::own_processes`), or a process running this executable that nobody spawned
    /// (a terminal or launcher start). `executable_of` is the platform's lookup of a pid's
    /// executable; there is no default, so no adapter inherits another platform's.
    #[must_use]
    pub fn with_own_process(
        mut self,
        own_pid: Option<u32>,
        executable_of: impl FnOnce(u32) -> Option<std::path::PathBuf>,
    ) -> Self {
        self.own_process = match (own_pid, self.pid) {
            (Some(own_pid), Some(pid)) => Observed::Known(
                pid == own_pid
                    || tessera_core::own_processes::contains(pid)
                    || tessera_core::own_processes::runs_own_executable(pid, executable_of),
            ),
            _ => Observed::Unknown(Unobserved::Unread),
        };
        self
    }

    /// Constructs metadata from a reported application identifier, used as both
    /// the application instance and class; the rest stays unknown.
    #[must_use]
    pub fn from_app_id(title: Option<String>, app_id: Option<String>) -> Self {
        let app_id = app_id.unwrap_or_default();
        Self {
            title: title.unwrap_or_default(),
            instance: app_id.clone(),
            class: app_id,
            ..Self::default()
        }
    }
}

pub use tessera_core::rules::WindowType;

/// Resolves an application's user-facing name and owning process executable.
pub trait ApplicationName {
    /// Resolves a user-facing name from native application identity and process.
    fn application_name(&self, pid: Option<u32>, app_id: &str) -> Option<String>;

    /// Returns basename of executable running as `pid`, when process can be read.
    fn executable_name(&self, pid: u32) -> Option<String>;
}

/// Returns final component of executable path, excluding Linux deleted marker.
#[must_use]
pub fn executable_name(path: &str) -> Option<String> {
    let path = path.strip_suffix(" (deleted)").unwrap_or(path);
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod window_type_tests {
    use super::WindowType;

    #[test]
    fn only_the_desktop_and_the_dock_name_no_window_to_pick() {
        assert!(!WindowType::Desktop.is_pickable());
        assert!(!WindowType::Dock.is_pickable());
        for window_type in [
            WindowType::Normal,
            WindowType::Dialog,
            WindowType::Utility,
            WindowType::Toolbar,
            WindowType::Splash,
            WindowType::Notification,
            WindowType::PopupMenu,
            WindowType::DropdownMenu,
            WindowType::Menu,
            WindowType::Tooltip,
            WindowType::Unknown,
        ] {
            assert!(window_type.is_pickable(), "{window_type:?}");
        }
    }
}
#[cfg(test)]
mod window_kind_conversion_tests {
    use super::WindowType;
    use tessera_core::rules::WindowKind;

    #[test]
    fn maps_core_window_kinds_to_shared_window_types() {
        assert_eq!(WindowType::from(WindowKind::Standard), WindowType::Normal);
        assert_eq!(WindowType::from(WindowKind::Dialog), WindowType::Dialog);
        assert_eq!(WindowType::from(WindowKind::Palette), WindowType::Utility);
        assert_eq!(
            WindowType::from(WindowKind::SystemSurface),
            WindowType::Unknown
        );
    }
}

#[cfg(test)]
mod assign_output_tests {
    use super::*;
    use rstest::rstest;

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect::new(x, y, width, height).expect("a valid rectangle")
    }

    fn output(id: u64, x: i32, primary: bool) -> OutputInfo {
        OutputInfo {
            identity: None,
            output: OutputId::new(id),
            name: String::new(),
            connector: None,
            frame: Some(rect(x, 0, 100, 100)),
            physical_size: PhysicalSize::Unknown(tessera_core::PhysicalUnknown::NotProvided),
            primary,
            connected: true,
        }
    }

    #[rstest]
    #[case::platform_answer_wins(rect(0, 0, 50, 50), Some(9), Some(9))]
    #[case::largest_part(rect(60, 0, 100, 100), None, Some(2))]
    #[case::tie_goes_to_smallest_id(rect(50, 0, 100, 100), None, Some(1))]
    #[case::no_overlap_goes_to_primary(rect(500, 500, 10, 10), None, Some(2))]
    fn assign_output_cases(
        #[case] frame: Rect,
        #[case] native: Option<u64>,
        #[case] expected: Option<u64>,
    ) {
        // Enumeration order is deliberately reversed: the answer must not depend on it.
        let outputs = [output(2, 100, true), output(1, 0, false)];
        assert_eq!(
            assign_output(frame, &outputs, native.map(OutputId::new)),
            expected.map(OutputId::new)
        );
    }

    #[test]
    fn assign_output_without_framed_outputs_is_none() {
        let unframed = OutputInfo {
            identity: None,
            frame: None,
            ..output(1, 0, true)
        };
        assert_eq!(assign_output(rect(0, 0, 10, 10), &[unframed], None), None);
    }
}

#[cfg(test)]
mod own_process_tests {
    use super::*;

    fn no_exe(_: u32) -> Option<std::path::PathBuf> {
        None
    }

    fn of_pid(pid: u32) -> WindowMetadata {
        WindowMetadata {
            pid: Some(pid),
            ..WindowMetadata::default()
        }
    }

    /// The preferences window process is a child, not the daemon's pid: still never tiled.
    #[test]
    fn a_registered_helper_process_window_is_own() {
        tessera_core::own_processes::register(4_000_002);
        assert!(
            of_pid(4_000_002)
                .with_own_process(Some(1), no_exe)
                .own_process
                .is_known_true()
        );
        assert!(
            !of_pid(4_000_003)
                .with_own_process(Some(1), no_exe)
                .own_process
                .is_known_true()
        );
        assert!(
            of_pid(1)
                .with_own_process(Some(1), no_exe)
                .own_process
                .is_known_true()
        );
        tessera_core::own_processes::forget(4_000_002);
        assert!(
            !of_pid(4_000_002)
                .with_own_process(Some(1), no_exe)
                .own_process
                .is_known_true()
        );
    }

    #[test]
    fn a_window_without_a_process_is_not_known_to_be_own() {
        let unread = Observed::Unknown(Unobserved::Unread);
        let no_pid = WindowMetadata::default().with_own_process(Some(1), no_exe);
        assert_eq!(no_pid.own_process, unread);
        assert_eq!(of_pid(1).with_own_process(None, no_exe).own_process, unread);
    }

    /// A Preferences process started from a terminal is no child of the daemon and has another
    /// pid, but it runs the same executable.
    #[test]
    fn a_process_of_this_executable_outside_the_daemon_is_own() {
        let ours = std::env::current_exe().unwrap();
        let by_exe = |path: std::path::PathBuf| move |_| Some(path);
        assert!(
            of_pid(4_000_004)
                .with_own_process(Some(1), by_exe(ours))
                .own_process
                .is_known_true()
        );
        let other = std::path::PathBuf::from("/bin/sh");
        assert!(
            !of_pid(4_000_004)
                .with_own_process(Some(1), by_exe(other))
                .own_process
                .is_known_true()
        );
    }
}

#[cfg(test)]
mod executable_name_tests {
    use super::executable_name;

    #[test]
    fn executable_name_uses_last_unix_or_windows_component() {
        assert_eq!(executable_name("/usr/bin/firefox"), Some("firefox".into()));
        assert_eq!(
            executable_name(r"C:\Windows\notepad.exe"),
            Some("notepad.exe".into())
        );
    }

    #[test]
    fn executable_name_removes_deleted_marker_and_rejects_empty_components() {
        assert_eq!(
            executable_name("/usr/bin/firefox (deleted)"),
            Some("firefox".into())
        );
        assert_eq!(executable_name(""), None);
        assert_eq!(executable_name("/usr/bin/"), None);
    }
}
