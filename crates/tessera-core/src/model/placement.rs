// SPDX-License-Identifier: GPL-3.0-or-later
use crate::error::CoreError;
use crate::geometry::Rect;
use crate::layout::bsp::BspTree;
use crate::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, OutputWidth, Placement, WindowId,
    WindowTile, compute_layout_with_bsp_tree, compute_layout_with_floors,
    compute_layout_with_weights, weight_slot_count,
};
use crate::overflow::{LearnedMaximum, LearnedMinimum};

use super::{OutputId, Session};

impl Session {
    /// Whether `output` currently has the zoomed window.
    fn is_output_zoomed(&self, output: OutputId) -> bool {
        self.zoomed_window.is_some_and(|zoomed| {
            self.window(zoomed)
                .is_some_and(|win| win.output() == output && win.is_tiled_on(self.workspace))
        })
    }

    /// The layout request every placement computation of this state shares.
    ///
    /// `ceiling_widths` and `ceiling_heights` are the per-window maximums the
    /// caller collected; they ride on the request so every layout path sees
    /// them without a second argument list.
    pub(super) fn layout_request<'a>(
        &self,
        output: OutputId,
        layout: LayoutId,
        area: Rect,
        windows: &'a [WindowTile],
        options: &'a LayoutOptions,
        global_visible_window_count: usize,
    ) -> LayoutRequest<'a> {
        let smart_gaps = if self.presentation_mode {
            crate::layout::SmartGapsMode::SingleOrZoomed
        } else {
            self.policy.smart_gaps
        };
        LayoutRequest {
            layout,
            area,
            windows,
            options,
            frame_margins: self.policy.window_frame_margins,
            global_visible_window_count,
            minimum_size: self.policy.window_minimum_size,
            smart_gaps,
            zoomed: self.is_output_zoomed(output),
            ceiling_widths: &[],
            ceiling_heights: &[],
            width: self.output(output).map_or_else(
                || OutputWidth::estimated(area.width()),
                |seen| {
                    OutputWidth::from_physical(
                        seen.physical_size,
                        seen.frame.map_or(area.width(), Rect::width),
                    )
                },
            ),
            width_limits: self.policy.width_limits,
        }
    }

    /// Tiles one output inside its own work area, ignoring the scope.
    ///
    /// Windows are eligible when they live on this output and
    /// [`crate::observed::Window::is_tiled_on`] the active workspace (a sticky
    /// window floats and holds no slot).
    pub fn placements_for_output(&self, output: OutputId) -> Result<Vec<Placement>, CoreError> {
        let options = self.effective(Some(output)).options;
        self.shown_arrangement(output, options, None, None)
            .map(|(_, _, placements)| placements)
    }

    pub(super) fn shown_arrangement(
        &self,
        output: OutputId,
        options: LayoutOptions,
        tree: Option<&BspTree>,
        weights: Option<&[u16]>,
    ) -> Result<(LayoutId, LayoutOptions, Vec<Placement>), CoreError> {
        let work_area = self
            .output_work_area(output)
            .ok_or(CoreError::UnknownOutput(output))?;
        let layout = self.effective(Some(output)).layout();
        if !self.policy.tiling_enabled {
            return Ok((layout, options, Vec::new()));
        }
        let tiles = self.tiles_for_output(output);
        let global_visible_window_count = self.tiled_window_count();
        let floors_of = |tiles: &[WindowTile]| {
            self.floors(
                tiles,
                |minimum| minimum.width,
                self.policy.window_minimum_size.width,
            )
        };
        let height_floors_of = |tiles: &[WindowTile]| {
            self.floors(
                tiles,
                |minimum| minimum.height,
                self.policy.window_minimum_size.height,
            )
        };
        let ceilings_of = |tiles: &[WindowTile]| self.ceilings(tiles, |maximum| maximum.width);
        let height_ceilings_of =
            |tiles: &[WindowTile]| self.ceilings(tiles, |maximum| maximum.height);
        if let Some(zoomed) = self.zoomed_window
            && self.is_output_zoomed(output)
        {
            let zoomed_tile = [WindowTile { window: zoomed }];
            let zoomed_ceilings = ceilings_of(&zoomed_tile);
            let zoomed_height_ceilings = height_ceilings_of(&zoomed_tile);
            let mut request = self.layout_request(
                output,
                LayoutId::Maximized,
                work_area,
                &zoomed_tile,
                &options,
                global_visible_window_count,
            );
            request.ceiling_widths = &zoomed_ceilings;
            request.ceiling_heights = &zoomed_height_ceilings;
            if request.smart_gaps == crate::layout::SmartGapsMode::SingleTiled && tiles.len() > 1 {
                request.smart_gaps = crate::layout::SmartGapsMode::Off;
            }
            return compute_layout_with_floors(
                request,
                &floors_of(&zoomed_tile),
                &height_floors_of(&zoomed_tile),
            )
            .map(|placements| (LayoutId::Maximized, options, placements))
            .map_err(CoreError::Layout);
        }
        if layout == LayoutId::Bsp {
            let default_tree = self.reconciled_bsp_tree(output, &tiles);
            let tree = tree.unwrap_or(&default_tree);
            return self
                .bsp_placements(output, work_area, &options, &tiles, tree)
                .map(|placements| (layout, options, placements))
                .map_err(CoreError::Layout);
        }
        let tile_floors = floors_of(&tiles);
        let tile_height_floors = height_floors_of(&tiles);
        let tile_ceilings = ceilings_of(&tiles);
        let tile_height_ceilings = height_ceilings_of(&tiles);
        let stored = weight_slot_count(layout, tiles.len())
            .and_then(|slots| {
                self.areas
                    .get(&self.area_key(self.workspace, output))
                    .and_then(|area| area.weights.get(&layout))
                    .filter(|weights| weights.len() == slots)
            })
            .map_or(&[][..], Vec::as_slice);
        let weights = weights.unwrap_or(stored);
        let mut request = self.layout_request(
            output,
            layout,
            work_area,
            &tiles,
            &options,
            global_visible_window_count,
        );
        request.ceiling_widths = &tile_ceilings;
        request.ceiling_heights = &tile_height_ceilings;
        let placements = if weight_slot_count(layout, tiles.len()).is_some() {
            compute_layout_with_weights(request, &tile_floors, &tile_height_floors, weights)
        } else {
            compute_layout_with_floors(request, &tile_floors, &tile_height_floors)
        }?;
        if !matches!(
            layout,
            LayoutId::Floating | LayoutId::Maximized | LayoutId::TwoPane | LayoutId::TwoPaneRight
        ) && !placements_fit(
            work_area,
            &tiles,
            &placements,
            &tile_floors,
            &tile_height_floors,
            &tile_ceilings,
            &tile_height_ceilings,
        ) {
            return Err(CoreError::Layout(LayoutError::FloorsExceedArea));
        }
        Ok((layout, options, placements))
    }

    /// Computes the tiled placements for `output` and transforms their frames
    /// into the output's native coordinate space (applying scale and rotation
    /// with shared-edge quantization).
    pub fn native_placements_for_output(
        &self,
        output: OutputId,
    ) -> Result<Vec<Placement>, CoreError> {
        let space = self
            .output_coordinate_space(output)
            .ok_or(CoreError::UnknownOutput(output))?;
        let placements = self.placements_for_output(output)?;
        placements
            .into_iter()
            .map(|p| {
                let frame = space
                    .to_local_rect(p.frame)
                    .map_err(|_| CoreError::Layout(LayoutError::DegenerateGeometry))?;
                Ok(Placement {
                    window: p.window,
                    frame,
                })
            })
            .collect()
    }

    /// The output's BSP tree matched to its tiles.
    ///
    /// Windows that left the tiling are removed and missing ones join as the
    /// newest leaf (dwindle: the shape depends on arrival order only, never on
    /// focus).
    pub(super) fn reconciled_bsp_tree(&self, output: OutputId, tiles: &[WindowTile]) -> BspTree {
        let mut tree = self
            .areas
            .get(&self.area_key(self.workspace, output))
            .and_then(|area| area.bsp.clone())
            .unwrap_or_default();
        let eligible: Vec<WindowId> = tiles.iter().map(|tile| tile.window).collect();
        for id in tree.windows() {
            if !eligible.contains(&id) {
                tree.remove(id);
            }
        }
        for id in &eligible {
            tree.insert(*id);
        }
        tree
    }

    pub(crate) fn allocation_order(&self, output: OutputId) -> Vec<WindowId> {
        if self.effective(Some(output)).layout() == LayoutId::Bsp {
            self.reconciled_bsp_tree(output, &self.tiles_for_output(output))
                .windows()
        } else {
            self.tiled_window_ids(output)
        }
    }

    /// Returns the first refusal in proposed frames from an external layout.
    #[must_use]
    pub fn script_frames_refusal(
        &self,
        output: OutputId,
        placements: &[Placement],
    ) -> Option<LayoutError> {
        let Some(area) = self.output_work_area(output) else {
            return Some(LayoutError::DegenerateGeometry);
        };
        for (index, placement) in placements.iter().enumerate() {
            let frame = placement.frame;
            if !self
                .window(placement.window)
                .is_some_and(|window| window.output() == output && self.is_window_tiled(window))
                || area.intersection(frame) != Some(frame)
                || placements[..index]
                    .iter()
                    .any(|other| other.window == placement.window)
            {
                return Some(LayoutError::DegenerateGeometry);
            }
            let floor = self.minimum_floor(placement.window);
            let ceiling = self.maximum_ceiling(placement.window);
            for (axis, required, available, maximum) in [
                (
                    crate::layout::SizeAxis::Width,
                    floor.width,
                    frame.width(),
                    ceiling.width,
                ),
                (
                    crate::layout::SizeAxis::Height,
                    floor.height,
                    frame.height(),
                    ceiling.height,
                ),
            ] {
                if available < required {
                    let first = self
                        .allocation_order(output)
                        .iter()
                        .position(|&window| window == placement.window)
                        .unwrap_or(index);
                    return Some(LayoutError::StripFloorsExceedArea {
                        axis,
                        first,
                        end: first + 1,
                        required: u64::from(required),
                        available,
                    });
                }
                if maximum != 0 && available > maximum {
                    return Some(LayoutError::DegenerateGeometry);
                }
            }
        }
        None
    }

    /// Placements of the BSP `tree` over `work_area`.
    ///
    /// The tree decides the order; the constraints (padding, frame margins,
    /// minimum size, floors, ceilings) go through the same computation as every
    /// other layout.
    pub(super) fn bsp_placements(
        &self,
        output: OutputId,
        work_area: Rect,
        options: &LayoutOptions,
        tiles: &[WindowTile],
        tree: &BspTree,
    ) -> Result<Vec<Placement>, LayoutError> {
        let ordered: Vec<WindowTile> = tree
            .windows()
            .into_iter()
            .filter_map(|id| tiles.iter().find(|tile| tile.window == id).copied())
            .collect();
        let ceiling_widths = self.ceilings(&ordered, |maximum| maximum.width);
        let ceiling_heights = self.ceilings(&ordered, |maximum| maximum.height);
        let mut request = self.layout_request(
            output,
            LayoutId::Bsp,
            work_area,
            &ordered,
            options,
            self.tiled_window_count(),
        );
        request.ceiling_widths = &ceiling_widths;
        request.ceiling_heights = &ceiling_heights;
        compute_layout_with_bsp_tree(
            request,
            tree,
            &self.floors(
                &ordered,
                |minimum| minimum.width,
                self.policy.window_minimum_size.width,
            ),
            &self.floors(
                &ordered,
                |minimum| minimum.height,
                self.policy.window_minimum_size.height,
            ),
        )
    }

    /// Reconciles the stored BSP tree of every BSP output on the active
    /// workspace, so commands and placements see the windows actually tiled.
    pub fn sync_bsp_trees(&mut self) {
        for output in self.ordered_outputs() {
            if self.effective(Some(output)).layout() != LayoutId::Bsp {
                continue;
            }
            let tree = self.reconciled_bsp_tree(output, &self.tiles_for_output(output));
            self.areas
                .entry(self.area_key(self.workspace, output))
                .or_default()
                .bsp = Some(tree);
        }
    }

    /// The windows that take a tile on `output`, in tiling order.
    ///
    /// They live on `output`, are [`crate::observed::Window::is_tiled_on`] the active
    /// workspace, and are not over the `window-max-count` limit.
    pub(super) fn tiles_for_output(&self, output: OutputId) -> Vec<WindowTile> {
        let to_minimize = crate::window_limit::windows_to_minimize_for_output(self, output);
        self.tiled_window_ids(output)
            .into_iter()
            .filter(|id| !to_minimize.contains(id))
            .map(|window| WindowTile { window })
            .collect()
    }

    /// One floor per tile, in tile order: the larger of the window's declared or learned minimum
    /// and the configured minimum for this dimension.
    ///
    /// A floor applies to the column or row that holds its window, so the
    /// layout allocates space before frame expansion can overlap a neighbour.
    pub(super) fn floors(
        &self,
        tiles: &[WindowTile],
        dimension: fn(&LearnedMinimum) -> u32,
        configured: u32,
    ) -> Vec<u32> {
        tiles
            .iter()
            .map(|tile| dimension(&self.minimum_floor(tile.window)).max(configured))
            .collect()
    }

    /// One ceiling per tile, in tile order: the `dimension` of the maximum of
    /// each window (what it declares, tightened by what the window manager
    /// taught), or zero when nothing is known.
    ///
    /// The maximum of each window becomes the ceiling of the column or row it
    /// occupies, so a window that refuses to grow never leaves a gap beside
    /// its neighbour. Every layout computation reads the ceilings from here.
    pub(super) fn ceilings(
        &self,
        tiles: &[WindowTile],
        dimension: fn(&LearnedMaximum) -> u32,
    ) -> Vec<u32> {
        tiles
            .iter()
            .map(|tile| dimension(&self.maximum_ceiling(tile.window)))
            .collect()
    }
}
fn placements_fit(
    area: Rect,
    tiles: &[WindowTile],
    placements: &[Placement],
    width_floors: &[u32],
    height_floors: &[u32],
    width_ceilings: &[u32],
    height_ceilings: &[u32],
) -> bool {
    if placements.len() != tiles.len() {
        return false;
    }
    for (index, placement) in placements.iter().enumerate() {
        let frame = placement.frame;
        if placement.window != tiles[index].window
            || area.intersection(frame) != Some(frame)
            || frame.width() < width_floors.get(index).copied().unwrap_or(0)
            || frame.height() < height_floors.get(index).copied().unwrap_or(0)
            || width_ceilings
                .get(index)
                .is_some_and(|ceiling| *ceiling > 0 && frame.width() > *ceiling)
            || height_ceilings
                .get(index)
                .is_some_and(|ceiling| *ceiling > 0 && frame.height() > *ceiling)
        {
            return false;
        }
        if placements[index + 1..]
            .iter()
            .any(|other| frame.intersection(other.frame).is_some())
        {
            return false;
        }
    }
    true
}
