// SPDX-License-Identifier: GPL-3.0-or-later
//! Protocol-neutral application state for Tessera.
//!
//! `Session` owns everything the reducer needs in order to decide what to do
//! with a set of windows on a set of physical outputs. It carries no X11
//! handle, no GTK object, and no localized prose: adapters translate into it
//! and apply the resulting [`crate::layout::Placement`] values.
//!
//! Two notions of "where a window lives" stay deliberately separate:
//!
//! * [`OutputId`] identifies one physical output. Work areas are tracked per
//!   output, so a tiled window never crosses a boundary.
//! * [`WorkspaceId`] identifies one workspace. For example, on XFCE virtual desktops
//!   are global across outputs, so `WorkspaceId` has no per-output variant and
//!   `Session` stores exactly one active workspace. Selecting another workspace
//!   only changes which windows are eligible for tiling.
//!
//! Windows are stored in a `BTreeMap<WindowId, Window>` keyed by id; per-area
//! tiling order is maintained as a `rank` list in [`Area`] so each
//! `(WorkspaceId, OutputId)` area owns its own pane order and sticky windows
//! participate by reference without duplicating window records.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use crate::error::CoreError;
use crate::geometry::{CoordinateSpace, RationalScale, Rect};
use crate::handle::SessionEpoch;
use crate::layout::{LayoutId, WindowId};
use crate::observed::{
    ObsSeq, Observed, Output, OutputProvenance, SessionIntent, Unobserved, Window, Workspace,
};
use crate::resync::SessionValidity;
use crate::rules::WindowPlacementClass;

pub mod arrangement;
mod focus;
pub mod identity;
mod ids;
mod layouts;
pub(crate) mod limit_measurement;
mod limits;
mod membership;
mod placement;
mod policy;
mod presets;
mod renumber;
mod resize;
mod scope;
mod slots;
pub mod topology;
pub use focus::{FocusHistory, MAX_MRU_LEN};
pub use ids::{DisplayId, OutputId, OutputKey, OutputOrderKey, WorkspaceId};
pub use membership::DragOrigin;
pub(crate) use policy::resize_step_in_bounds;
pub use policy::{ArrangementMode, Policy, RESIZE_STEP_PERCENT_BOUNDS, TilingScope};
pub use presets::{LayoutPreset, PresetStore};
pub use scope::{ResolvedScope, TargetOutputPolicy};
pub(crate) use slots::LayoutSlot;
pub use slots::{
    Area, ChosenOverProfile, LayoutAddress, LayoutChoice, LayoutMemory, OutputLayout,
    PreviousLayouts, RememberedLayout, SlotLayout, WorkspaceLayouts,
};

pub use crate::workspace::{WorkspaceRef, WorkspaceScope};
pub use identity::{ApplicationIdentity, IdentityField, RuleSelector, WindowRole};
pub use topology::{TopologyKey, TopologyProfile, TopologyProfileStore};

/// Everything the reducer needs, and nothing the platform owns.
///
/// Defaults: [`TilingScope::AllOutputs`], [`ArrangementMode::Shared`],
/// [`LayoutId::Tall`], [`LayoutOptions::default`], workspace 0, and the
/// Default layout cycle (`tall`, `wide`, `maximized`,
/// `column`).
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Shared policy configuration (replaced whole on toggle or config reload).
    pub policy: Arc<Policy>,
    /// Windows keyed by id; tiling order lives in [`Area::rank`].
    pub windows: BTreeMap<WindowId, Window>,
    pub(crate) active_window: Option<WindowId>,
    /// User-chosen focused output when there is no active window.
    pub focus_choice: Option<OutputId>,
    /// The output the pointer is on, as last observed.
    pub(crate) pointer_output: Observed<OutputId>,
    /// The single workspace shared by every output.
    pub workspace: WorkspaceId,
    /// Session epoch of the active backend connection.
    pub epoch: SessionEpoch,
    /// Whether the last observed snapshot is current or requires resync.
    pub validity: SessionValidity,
    /// Monotonic sequence number incremented on each `Rebuild` observation.
    pub observed_seq: ObsSeq,
    /// Full virtual screen rectangle, used as fallback when no output is connected.
    pub screen: Option<Rect>,
    /// Coordinate space of the full virtual screen, used as fallback when no output is connected.
    pub screen_space: Option<CoordinateSpace>,
    /// Work-area source declared by the backend: whether the platform itself
    /// keeps frames out of the reservations that `work_area` leaves out.
    pub work_area_source: crate::observed::WorkAreaSource,
    /// Which identity field `WindowIdentity::class` carries for the active backend.
    pub class_field: IdentityField,
    /// Connected physical outputs in display order.
    pub outputs: Vec<Output>,
    /// Workspaces reported by the backend.
    pub workspaces: Vec<Workspace>,
    /// The outputs that show the same windows on every workspace, also those unplugged since.
    pub(crate) outputs_on_every_workspace: Vec<OutputId>,
    /// Whether the workspace count is authoritatively known from the backend.
    pub count_known: bool,
    /// Pending session-level intents awaiting snapshot confirmation.
    pub intent: SessionIntent,
    /// Layout selection, custom choice, and options keyed by policy-derived [`LayoutSlot`].
    pub(crate) layouts: BTreeMap<LayoutSlot, SlotLayout>,
    /// What a profile shows on single outputs while all share one layout, over the entry of the
    /// user on every workspace. One that the user chose over stays here until the profile switches.
    pub(crate) profile_covers: BTreeMap<OutputId, SlotLayout>,
    /// Per-`(WorkspaceId, OutputId)` area arena: rank, weights, BSP tree, focus history.
    pub areas: BTreeMap<(WorkspaceId, OutputId), Area>,
    /// Global remembered layout options used while `layout_memory` is `Global`.
    pub(crate) global_remembered_layouts: Vec<RememberedLayout>,
    /// Client sizes measured before Tessera plans geometry for a window.
    pub natural_sizes: crate::natural_size::NaturalSizes,
    /// The layout each slot left through `select-<layout>`, for toggle-back.
    pub previous_layouts: PreviousLayouts,
    /// Currently zoomed window expanded temporarily over its output work area.
    pub zoomed_window: Option<WindowId>,
    /// Floating scratchpad window assigned via `Command::AssignScratchpad`.
    pub scratchpad_window: Option<WindowId>,
    /// Whether the scratchpad window is currently shown.
    pub scratchpad_visible: bool,
    /// Most recently left workspace for back-and-forth switching.
    pub previous_workspace: Option<WorkspaceId>,
    /// Whether presentation mode is active (silences HUD, hides scratchpad, applies smart gaps).
    pub presentation_mode: bool,
    /// Named layout presets persisted across sessions.
    pub presets: PresetStore,
    /// Bounded session-wide MRU focus ring (most recently focused first).
    pub(crate) mru: VecDeque<WindowId>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            policy: Arc::new(Policy::default()),
            windows: BTreeMap::new(),
            active_window: None,
            focus_choice: None,
            pointer_output: Observed::Unknown(Unobserved::Unread),
            workspace: WorkspaceId::new(0),
            epoch: SessionEpoch::initial(),
            validity: SessionValidity::default(),
            observed_seq: ObsSeq::ZERO,
            screen: None,
            screen_space: None,
            work_area_source: crate::observed::WorkAreaSource::PlatformEnforcedReservation,
            class_field: IdentityField::WmClass,
            outputs: Vec::new(),
            workspaces: Vec::new(),
            count_known: false,
            intent: SessionIntent::default(),
            layouts: BTreeMap::new(),
            profile_covers: BTreeMap::new(),
            outputs_on_every_workspace: Vec::new(),
            areas: BTreeMap::new(),
            global_remembered_layouts: Vec::new(),
            natural_sizes: crate::natural_size::NaturalSizes::default(),
            previous_layouts: PreviousLayouts::default(),
            zoomed_window: None,
            scratchpad_window: None,
            scratchpad_visible: false,
            previous_workspace: None,
            presentation_mode: false,
            presets: PresetStore::default(),
            mru: VecDeque::new(),
        }
    }
}

impl Session {
    /// Applies `update` to the session's policy, cloning only if shared.
    pub fn update_policy(&mut self, update: impl FnOnce(&mut Policy)) {
        update(Arc::make_mut(&mut self.policy));
        self.ensure_live_slots();
    }

    /// Configures the resize increment as a fraction (5% = 0.05).
    /// Existing callers retain the default 5% increment.
    pub fn set_resize_step(&mut self, step: f64) -> Result<(), CoreError> {
        let mut next = (*self.policy).clone();
        next.set_resize_step(step)?;
        self.policy = Arc::new(next);
        Ok(())
    }

    /// The focused window. Callers outside the crate change it through
    /// [`Self::record_focus`], which validates the window.
    pub fn active_window(&self) -> Option<WindowId> {
        self.active_window
    }

    /// Whether the layout HUD stays silent: in presentation mode, or while the
    /// focused window is maximized or fullscreen at the OS level by the user.
    /// Such a window holds no tile and covers its output, so a layout notice
    /// over it says nothing. Tessera's Maximized layout only places tile
    /// frames, and the real fullscreen Tessera places is the zoom slot; both
    /// keep the HUD.
    pub fn layout_hud_silenced(&self) -> bool {
        self.presentation_mode
            || self
                .active_window
                .and_then(|id| self.window(id))
                .is_some_and(|window| match self.window_placement(window).class() {
                    WindowPlacementClass::Maximized => true,
                    WindowPlacementClass::Fullscreen => self.zoomed_window != Some(window.id()),
                    _ => false,
                })
    }

    /// Returns the observed output with `id`, if connected.
    pub fn output(&self, id: OutputId) -> Option<&Output> {
        self.outputs.iter().find(|o| o.id == id)
    }

    /// Authoritative workspace count, or `None` when `count_known` is false.
    pub fn workspace_count(&self) -> Option<u32> {
        if self.count_known {
            u32::try_from(self.workspaces.len()).ok()
        } else {
            None
        }
    }

    /// Work area per physical output, computed from observed outputs (or screen fallback).
    pub fn work_areas(&self) -> BTreeMap<OutputId, Rect> {
        if self.outputs.is_empty() {
            let mut map = BTreeMap::new();
            if let Some(screen) = self.screen {
                map.insert(OutputId::new(0), screen);
            }
            return map;
        }
        self.outputs
            .iter()
            .filter_map(|o| {
                o.work_area(self.policy.ignore_menu_bar, self.work_area_source)
                    .map(|area| (o.id, area))
            })
            .collect()
    }

    /// Each output's whole frame, the area under its panels included, for every output
    /// [`Self::work_areas`] lists: what the user knows as the monitor's size. An output whose
    /// frame was not observed has its work area.
    pub fn monitor_frames(&self) -> BTreeMap<OutputId, Rect> {
        self.work_areas()
            .into_iter()
            .map(|(id, area)| (id, self.output(id).and_then(|o| o.frame).unwrap_or(area)))
            .collect()
    }

    fn fallback_screen_space(&self) -> Option<CoordinateSpace> {
        self.screen_space.or_else(|| {
            self.screen
                .map(|s| CoordinateSpace::from_output_with_rotation(s, RationalScale::ONE, None))
        })
    }

    /// The layout cycle order; never empty. Replaced through
    /// [`Self::set_configured_layouts`].
    pub fn configured_layouts(&self) -> &[LayoutId] {
        self.policy.configured_layouts()
    }
}

impl Session {
    /// The number of managed windows visible on the active workspace.
    ///
    /// This is the count the HUD reports: every window Tessera manages on the
    /// workspace the user is looking at, whether it is tiled or floating.
    /// Sticky windows are visible on every workspace and are therefore counted
    /// once; minimized windows are not visible and are not counted.
    pub fn managed_window_count(&self) -> usize {
        self.windows
            .values()
            .filter(|window| self.is_window_visible(window))
            .count()
    }

    /// The number of windows holding a tiling slot on the active workspace,
    /// across every output. Floating windows do not count: the smart margin
    /// keys on this, not on [`Session::managed_window_count`].
    pub fn tiled_window_count(&self) -> usize {
        self.windows
            .values()
            .filter(|window| self.is_window_tiled(window))
            .count()
    }

    /// Whether an open window has an original position that the put-back command can restore.
    pub fn has_moved_windows(&self) -> bool {
        self.windows.values().any(|w| w.model.initial.is_some())
    }

    pub fn window(&self, window: WindowId) -> Option<&Window> {
        self.windows.get(&window)
    }

    pub fn window_mut(&mut self, window: WindowId) -> Option<&mut Window> {
        self.windows.get_mut(&window)
    }

    pub fn output_work_area(&self, output: OutputId) -> Option<Rect> {
        if self.outputs.is_empty() {
            return (output == OutputId::new(0))
                .then_some(self.screen)
                .flatten();
        }
        self.output(output)
            .and_then(|o| o.work_area(self.policy.ignore_menu_bar, self.work_area_source))
    }

    /// Returns the coordinate space for `output`.
    pub fn output_coordinate_space(&self, output: OutputId) -> Option<CoordinateSpace> {
        if self.outputs.is_empty() {
            return (output == OutputId::new(0))
                .then(|| self.fallback_screen_space())
                .flatten();
        }
        self.output(output)
            .and_then(|o| o.coordinate_space(self.policy.ignore_menu_bar, self.work_area_source))
    }

    /// Registers or replaces one output's work area (test helper / direct setup).
    pub fn set_work_area(&mut self, output: OutputId, work_area: Rect) {
        if let Some(existing) = self.outputs.iter_mut().find(|o| o.id == output) {
            existing.reported_work_area = Some(work_area);
            existing.work_area_provenance = Some(OutputProvenance::Fresh);
            if existing.frame.is_none() {
                existing.frame = Some(work_area);
            }
        } else {
            self.outputs.push(Output {
                physical_size: crate::PhysicalSize::Unknown(crate::PhysicalUnknown::NotProvided),
                id: output,
                key: OutputKey::new(format!("output-{}", output.raw())),
                name: format!("output-{}", output.raw()),
                connector: None,
                frame: Some(work_area),
                reported_work_area: Some(work_area),
                work_area_provenance: Some(OutputProvenance::Fresh),
                scale: Some(RationalScale::ONE),
                rotation: None,
                primary: self.outputs.is_empty(),
                builtin: false,
            });
        }
        self.ensure_live_slots();
    }

    /// Registers or replaces one output's coordinate space and synchronizes its work area.
    pub fn set_coordinate_space(&mut self, output: OutputId, space: CoordinateSpace) {
        let bounds = space.bounds();
        if let Some(existing) = self.outputs.iter_mut().find(|o| o.id == output) {
            existing.scale = Some(space.scale());
            existing.rotation = space.rotation();
            if let Some(rect) = bounds {
                existing.reported_work_area = Some(rect);
                existing.work_area_provenance = Some(OutputProvenance::Fresh);
                if existing.frame.is_none() {
                    existing.frame = Some(rect);
                }
            }
        } else {
            self.outputs.push(Output {
                physical_size: crate::PhysicalSize::Unknown(crate::PhysicalUnknown::NotProvided),
                id: output,
                key: OutputKey::new(format!("output-{}", output.raw())),
                name: format!("output-{}", output.raw()),
                connector: None,
                frame: bounds,
                reported_work_area: bounds,
                work_area_provenance: bounds.map(|_| OutputProvenance::Fresh),
                scale: Some(space.scale()),
                rotation: space.rotation(),
                primary: self.outputs.is_empty(),
                builtin: false,
            });
        }
        self.ensure_live_slots();
    }

    /// Drops one output's work area and coordinate space; `true`
    /// when an output was removed.
    pub fn remove_output_geometry(&mut self, output: OutputId) -> bool {
        let before = self.outputs.len();
        self.outputs.retain(|o| o.id != output);
        self.outputs.len() != before
    }

    /// Whether the tiling scope allows touching `output`.
    pub fn scope_contains(&self, output: OutputId) -> bool {
        match self.policy.scope {
            TilingScope::AllOutputs => true,
            TilingScope::Output(scoped) => scoped == output,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observed::Observed;
    use crate::rules::{PlacementVerdict, UntiledReason};

    #[test]
    fn clearing_focus_keeps_history_while_recording_none_seeds_it() {
        let output = OutputId::new(1);
        let workspace = WorkspaceId::new(0);
        let mut seeded = Session {
            windows: BTreeMap::from([(
                WindowId::new(1),
                Window::new(WindowId::new(1), output, workspace),
            )]),
            ..Session::default()
        };
        // Focus assigned without history, as an in-crate writer of the field would.
        seeded.active_window = Some(WindowId::new(1));
        let mut cleared = seeded.clone();

        seeded.record_focus(None).unwrap();
        cleared.clear_active_window();

        assert_eq!(seeded.active_window(), None);
        assert_eq!(cleared.active_window(), None);
        assert_eq!(
            seeded.focus_history_on(output).and_then(|h| h.current),
            Some(WindowId::new(1))
        );
        assert!(cleared.focus_history_on(output).is_none());
        assert_eq!(cleared.focus_choice, None);
    }

    #[test]
    fn record_focus_twice_keeps_previous_and_current() {
        let (output, workspace) = (OutputId::new(1), WorkspaceId::new(0));
        let (a, b) = (WindowId::new(1), WindowId::new(2));
        let mut state = Session {
            windows: BTreeMap::from([
                (a, Window::new(a, output, workspace)),
                (b, Window::new(b, output, workspace)),
            ]),
            ..Session::default()
        };

        state.record_focus(Some(a)).unwrap();
        state.record_focus(Some(b)).unwrap();
        state.record_focus(Some(b)).unwrap();

        let history = state.focus_history_on(output).unwrap();
        assert_eq!(history.previous, Some(a));
        assert_eq!(history.current, Some(b));
        assert_eq!(
            state.record_focus(Some(WindowId::new(9))),
            Err(CoreError::UnknownWindow(WindowId::new(9)))
        );
    }

    #[test]
    fn own_process_windows_never_join_the_tiling_layout() {
        let output = OutputId::new(1);
        let workspace = WorkspaceId::new(0);
        let own_id = WindowId::new(1);
        let other_id = WindowId::new(2);
        let mut own = Window::new(own_id, output, workspace);
        own.observed.own_process = Observed::Known(true);
        let other = Window::new(other_id, output, workspace);
        let state = Session {
            windows: BTreeMap::from([(own_id, own.clone()), (other_id, other)]),
            workspace,
            ..Session::default()
        };

        let own_process = PlacementVerdict::Untiled(UntiledReason::OwnProcess);
        assert_eq!(own.placement(), own_process);
        assert_eq!(state.window_placement(&own), own_process);
        assert!(!state.is_window_tiled(&own));
        assert_eq!(state.tiled_window_ids(output), [other_id]);
    }
    #[test]
    fn a_window_on_another_space_is_away_from_the_layout_and_not_minimized() {
        let (output, workspace) = (OutputId::new(1), WorkspaceId::new(0));
        let window = |id, off_space| {
            let mut w = Window::new(WindowId::new(id), output, workspace);
            w.observed.off_space = Observed::Known(off_space);
            (WindowId::new(id), w)
        };
        let mut state = Session {
            windows: BTreeMap::from([window(1, false), window(2, true), window(3, false)]),
            workspace,
            ..Session::default()
        };

        let away = state.window(WindowId::new(2)).unwrap();
        assert!(away.observed.minimized.is_known_false());
        assert!(!away.is_visible_on(workspace));
        assert_eq!(
            away.placement(),
            PlacementVerdict::Untiled(UntiledReason::OffSpace)
        );
        assert!(!away.is_tiled_on(workspace));
        assert_eq!(
            state.tiled_window_ids(output),
            [WindowId::new(1), WindowId::new(3)]
        );

        // Back on this Space, it takes the slot its place in the order gives it.
        state
            .window_mut(WindowId::new(2))
            .unwrap()
            .observed
            .off_space = Observed::Known(false);
        assert_eq!(
            state.tiled_window_ids(output),
            [WindowId::new(1), WindowId::new(2), WindowId::new(3)]
        );
    }

    #[test]
    fn output_key_survives_reorder() {
        let first_id = OutputId::new(1);
        let reordered_id = OutputId::new(2);
        let first_key = OutputKey::new("DP-1:DELL-U2720Q");
        let reordered_key = OutputKey::new("DP-1:DELL-U2720Q");

        assert_ne!(first_id, reordered_id);
        assert_eq!(first_key, reordered_key);
        assert_eq!(first_key.as_str(), "DP-1:DELL-U2720Q");
    }
}
