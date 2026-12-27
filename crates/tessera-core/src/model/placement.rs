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
        let floors_of = |tiles: &[WindowTile]| self.floors(tiles, |minimum| minimum.width);
        let height_floors_of = |tiles: &[WindowTile]| self.floors(tiles, |minimum| minimum.height);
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
        if let Some(slots) = weight_slot_count(layout, tiles.len()) {
            let stored = self
                .areas
                .get(&self.area_key(self.workspace, output))
                .and_then(|area| area.weights.get(&layout))
                .filter(|weights| weights.len() == slots)
                .map_or(&[][..], Vec::as_slice);
            let weights = weights.unwrap_or(stored);
            return self
                .weighted_placements(output, work_area, &options, &tiles, layout, weights)
                .map(|placements| (layout, options, placements))
                .map_err(CoreError::Layout);
        }
        let tile_floors = floors_of(&tiles);
        let tile_height_floors = height_floors_of(&tiles);
        let tile_ceilings = ceilings_of(&tiles);
        let tile_height_ceilings = height_ceilings_of(&tiles);
        let compute =
            |candidate_layout: LayoutId, candidate_options: &LayoutOptions, floors: &[u32]| {
                let mut request = self.layout_request(
                    output,
                    candidate_layout,
                    work_area,
                    &tiles,
                    candidate_options,
                    global_visible_window_count,
                );
                request.ceiling_widths = &tile_ceilings;
                request.ceiling_heights = &tile_height_ceilings;
                compute_layout_with_floors(request, floors, &tile_height_floors)
            };
        let placements = compute(layout, &options, &tile_floors).map_err(CoreError::Layout);
        let Some(three_column) = (match layout {
            LayoutId::Tall => Some(LayoutId::ThreeColumnLeft),
            LayoutId::TallRight => Some(LayoutId::ThreeColumnRight),
            _ => None,
        }) else {
            return placements.map(|placements| (layout, options, placements));
        };
        let fits = |candidate: &[Placement], floors: &[u32]| {
            placements_fit(
                work_area,
                &tiles,
                candidate,
                floors,
                &tile_height_floors,
                &tile_ceilings,
                &tile_height_ceilings,
            )
        };
        if placements
            .as_ref()
            .is_ok_and(|candidate| fits(candidate, &tile_floors))
        {
            return placements.map(|placements| (layout, options, placements));
        }
        let min_width =
            (f64::from(work_area.width()) * crate::commands::MIN_MAIN_RATIO).ceil() as u32;
        let derived_floors: Vec<u32> = tile_floors
            .iter()
            .map(|floor| (*floor).max(min_width))
            .collect();
        if tiles.len() > 2
            && let Ok(candidate) = compute(three_column, &options, &derived_floors)
            && fits(&candidate, &derived_floors)
        {
            return Ok((three_column, options, candidate));
        }
        let expanded_count = options.main_pane_count.saturating_add(1);
        if expanded_count > options.main_pane_count && expanded_count < tiles.len() {
            let expanded_options = LayoutOptions {
                main_pane_count: expanded_count,
                ..options
            };
            if let Ok(candidate) = compute(layout, &expanded_options, &derived_floors)
                && fits(&candidate, &derived_floors)
            {
                return Ok((layout, expanded_options, candidate));
            }
        }
        match placements {
            Err(error) => Err(error),
            Ok(placements)
                if placements.iter().enumerate().any(|(index, placement)| {
                    placement.frame.width() < tile_floors[index]
                        || placement.frame.height() < tile_height_floors[index]
                        || placements[index + 1..]
                            .iter()
                            .any(|other| placement.frame.intersection(other.frame).is_some())
                }) =>
            {
                Err(CoreError::Layout(LayoutError::FloorsExceedArea))
            }
            Ok(placements) => Ok((layout, options, placements)),
        }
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
            &self.floors(&ordered, |minimum| minimum.width),
            &self.floors(&ordered, |minimum| minimum.height),
        )
    }

    /// Placements of a layout with resizable lines over `work_area`, sized by
    /// `weights`.
    pub(super) fn weighted_placements(
        &self,
        output: OutputId,
        work_area: Rect,
        options: &LayoutOptions,
        tiles: &[WindowTile],
        layout: LayoutId,
        weights: &[u16],
    ) -> Result<Vec<Placement>, LayoutError> {
        let ceiling_widths = self.ceilings(tiles, |maximum| maximum.width);
        let ceiling_heights = self.ceilings(tiles, |maximum| maximum.height);
        let mut request = self.layout_request(
            output,
            layout,
            work_area,
            tiles,
            options,
            self.tiled_window_count(),
        );
        request.ceiling_widths = &ceiling_widths;
        request.ceiling_heights = &ceiling_heights;
        compute_layout_with_weights(
            request,
            &self.floors(tiles, |minimum| minimum.width),
            &self.floors(tiles, |minimum| minimum.height),
            weights,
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

    /// One floor per tile, in tile order: the `dimension` of the minimum of
    /// each window (what it declares, raised by what the window manager
    /// taught), or zero when nothing is known.
    ///
    /// The minimum of each window becomes the floor of the column or row it
    /// occupies, so a window that refuses to shrink never overlaps its
    /// neighbour. Every layout computation, the ratio recommendation
    /// included, reads the floors from here.
    pub(super) fn floors(
        &self,
        tiles: &[WindowTile],
        dimension: fn(&LearnedMinimum) -> u32,
    ) -> Vec<u32> {
        tiles
            .iter()
            .map(|tile| dimension(&self.minimum_floor(tile.window)))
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
