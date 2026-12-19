// SPDX-License-Identifier: GPL-3.0-or-later
//! Where each layout is in use: the areas and monitors the table of "Where to use" lists, and the
//! layout of each cell.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

use crate::preferences::edit::{ControlId, WORKSPACE_ROW};
use crate::preferences::{ArrangementChoice, PreferencesModel};
use crate::toolkit::component::{TextArg, TextRef};

/// One row of the table: the id of the control its cells change, the name it is listed by,
/// the area a cell reads a monitor's layout for, whether the session keeps a layout per area
/// (else the row stands for every area) and the layout the row falls back to.
pub(crate) struct AreaRow {
    pub(crate) control: String,
    pub(crate) name: TextArg,
    pub(crate) workspace: u32,
    pub(crate) per_area: bool,
    pub(crate) layout: LayoutId,
}

/// The areas the table has a row for: each one while areas keep their own layout and the
/// session names some, else one row for all of them.
pub(crate) fn areas(model: &PreferencesModel) -> Vec<AreaRow> {
    let per_area = model.per_workspace_layouts
        && !model.workspace_layout_rows.is_empty()
        && model
            .general
            .control_offered(ControlId::PerWorkspaceLayouts.id());
    if !per_area {
        return vec![AreaRow {
            control: ControlId::TilingLayout.id().to_owned(),
            name: TextArg::Text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ALL_AREAS)),
            workspace: model.active_workspace,
            per_area: false,
            layout: model.selected_layout,
        }];
    }
    model
        .workspace_layout_rows
        .iter()
        .map(|row| AreaRow {
            control: format!("{WORKSPACE_ROW}{}", row.workspace),
            name: if row.name.trim().is_empty() {
                TextArg::Text(
                    TextRef::new(tessera_i18n::ids::UI_WORKSPACE_NAME)
                        .arg("number", TextArg::Count(i64::from(row.workspace) + 1)),
                )
            } else {
                TextArg::Data(row.name.clone())
            },
            workspace: row.workspace,
            per_area: true,
            layout: row.layout,
        })
        .collect()
}

/// The area "Use" sends the layout to: the one the reader is in, else every area.
pub(crate) fn use_place(model: &PreferencesModel) -> TextArg {
    if !model
        .general
        .control_offered(ControlId::PerWorkspaceLayouts.id())
        && let Some((_, name)) = model
            .monitors
            .iter()
            .find(|(id, _)| Some(*id) == model.focused_output)
    {
        return TextArg::Data(name.clone());
    }
    areas(model)
        .into_iter()
        .find(|area| area.workspace == model.active_workspace)
        .map_or_else(
            || TextArg::Text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ALL_AREAS)),
            |area| area.name,
        )
}

/// The layout the cell of `area` under `output` shows: the one saved for that pair, else the
/// layout of the area.
pub(crate) fn cell_layout(
    model: &PreferencesModel,
    area: u32,
    output: Option<&str>,
    base: LayoutId,
) -> LayoutId {
    output
        .and_then(|output| {
            model
                .workspace_output_layouts
                .iter()
                .find(|(workspace, name, _)| *workspace == area && name == output)
        })
        .map_or(base, |(_, _, layout)| *layout)
}

/// The title of an area: catalog text stays localizable; user data stays verbatim.
pub(crate) fn area_title(name: &TextArg) -> TextRef {
    match name {
        TextArg::Text(text) => text.clone(),
        TextArg::Data(name) => TextRef::verbatim(name.clone()),
        TextArg::Count(count) => TextRef::verbatim(count.to_string()),
        TextArg::Shortcut(keys) => TextRef::verbatim(keys.clone()),
        TextArg::Lines(_) => unreachable!("a name is text or data"),
    }
}

/// Where each layout is in use, one entry per cell of the table "Where to use": the layout of
/// the cell and the place the cell stands for, in the language of `localizer`. A place is an
/// area, a monitor, or both while every monitor keeps its own layout.
pub(crate) fn used_places(
    model: &PreferencesModel,
    localizer: &Localizer,
) -> Vec<(LayoutId, String)> {
    let columns = monitors(model);
    let named = columns.len() > 1;
    areas(model)
        .into_iter()
        .flat_map(|area| {
            let name = match &area.name {
                // The inline all-areas label uses sentence case.
                TextArg::Text(_) if !area.per_area => {
                    TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ALL_AREAS_INLINE).resolve(localizer)
                }
                name => area_title(name).resolve(localizer),
            };
            columns
                .iter()
                .map(|output| {
                    let layout = cell_layout(model, area.workspace, *output, area.layout);
                    let place = match output.filter(|_| named) {
                        Some(output) => format!("{name} · {output}"),
                        None => name.clone(),
                    };
                    (layout, place)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The monitors the table has a column for: each output while every monitor keeps its own
/// layout, else one column for all of them.
pub(crate) fn monitors(model: &PreferencesModel) -> Vec<Option<&str>> {
    if model.arrangement == ArrangementChoice::IndependentPerOutput && model.outputs.len() > 1 {
        model
            .outputs
            .iter()
            .map(|name| Some(name.as_str()))
            .collect()
    } else {
        vec![None]
    }
}
