// SPDX-License-Identifier: GPL-3.0-or-later
//! The table of where each layout is used, per area.

use super::*;

/// The table of "Where to use" under the "where" group `parent`.
pub fn table_id(parent: &NodeId) -> NodeId {
    parent.child("table")
}

/// The line of the cell of the row of `control` under the monitor `output`: the choice of the
/// cell, and in the compact form the name of the monitor before it.
pub(super) fn line_id(table: &NodeId, control: &str, output: Option<&str>) -> NodeId {
    table
        .keyed("row", control)
        .keyed("line", output.unwrap_or("all"))
}

/// The choice of the cell of the row of `control` under the monitor `output` (`None`: the one
/// column for every monitor) in the table `table`.
pub fn cell_id(table: &NodeId, control: &str, output: Option<&str>) -> NodeId {
    line_id(table, control, output).child("cell")
}

/// The anchor a peer names the choice of a cell of the table by: `layouts.table-<area>-<monitor>`,
/// where `<area>` is the number of the area (`all` when the row stands for every area) and
/// `<monitor>` is left out in the one column for every monitor; an area on every monitor is
/// `layouts.workspace-layout-<area>`.
pub(super) fn cell_anchor(area: &AreaRow, output: Option<&str>) -> String {
    match (area.per_area.then_some(area.workspace), output) {
        (Some(workspace), None) => format!("layouts.workspace-layout-{workspace}"),
        (Some(workspace), Some(output)) => format!("layouts.table-{workspace}-{output}"),
        (None, None) => "layouts.table-all".to_owned(),
        (None, Some(output)) => format!("layouts.table-all-{output}"),
    }
}

/// The table of "Where to use": the areas in the rows, the monitors in the columns, one
/// choice of layout per cell. The columns are named only when there are several. Every row is
/// as wide as the table and has the same columns (`.matrix .mrow`): the name, never under
/// `matrix_name_min_width`, then one cell per monitor, `matrix_monitor_weight_tenths` tenths
/// as wide as the name. In the compact form the head is gone, a row is one column, and each
/// cell is led by the name of its monitor. Which change a cell asks for is [`cell_change`].
pub(super) fn table(
    bindings: &mut Bindings,
    parent: &NodeId,
    model: &PreferencesModel,
    cycle: &[LayoutId],
) -> TreeNode {
    let id = table_id(parent);
    let columns = monitors(model);
    let named = columns.len() > 1;
    let drawn = &model.drawn.layouts;
    // A fixed-minimum first column and n equal shares, counted in tenths.
    let row_layout = LayoutSpec {
        columns: Some(Columns {
            least: drawn.matrix_name_min_width,
            title: 10,
            part: drawn.matrix_monitor_weight_tenths,
        }),
        divider: true,
        ..LayoutSpec::of(NodeKind::ListRow)
    };
    let head = named.then(|| {
        let head = id.child("head");
        TreeNode::new(head.clone(), NodeKind::ListRow)
            .with_look(Look::MatrixHead)
            // The head is as tall as its names and its own padding, not a row's least height.
            .with_layout(LayoutSpec {
                compact: Compact::Hide,
                size: SizeRule::Intrinsic,
                ..row_layout
            })
            .with_children(columns.iter().flatten().map(|output| {
                TreeNode::new(head.keyed("column", *output), NodeKind::Info)
                    .with_text(
                        TextRef::new(tessera_i18n::ids::UI_VERBATIM)
                            .arg("value", TextArg::Data((*output).to_owned())),
                    )
                    .with_symbol(Symbol::Monitor)
                    .with_layout(LayoutSpec {
                        size: SizeRule::Fill,
                        ..field(NodeKind::Info)
                    })
            }))
    });
    let rows: Vec<TreeNode> = areas(model)
        .into_iter()
        .enumerate()
        .map(|(row_index, area)| {
            let row = id.keyed("row", &area.control);
            let title = area_title(&area.name);
            let cells = columns.iter().enumerate().map(|(column, output)| {
                let layout = cell_layout(model, area.workspace, *output, area.layout);
                // A cell offers the layouts of the cycle and the one it holds now.
                let (options, selected) = cell_layouts(cycle, layout);
                let spoken = match output.filter(|_| named) {
                    Some(output) => TextRef::new(tessera_i18n::ids::UI_AREAS_LAYOUT_IN_USE_FOR_ON)
                        .arg("area", area.name.clone())
                        .arg("monitor", TextArg::Data(output.to_owned())),
                    None => TextRef::new(tessera_i18n::ids::UI_AREAS_LAYOUT_IN_USE_FOR)
                        .arg("area", area.name.clone()),
                };
                let choice = bindings
                    .control(
                        cell_id(&id, &area.control, *output),
                        NodeKind::Choice,
                        Message::Cell(row_index, column),
                    )
                    .with_accessible_name(spoken)
                    .with_layout(field(NodeKind::Choice))
                    .with_options(options, selected)
                    .with_anchor(cell_anchor(&area, *output));
                // The head names the monitor in the wide form; the compact form has no head.
                let name = output.filter(|_| named).map(|output| {
                    TreeNode::new(
                        line_id(&id, &area.control, Some(output)).child("monitor"),
                        NodeKind::Info,
                    )
                    .with_text(
                        TextRef::new(tessera_i18n::ids::UI_VERBATIM)
                            .arg("value", TextArg::Data(output.to_owned())),
                    )
                    .with_layout(LayoutSpec {
                        compact: Compact::Only,
                        size: SizeRule::AtLeast(Measure::MonitorNameMinWidth),
                        ..LayoutSpec::of(NodeKind::Info)
                    })
                });
                let line = line_id(&id, &area.control, *output);
                // The picture of the layout the cell holds, before the choice that changes it.
                let thumbnail = previews::thumbnail_preview(
                    &line,
                    "cell",
                    layout,
                    &model.drawn,
                    f64::from(model.drawn.layouts.cell_thumbnail_width),
                );
                TreeNode::new(line, NodeKind::Group)
                    .with_layout(LayoutSpec {
                        axis: Axis::Horizontal,
                        align: Align::Center,
                        gap: Some(Spacing::Related),
                        size: SizeRule::Fill,
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_children(name)
                    .with_child(thumbnail)
                    .with_child(choice)
            });
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_look(Look::MatrixRow)
                .with_layout(row_layout)
                .with_text(title.clone())
                .with_children(cells.collect::<Vec<_>>())
        })
        .collect();
    TreeNode::new(id, NodeKind::Table)
        .with_look(Look::Boxed)
        .with_layout(LayoutSpec {
            align: Align::Stretch,
            flush: true,
            scrolls: true,
            ..LayoutSpec::of(NodeKind::Table)
        })
        .with_anchor("layouts.table")
        .with_children(head)
        .with_children(rows)
}

/// The change that puts `layout` in the cell at `row` and `column` of the table the page
/// draws for `model`: one monitor of one area, one area on every monitor, or the layout in
/// use when the table has no areas. `None` when the table has no such cell.
pub fn cell_change(
    model: &PreferencesModel,
    row: usize,
    column: usize,
    layout: LayoutId,
) -> Option<PreferencesChange> {
    let area = areas(model).into_iter().nth(row)?;
    let output = *monitors(model).get(column)?;
    Some(match (output, area.per_area) {
        (Some(output), _) => PreferencesChange::SetWorkspaceOutputLayout {
            workspace: area.workspace,
            output: output.to_owned(),
            layout,
        },
        (None, true) => PreferencesChange::SetWorkspaceLayout {
            workspace: area.workspace,
            layout,
        },
        (None, false) => PreferencesChange::SelectLayout(layout),
    })
}

/// The layout the session has for the cell `node` of the table the page `page` draws for
/// `model`; `None` when the table has no such cell.
pub(in crate::preferences::pages) fn cell_saved(
    page: &NodeId,
    model: &PreferencesModel,
    node: &NodeId,
) -> Option<LayoutId> {
    let (row, column) = cell_at(page, model, node)?;
    let area = areas(model).into_iter().nth(row)?;
    let output = *monitors(model).get(column)?;
    Some(cell_layout(model, area.workspace, output, area.layout))
}

/// "Where to use": the switch that makes each area keep its own layout, the one that gives
/// each monitor its own, and the table under them. A switch the session cannot back is left
/// out; the table stays, so the page always says which layout is in use where.
pub(super) fn where_to_use(
    bindings: &mut Bindings,
    page: &NodeId,
    model: &PreferencesModel,
    cycle: &[LayoutId],
    refused: Option<&TextRef>,
) -> TreeNode {
    let id = page.child("where");
    let form = form_id(&id);
    let memory = model
        .general
        .control_offered(ControlId::PerWorkspaceLayouts.id())
        .then(|| {
            switch_row(
                &form,
                ControlId::PerWorkspaceLayouts,
                tessera_i18n::ids::UI_HELP_WORKSPACE_LAYOUTS,
                model.per_workspace_layouts,
            )
        });
    let per_monitor_on = model.arrangement == ArrangementChoice::IndependentPerOutput;
    let per_monitor = model.per_monitor_switch_offered().then(|| {
        switch_row(
            &form,
            ControlId::Arrangement,
            // The line says what the switch does in the state it is in.
            if per_monitor_on {
                tessera_i18n::ids::UI_TOOLTIP_INDEPENDENT_PER_OUTPUT_ON
            } else {
                tessera_i18n::ids::UI_TOOLTIP_INDEPENDENT_PER_OUTPUT
            },
            per_monitor_on,
        )
    });
    // The switches are rows of one card; with neither offered there is no card. The rows pad
    // themselves, as every settings row does.
    let switches = (memory.is_some() || per_monitor.is_some()).then(|| {
        super::super::rows::card_at(
            form,
            memory.into_iter().chain(per_monitor).collect::<Vec<_>>(),
        )
    });
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_text(TextRef::new(LAYOUTS_WHERE_TITLE))
        .with_heading(HeadingLevel::Two)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(switches)
        .with_child(table(bindings, &id, model, cycle))
        .with_children(refused.map(|reason| refusal(&id, reason.clone())))
}
fn cell_at(page: &NodeId, model: &PreferencesModel, node: &NodeId) -> Option<(usize, usize)> {
    let table = table_id(&page.child("where"));
    let columns = monitors(model);
    areas(model).iter().enumerate().find_map(|(row, area)| {
        columns
            .iter()
            .position(|output| cell_id(&table, &area.control, *output) == *node)
            .map(|column| (row, column))
    })
}
