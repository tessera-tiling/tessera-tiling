// SPDX-License-Identifier: GPL-3.0-or-later
//! Observed session state: what the window manager / compositor reports.
//!
//! Only [`Session::observe`] mutates the observed half of [`Session`].

use std::fmt;
use std::sync::Arc;

use crate::geometry::{CoordinateSpace, Insets, RationalScale, Rect, Rotation};
use crate::layout::WindowId;
use crate::model::{
    ApplicationIdentity, IdentityField, OutputId, OutputKey, WindowRole, WorkspaceId,
};
use crate::overflow::{LearnedMaximum, LearnedMinimum};
use crate::rules::{FloatReason, PlacementVerdict, WindowRuleSet, placement_verdict};
use crate::workspace::WorkspaceRef;
mod float;
mod intent;
mod knowledge;
mod observe;
pub use float::{FloatCause, OverflowFloat};
pub use intent::{
    FocusIntent, FocusOrigin, Intent, MoveIntent, MoveOperation, MoveOrigin, SessionIntent,
    WindowIntent, WindowIntentKind, WindowMove,
};
pub use knowledge::{Observed, ParentRelation, Unobserved};
pub use observe::{ObservedChange, ObservedDelta, ObservedSnapshot};

/// Monotonic sequence number incremented on every `Rebuild` observation.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ObsSeq(u64);

impl ObsSeq {
    pub const ZERO: Self = Self(0);

    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u64 {
        self.0
    }

    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

impl fmt::Display for ObsSeq {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "obs:{}", self.0)
    }
}

/// Who guarantees that a window stays out of the reservations the backend's
/// work area leaves out.
///
/// Every adapter declares its source at the binding; there is no default, so a
/// new adapter cannot silently claim one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkAreaSource {
    /// The platform enforces the reservations itself: its work area already
    /// excludes them, and a frame planned over one comes back clamped, so
    /// tiling over a reservation is never an option for the caller.
    PlatformEnforcedReservation,
    /// The platform lets a frame cover a reservation; Tessera must keep
    /// windows out of the reserved edges itself.
    TesseraComputedFromReservations,
}

/// Provenance tag for a normalized output geometry value.
///
/// Records whether the value came directly from the adapter's current read or
/// is a last-known fallback carried forward because the latest read failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputProvenance {
    /// Value read successfully by the adapter this cycle.
    Fresh,
    /// Latest read failed; this is the last successfully read value.
    Stale,
}

/// An output's physical size as the backend's platform API reported it.
///
/// Only a value the platform reported and that passed the plausibility check
/// is `Reported`; nothing is ever guessed and labelled physical.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PhysicalSize {
    /// Millimetres from the platform, oriented like the logical frame.
    Reported {
        width_mm: u32,
        height_mm: u32,
    },
    Unknown(PhysicalUnknown),
}

/// Why an output's physical size is unknown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PhysicalUnknown {
    /// The platform has a source but gave no value for this output.
    NotProvided,
    /// The platform reported a value that fails the plausibility check (zero,
    /// or a density outside the accepted range), as virtual displays and
    /// projectors often do.
    Implausible,
    /// The adapter has no public source for the physical size.
    Unsupported,
}

/// One connected physical output as observed by the backend.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Output {
    pub id: OutputId,
    pub key: OutputKey,
    pub name: String,
    /// The physical connector (`DP-2`, `eDP-1`) as the backend observed it; `None` where the
    /// platform exposes no connector. Never derived from [`OutputKey`]: that is the persistence
    /// key and may carry serials.
    pub connector: Option<String>,
    pub frame: Option<Rect>,
    pub reported_work_area: Option<Rect>,
    /// Whether `reported_work_area` is this cycle's read or a carried-forward
    /// last-known area; `None` exactly when there is no work area.
    pub work_area_provenance: Option<OutputProvenance>,
    /// The scale the backend read; `None` when it could not read one, never a
    /// guessed 1×.
    pub scale: Option<RationalScale>,
    pub rotation: Option<Rotation>,
    pub physical_size: PhysicalSize,
    pub primary: bool,
    pub builtin: bool,
}

impl Output {
    /// Effective work area for this output given the menu-bar and strut policy.
    ///
    /// When `ignore_menu_bar` is enabled and the work-area source is
    /// [`WorkAreaSource::TesseraComputedFromReservations`], the full output frame
    /// is used instead of the reported work area.
    pub fn work_area(&self, ignore_menu_bar: bool, source: WorkAreaSource) -> Option<Rect> {
        if ignore_menu_bar && source == WorkAreaSource::TesseraComputedFromReservations {
            self.frame
        } else {
            self.reported_work_area
        }
    }

    /// Coordinate space derived from this output's effective work area, scale
    /// and rotation; `None` while the scale is unread, so no frame is mapped
    /// into the output through an assumed 1×.
    pub fn coordinate_space(
        &self,
        ignore_menu_bar: bool,
        source: WorkAreaSource,
    ) -> Option<CoordinateSpace> {
        let scale = self.scale?;
        self.work_area(ignore_menu_bar, source)
            .map(|area| CoordinateSpace::from_output_with_rotation(area, scale, self.rotation))
    }
}

/// One workspace reported by the backend.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
}

/// Which workspace(s) a window belongs to.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum WindowMembership {
    One(WorkspaceId),
    /// Several, but not all, workspaces (a KWin window on two desktops). Build it
    /// with [`Self::set`]: the members are sorted and distinct.
    Set(Arc<[WorkspaceId]>),
    All,
    /// The platform did not report the window's workspaces: it is on none that Tessera can
    /// name, so it is never laid out on one and never counted as sticky.
    Unknown(Unobserved),
}

impl WindowMembership {
    /// The members of `workspaces`, sorted and deduplicated: `One` for a single
    /// workspace, `Set` otherwise (an empty set is a window on no workspace).
    pub fn set(workspaces: impl IntoIterator<Item = WorkspaceId>) -> Self {
        let mut members: Vec<WorkspaceId> = workspaces.into_iter().collect();
        members.sort_unstable();
        members.dedup();
        match members[..] {
            [only] => Self::One(only),
            _ => Self::Set(members.into()),
        }
    }

    /// The membership of a window from the workspaces its platform lists and its sticky fact:
    /// a window known sticky is on all of them, whatever it lists; otherwise an unknown input
    /// gives an unknown membership, and a known list gives its members ([`Self::set`]). The
    /// adapter translates a protocol sentinel (an all-desktops number, an empty list meaning
    /// every desktop) into these two inputs first.
    pub fn from_native(workspaces: Observed<&[WorkspaceId]>, sticky: Observed<bool>) -> Self {
        match (workspaces, sticky) {
            (_, Observed::Known(true)) => Self::All,
            (_, Observed::Unknown(why)) | (Observed::Unknown(why), _) => Self::Unknown(why),
            (Observed::Known(listed), Observed::Known(false)) => Self::set(listed.iter().copied()),
        }
    }

    pub const fn is_sticky(&self) -> bool {
        matches!(self, Self::All)
    }

    pub fn contains(&self, workspace: WorkspaceId) -> bool {
        match self {
            Self::All => true,
            Self::One(ws) => ws.raw() == workspace.raw(),
            Self::Set(members) => members.contains(&workspace),
            Self::Unknown(_) => false,
        }
    }

    /// The workspace the window is shown on, seen from `active`: `active` when the
    /// window is a member of it, otherwise its lowest member (`active` for a window
    /// on no workspace or on workspaces that were not reported).
    pub fn workspace_or(&self, active: WorkspaceId) -> WorkspaceId {
        match self {
            Self::One(ws) => *ws,
            Self::All | Self::Unknown(_) => active,
            Self::Set(members) if members.contains(&active) => active,
            Self::Set(members) => members.first().copied().unwrap_or(active),
        }
    }
}

impl From<WorkspaceId> for WindowMembership {
    fn from(workspace: WorkspaceId) -> Self {
        Self::One(workspace)
    }
}

/// Protocol-neutral window identity strings (title-free by construction).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WindowIdentity {
    pub instance: Arc<str>,
    pub class: Arc<str>,
    pub app_names: Arc<[Arc<str>]>,
    /// Basename of the executable of the process that owns the window; empty when the
    /// platform gave no pid or the executable could not be read. It matches the
    /// `process_name` selector, so a rule can name a program whatever class it reports.
    ///
    /// Limits: an interpreter (`java`, `python`, `node`) names the runtime, not the
    /// program; a PWA or any other window of a browser names the browser; on Windows a UWP
    /// window names `ApplicationFrameHost.exe`; a Flatpak or Snap app seen from outside its
    /// sandbox may name a launcher or a stub; a remote X11 client names no local process.
    pub executable: Arc<str>,
    pub class_field: IdentityField,
}

/// Last known evidence for one window number, independent of rule matching.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WindowOwner {
    class: Arc<str>,
    executable: Arc<str>,
}

impl WindowOwner {
    pub(crate) fn replaced(&self, class: &str, executable: &str) -> bool {
        !self.class.is_empty()
            && !class.is_empty()
            && self.class.as_ref() != class
            && (self.executable.is_empty()
                || executable.is_empty()
                || self.executable.as_ref() != executable)
    }

    /// Remember nonempty fields through gaps, dropping old evidence on replacement.
    pub fn observe(&mut self, class: &str, executable: &str) -> bool {
        let replaced = self.replaced(class, executable);
        if !class.is_empty() && self.class.as_ref() != class {
            self.class = Arc::from(class);
        }
        if (replaced || !executable.is_empty()) && self.executable.as_ref() != executable {
            self.executable = Arc::from(executable);
        }
        replaced
    }
}

impl Default for WindowIdentity {
    fn default() -> Self {
        Self {
            instance: Arc::from(""),
            class: Arc::from(""),
            app_names: Arc::from([]),
            executable: Arc::from(""),
            class_field: IdentityField::WmClass,
        }
    }
}

impl WindowIdentity {
    /// Derives protocol-neutral application identity from this window's strings.
    pub fn application_identity(&self) -> ApplicationIdentity {
        let mut identity = ApplicationIdentity::new();
        if !self.class.is_empty() {
            identity.reported_class = Some(self.class.to_string());
            identity = match self.class_field {
                IdentityField::BundleId => identity.with_bundle_id(&*self.class),
                IdentityField::AppId => identity.with_app_id(&*self.class),
                IdentityField::ProcessName => identity.with_process_name(&*self.class),
                IdentityField::AppUserModelId => identity.with_app_user_model_id(&*self.class),
                IdentityField::WmClass | IdentityField::Any => identity.with_wm_class(&*self.class),
            };
        }
        if !self.executable.is_empty() {
            identity = identity.with_process_name(&*self.executable);
        }
        identity
    }
}

/// Whether observed window state means fully maximized rather than fullscreen.
pub const fn window_is_maximized(horizontal: bool, vertical: bool, fullscreen: bool) -> bool {
    horizontal && vertical && !fullscreen
}
/// Observed state of one top-level window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedWindow {
    pub id: WindowId,
    pub output: OutputId,
    pub membership: WindowMembership,
    pub frame: Option<Rect>,
    pub client: Option<Rect>,
    /// Frame extents: `Some` of zero insets is a reported borderless frame, `None` means
    /// the platform did not report extents.
    pub extents: Option<Insets>,
    pub identity: WindowIdentity,
    /// Whether this process owns the window; a known own window is never managed by the core.
    pub own_process: Observed<bool>,
    pub minimized: Observed<bool>,
    pub off_space: Observed<bool>,
    pub fullscreen: Observed<bool>,
    pub maximized: Observed<bool>,
    /// The window this one is transient for, as far as the platform reported it.
    pub parent: ParentRelation,
    pub modal: Observed<bool>,
    pub fixed_size: Observed<bool>,
    pub minimum_size: Option<LearnedMinimum>,
    pub maximum_size: Option<LearnedMaximum>,
}

/// Window title wrapper whose `Debug` output always redacts the text.
#[derive(Clone, Default, Eq, PartialEq)]
pub struct WindowTitle(Arc<str>);

impl WindowTitle {
    pub fn new(title: impl AsRef<str>) -> Self {
        Self(Arc::from(title.as_ref()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for WindowTitle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("WindowTitle(<redacted>)")
    }
}

/// Frame immediately before the first change Tessera made.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Eq, PartialEq)]
pub struct InitialFrame {
    pub frame: Rect,
    pub extents: Option<Insets>,
}

/// Model-owned per-window state that survives `Rebuild` observations.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WindowModel {
    user_float: Option<bool>,
    rule_float: FloatReason,
    overflow_float: Option<OverflowFloat>,
    pub deferred_rules: Option<Arc<WindowRuleSet>>,
    pub waiting_for_rule_destination: bool,
    pub initial: Option<InitialFrame>,
    pub learned_minimum: Option<LearnedMinimum>,
    pub declared_minimum: Option<LearnedMinimum>,
    pub learned_maximum: Option<LearnedMaximum>,
    pub declared_maximum: Option<LearnedMaximum>,
    pub(crate) limit_measurement: crate::model::limit_measurement::LimitMeasurement,
    /// What smaller clamps seen so far say about a ceiling (see `CeilingWitness`).
    pub ceiling_witness: crate::conciliation::CeilingWitness,
    /// What the clamps seen so far say about a floor (see `FloorWitness`).
    pub floor_witness: crate::conciliation::FloorWitness,
}

/// One top-level window in [`Session`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Window {
    pub observed: ObservedWindow,
    pub intent: WindowIntent,
    pub model: WindowModel,
}

mod first_frame;
pub use first_frame::matching_frame;

impl Window {
    /// A window with neutral defaults: no frame, empty identity strings, every
    /// flag known off, no parent and `One(workspace)` membership.
    pub fn new(id: WindowId, output: OutputId, workspace: WorkspaceId) -> Self {
        Self {
            observed: ObservedWindow {
                id,
                output,
                membership: WindowMembership::One(workspace),
                frame: None,
                client: None,
                extents: None,
                identity: WindowIdentity::default(),
                own_process: Observed::Known(false),
                minimized: Observed::Known(false),
                off_space: Observed::Known(false),
                fullscreen: Observed::Known(false),
                maximized: Observed::Known(false),
                parent: ParentRelation::KnownNone,
                modal: Observed::Known(false),
                fixed_size: Observed::Known(false),
                minimum_size: None,
                maximum_size: None,
            },
            intent: WindowIntent::default(),
            model: WindowModel::default(),
        }
    }

    pub const fn id(&self) -> WindowId {
        self.observed.id
    }

    /// The output the window is on. A pending move intent wins over the
    /// observed value until a newer snapshot confirms it, so the observed
    /// half changes only inside [`Session::observe`].
    pub const fn output(&self) -> OutputId {
        match &self.intent.output {
            Some(intent) => intent.value,
            None => self.observed.output,
        }
    }

    /// Whether a move to another output or workspace was asked for and is not seen yet.
    pub const fn is_moving(&self) -> bool {
        self.intent.output.is_some() || self.intent.workspace.is_some()
    }

    pub const fn is_sticky(&self) -> bool {
        self.observed.membership.is_sticky()
    }

    pub const fn is_transient(&self) -> bool {
        self.observed.parent.is_transient()
    }

    /// Observed client dimensions in pixels, or `(0, 0)` when no client rect is recorded.
    pub fn client_size(&self) -> (u32, u32) {
        self.observed
            .client
            .map_or((0, 0), |rect| (rect.width(), rect.height()))
    }

    /// Whether the window is visible on `workspace` based purely on observed state.
    pub fn is_visible_on(&self, workspace: WorkspaceId) -> bool {
        !self.observed.minimized.is_known_true()
            && !self.observed.off_space.is_known_true()
            && self.observed.membership.contains(workspace)
    }

    /// The placement projection of the window on observed state alone (see
    /// [`placement_verdict`](crate::rules::placement_verdict)).
    pub fn placement(&self) -> PlacementVerdict {
        placement_verdict(self, self.observed.minimized, &self.observed.membership)
    }

    /// The tiling state of the window, on its observed state.
    pub fn placement_class(&self) -> crate::rules::WindowPlacementClass {
        self.placement().class()
    }

    /// Whether the window takes a tiling slot on `workspace`: its class is tiled and it
    /// belongs to that workspace.
    pub fn is_tiled_on(&self, workspace: WorkspaceId) -> bool {
        self.placement_class() == crate::rules::WindowPlacementClass::Tiled
            && self.observed.membership.contains(workspace)
    }

    pub fn application_identity(&self) -> ApplicationIdentity {
        self.observed.identity.application_identity()
    }

    pub const fn window_role(&self) -> WindowRole {
        if self.observed.modal.is_known_true() {
            WindowRole::Modal
        } else if self.observed.parent.is_transient() {
            WindowRole::Dialog
        } else {
            WindowRole::Normal
        }
    }

    pub fn workspace_ref(&self, active_workspace: WorkspaceId) -> WorkspaceRef {
        WorkspaceRef::global(self.observed.membership.workspace_or(active_workspace))
    }
}

#[cfg(test)]
mod tests {
    use super::{Observed, Unobserved, WindowMembership, WorkspaceId, window_is_maximized};

    type Case<'a> = (
        Observed<&'a [WorkspaceId]>,
        Observed<bool>,
        WindowMembership,
    );

    #[test]
    fn membership_from_native_workspaces_and_sticky() {
        let one = [WorkspaceId::new(1)];
        let two = [WorkspaceId::new(2), WorkspaceId::new(1)];
        let unread = Unobserved::Unread;
        let cases: [Case<'_>; 6] = [
            (
                Observed::Known(&one),
                Observed::Known(true),
                WindowMembership::All,
            ),
            (
                Observed::Unknown(unread),
                Observed::Known(true),
                WindowMembership::All,
            ),
            (
                Observed::Known(&one),
                Observed::Known(false),
                WindowMembership::One(WorkspaceId::new(1)),
            ),
            (
                Observed::Known(&two),
                Observed::Known(false),
                WindowMembership::set(two),
            ),
            (
                Observed::Known(&one),
                Observed::Unknown(unread),
                WindowMembership::Unknown(unread),
            ),
            (
                Observed::Unknown(Unobserved::Unsupported),
                Observed::Known(false),
                WindowMembership::Unknown(Unobserved::Unsupported),
            ),
        ];
        for (workspaces, sticky, expected) in cases {
            assert_eq!(
                WindowMembership::from_native(workspaces, sticky),
                expected,
                "{workspaces:?} sticky {sticky:?}"
            );
        }
    }

    #[test]
    fn maximum_requires_both_axes_and_excludes_fullscreen() {
        assert!(!window_is_maximized(true, false, false));
        assert!(!window_is_maximized(false, true, false));
        assert!(window_is_maximized(true, true, false));
        assert!(!window_is_maximized(true, true, true));
    }
}
