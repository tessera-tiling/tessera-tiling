// SPDX-License-Identifier: GPL-3.0-or-later
//! The pure state of the Layouts page: the gallery of layouts with their previews, the table of
//! where each layout is used, and the sentences that report a change of the cycle.

mod places;

pub(crate) use places::{
    AreaRow, area_title, areas, cell_layout, monitors, use_place, used_places,
};

use crate::layout_label;
use crate::preferences::edit::ControlId;
use crate::preferences::{
    ArrangementChoice, LAYOUT_ENTRIES, Margins, PreferencesModel, layout_entry, layout_message,
};
use crate::preview::{
    LayoutSpacing, PreviewScene, SAMPLE_WINDOWS, SpacedWindow, SpacingStyle, build_scene_with,
    render_spacing_windows_svg, render_svg, render_svg_with, spacing_windows,
};
use crate::toolkit::component::{ChoiceOption, TextRef};
use crate::toolkit::drawn::DrawnValues;
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_i18n::Localizer;

/// `cycle` with `id` one place earlier or later; `None` when it is not in the cycle or
/// already at that end.
pub fn cycle_moved(cycle: &[LayoutId], id: LayoutId, earlier: bool) -> Option<Vec<LayoutId>> {
    let at = cycle.iter().position(|member| *member == id)?;
    let to = if earlier { at.checked_sub(1)? } else { at + 1 };
    (to < cycle.len()).then(|| {
        let mut moved = cycle.to_vec();
        moved.swap(at, to);
        moved
    })
}

/// `cycle` without `id`, or with it appended when it was not there; `None` when removing
/// would empty the cycle.
pub fn cycle_toggled(cycle: &[LayoutId], id: LayoutId) -> Option<Vec<LayoutId>> {
    let mut toggled = cycle.to_vec();
    match toggled.iter().position(|member| *member == id) {
        Some(_) if toggled.len() <= 1 => return None,
        Some(at) => {
            toggled.remove(at);
        }
        None => toggled.push(id),
    }
    Some(toggled)
}

/// One entry in the layout gallery.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutGalleryEntry {
    pub id: LayoutId,
    pub name: String,
    pub is_default: bool,
    pub in_cycle: bool,
    /// Where the layout stands in the cycle (0-based), `None` outside it.
    pub cycle_position: Option<usize>,
}

/// Helper to render layouts and spacing previews to deterministic SVG strings.
pub struct LayoutsGallery {
    entries: Vec<LayoutGalleryEntry>,
    cycle: Vec<LayoutId>,
    main_pane_count: usize,
    main_pane_ratio: f64,
    margin_size: u32,
    margins_enabled: bool,
    /// The distance from each screen edge.
    screen_padding: Margins,
    ignore_menu_bar: bool,
    drawn: DrawnValues,
}

impl LayoutsGallery {
    pub fn new(model: &PreferencesModel, localizer: &Localizer) -> Self {
        let entries = model
            .layouts
            .available()
            .iter()
            .map(|entry| {
                let name = localizer.text(entry.message.as_str());
                let is_default = entry.id == model.selected_layout;
                let cycle_position = model.layouts.cycle().iter().position(|id| *id == entry.id);
                let in_cycle = cycle_position.is_some();
                LayoutGalleryEntry {
                    id: entry.id,
                    name,
                    is_default,
                    in_cycle,
                    cycle_position,
                }
            })
            .collect();

        Self {
            entries,
            cycle: model.layouts.cycle().to_vec(),
            main_pane_count: model.main_pane_count as usize,
            main_pane_ratio: crate::preview::main_pane_ratio_fraction(
                model.main_pane_ratio_percent,
            ),
            margin_size: model.general.window_margin_size,
            margins_enabled: model.general.window_margins,
            // One shared preview value represents the largest configured screen edge.
            screen_padding: {
                let edge = model.general.screen_padding;
                let max = edge.top.max(edge.right).max(edge.bottom).max(edge.left);
                Margins {
                    top: max,
                    right: max,
                    bottom: max,
                    left: max,
                }
            },
            ignore_menu_bar: model.general.ignore_menu_bar,
            drawn: model.drawn,
        }
    }

    pub fn entries(&self) -> &[LayoutGalleryEntry] {
        &self.entries
    }

    /// The cycle with `id` one place earlier or later; `None` when it is not in the cycle or
    /// already at that end.
    pub fn cycle_with_moved(&self, id: LayoutId, earlier: bool) -> Option<Vec<LayoutId>> {
        cycle_moved(&self.cycle, id, earlier)
    }

    /// The cycle without `id`, or with it appended when it was not there; `None` when removing
    /// would empty the cycle.
    pub fn cycle_with_toggled(&self, id: LayoutId) -> Option<Vec<LayoutId>> {
        cycle_toggled(&self.cycle, id)
    }

    /// Renders an animated/static SVG preview of `layout` with active pane ratios.
    pub fn render_preview(&self, layout: LayoutId) -> String {
        self.preview_scene(layout, SAMPLE_WINDOWS)
            .map(|scene| render_svg(&scene, &self.drawn))
            .unwrap_or_default()
    }

    /// Renders a preview in an explicitly chosen color scheme; `windows` changes the picture only.
    pub fn render_preview_for(
        &self,
        layout: LayoutId,
        windows: u64,
        scheme: crate::preview::PreviewColorScheme,
    ) -> String {
        self.render_scene(self.preview_scene(layout, windows), scheme)
    }

    /// Like [`Self::render_preview_for`], with the gap between the windows and the distance at
    /// the screen edges the user set: the big picture of the Layouts page.
    pub fn render_spaced_preview_for(
        &self,
        layout: LayoutId,
        windows: u64,
        scheme: crate::preview::PreviewColorScheme,
    ) -> String {
        let spacing = LayoutSpacing {
            gap: self.margins_enabled.then_some(self.margin_size),
            margins: self.screen_padding,
        };
        self.render_scene(
            self.preview_scene(layout, windows)
                .map(|scene| scene.with_spacing(Some(spacing))),
            scheme,
        )
    }

    fn render_scene(
        &self,
        scene: Option<PreviewScene>,
        scheme: crate::preview::PreviewColorScheme,
    ) -> String {
        scene
            .map(|scene| {
                render_svg_with(
                    &scene,
                    &self.drawn,
                    scheme == crate::preview::PreviewColorScheme::Dark,
                )
            })
            .unwrap_or_default()
    }

    fn preview_scene(&self, layout: LayoutId, windows: u64) -> Option<PreviewScene> {
        let options = LayoutOptions {
            main_pane_count: self.main_pane_count,
            main_pane_ratio: self.main_pane_ratio,
            margins: Insets::default(),
        };
        build_scene_with(layout, &options, windows)
    }

    /// Renders a spacing preview with `screen_padding` from each screen edge.
    pub fn render_spacing_preview(&self) -> String {
        let gap_px = self.margins_enabled.then_some(self.margin_size);
        let style = SpacingStyle {
            gap_px,
            top: self.screen_padding.top,
            right: self.screen_padding.right,
            bottom: self.screen_padding.bottom,
            left: self.screen_padding.left,
            reserved_top: 0,
        };
        let options = LayoutOptions {
            main_pane_count: self.main_pane_count,
            main_pane_ratio: self.main_pane_ratio,
            margins: Insets::default(),
        };
        let Some(layout) = self
            .entries
            .iter()
            .find(|entry| entry.is_default)
            .map(|entry| entry.id)
        else {
            return String::new();
        };
        let Some(windows) =
            spacing_windows(layout, self.drawn.preview.spacing_windows, &options, style)
        else {
            return String::new();
        };
        let Ok(windows): Result<[SpacedWindow; 3], _> = windows.try_into() else {
            return String::new();
        };
        render_spacing_windows_svg(&windows, !self.ignore_menu_bar, &self.drawn)
    }
}

/// One row of the "where to use" table: an area (`None` = every area) and the layout in
/// each column.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutTableRow {
    pub workspace: Option<u32>,
    pub name: String,
    pub cells: Vec<LayoutId>,
}

/// Areas in the rows, monitors in the columns. A `None` column name stands for every
/// monitor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutTable {
    pub columns: Vec<(Option<String>, String)>,
    pub rows: Vec<LayoutTableRow>,
}

/// Where `layout` is in use: the names of the rows of [`layout_table`] with a cell equal to it.
pub fn layout_used_in(
    model: &PreferencesModel,
    localizer: &Localizer,
    layout: LayoutId,
) -> Vec<String> {
    layout_table(model, localizer)
        .rows
        .into_iter()
        .filter(|row| row.cells.contains(&layout))
        .map(|row| row.name)
        .collect()
}

pub fn layout_table(model: &PreferencesModel, localizer: &Localizer) -> LayoutTable {
    let per_area = model.per_workspace_layouts
        && model
            .general
            .control_offered(ControlId::PerWorkspaceLayouts.id());
    let columns: Vec<(Option<String>, String)> = if model.arrangement
        == ArrangementChoice::IndependentPerOutput
        && model.outputs.len() > 1
    {
        model
            .outputs
            .iter()
            .map(|name| (Some(name.clone()), name.clone()))
            .collect()
    } else {
        vec![(None, localizer.text("ui-layouts-all-monitors"))]
    };
    // (area, name, base layout) per row.
    let bases: Vec<(Option<u32>, String, LayoutId)> = if per_area {
        model
            .workspace_layout_rows
            .iter()
            .map(|row| (Some(row.workspace), row.name.clone(), row.layout))
            .collect()
    } else {
        vec![(
            None,
            localizer.text("ui-layouts-all-areas"),
            model.selected_layout,
        )]
    };
    let rows = bases
        .into_iter()
        .map(|(workspace, name, base)| {
            let area = workspace.unwrap_or(model.active_workspace);
            let cells = columns
                .iter()
                .map(|(output, _)| {
                    output
                        .as_ref()
                        .and_then(|output| {
                            model
                                .workspace_output_layouts
                                .iter()
                                .find(|(w, o, _)| *w == area && o == output)
                        })
                        .map_or(base, |(_, _, layout)| *layout)
                })
                .collect();
            LayoutTableRow {
                workspace,
                name,
                cells,
            }
        })
        .collect();
    LayoutTable { columns, rows }
}

/// "In use on A, C" for `layout`, `None` when no row of the table uses it.
pub fn layout_used_in_text(
    model: &PreferencesModel,
    localizer: &Localizer,
    layout: LayoutId,
) -> Option<String> {
    let places = layout_used_in(model, localizer, layout);
    (!places.is_empty())
        .then(|| localizer.text_with_pairs("ui-layouts-used-in", &[("places", places.join(", "))]))
}

/// The label of the button that sends a layout to one cell of the table.
pub fn layout_use_in_text(localizer: &Localizer, place: &str) -> String {
    localizer.text_with_pairs("ui-layouts-use-in", &[("place", place.to_owned())])
}

/// The announcement after `layout` moved in the cycle; `position` counts from 1.
pub fn layout_position_changed_text(
    localizer: &Localizer,
    layout: LayoutId,
    position: usize,
) -> String {
    localizer.text_with_pairs(
        "ui-layouts-position-changed",
        &[
            ("layout", layout_label(layout, localizer)),
            ("position", position.to_string()),
        ],
    )
}

/// The note under the main pane controls when `layout` has no main pane for them to change.
pub fn no_main_pane_note(localizer: &Localizer, layout: LayoutId) -> Option<String> {
    (!layout.is_paned()).then(|| localizer.text("ui-layouts-no-main-pane"))
}

/// The layout `id` as an option: the domain key that names it and its name.
pub(crate) fn option(id: LayoutId) -> ChoiceOption {
    ChoiceOption {
        key: layout_entry(id).action.to_owned(),
        text: TextRef::new(layout_message(id)),
        accessible_name: None,
    }
}

/// Every layout, in the order the change of a layout row reads the chosen index by
/// ([`LayoutId::ALL`]), with `chosen` selected.
pub(crate) fn every_layout(chosen: LayoutId) -> (Vec<ChoiceOption>, Option<usize>) {
    (
        LAYOUT_ENTRIES
            .iter()
            .map(|entry| option(entry.id))
            .collect(),
        LAYOUT_ENTRIES.iter().position(|entry| entry.id == chosen),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Margins;
    use std::rc::Rc;

    fn model() -> (PreferencesModel, Rc<Localizer>) {
        let localizer = Rc::new(Localizer::with_locale("en"));
        (PreferencesModel::new(&localizer), localizer)
    }

    #[test]
    fn the_gallery_moves_and_toggles_layouts_of_the_cycle() {
        let (model, localizer) = model();
        let gallery = LayoutsGallery::new(&model, &localizer);
        let cycle = model.layouts.cycle().to_vec();
        assert!(cycle.len() >= 2, "the default cycle has several layouts");

        let moved = gallery.cycle_with_moved(cycle[0], false).unwrap();
        assert_eq!((moved[0], moved[1]), (cycle[1], cycle[0]));
        assert_eq!(gallery.cycle_with_moved(cycle[0], true), None);

        let without = gallery.cycle_with_toggled(cycle[0]).unwrap();
        assert_eq!(without.len(), cycle.len() - 1);
        assert!(!without.contains(&cycle[0]));
    }

    #[test]
    fn the_spacing_preview_uses_the_largest_screen_padding_on_every_edge() {
        let (mut model, localizer) = model();
        model.general.screen_padding = Margins {
            top: 1,
            right: 2,
            bottom: 3,
            left: 4,
        };
        let gallery = LayoutsGallery::new(&model, &localizer);
        assert_eq!(
            gallery.screen_padding,
            Margins {
                top: 4,
                right: 4,
                bottom: 4,
                left: 4,
            }
        );
    }
}
