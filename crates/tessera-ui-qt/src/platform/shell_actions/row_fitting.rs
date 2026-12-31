// SPDX-License-Identifier: GPL-3.0-or-later
//! QML conversions for preferences row fitting.
use std::collections::HashMap;

use crate::preferences::shell::panel_tree;
use cxx_qt_lib::QString;
use tessera_ui::toolkit::layout::{Size, Viewport, direction_of, solve};
use tessera_ui::toolkit::{component::NodeKind, layout, names::Measure};
use tessera_ui_tables::qt::QtTable;

use super::app;
use super::qobject::ShellActions;

impl ShellActions {
    /// Each entry is a Quick item's implicit width and height in logical pixels, and 1 when its
    /// text wraps.
    pub fn panel_frames(
        &self,
        units: &QString,
        measures: &QString,
        width: u32,
        height: u32,
        compact: bool,
    ) -> QString {
        let Some(app) = app() else {
            return QString::default();
        };
        let units = serde_json::from_str(&units.to_string()).expect("Kirigami measurements");
        let sizes: HashMap<String, [u32; 3]> =
            serde_json::from_str(&measures.to_string()).expect("Quick item sizes");
        let whole = |id: &str| sizes.get(&format!("{id}#whole"));
        let Some(tree) = app
            .controller()
            .finished_page()
            .and_then(|page| panel_tree(page, &app.drawn(), |id| whole(id).is_some()))
        else {
            return QString::default();
        };
        let viewport = Viewport {
            size: Size { width, height },
            compact,
        };
        let frames = solve(
            &tree,
            &QtTable::from_units(&units),
            viewport,
            direction_of(&app.localizer()),
            &app.drawn(),
            |node, room| {
                let id = node.id.to_string();
                let title = (node.kind == NodeKind::ListRow && node.children.is_empty())
                    .then(|| sizes.get(&format!("{id}#title")))
                    .flatten();
                let [width, height, wraps] = whole(&id)
                    .or(title)
                    .or_else(|| sizes.get(&id))
                    .copied()
                    .unwrap_or_default();
                // A text that wraps takes the room it is given; its height follows it.
                let width = if wraps == 1 { width.min(room) } else { width };
                Size { width, height }
            },
        );
        let mut result = serde_json::Map::new();
        for frame in frames {
            let r = frame.rect;
            result.insert(
                frame.id.to_string(),
                serde_json::json!([r.x, r.y, r.width, r.height]),
            );
        }
        QString::from(serde_json::Value::Object(result).to_string().as_str())
    }

    /// The width of the segment at `index` in a line of `room`; `own` lists what each needs.
    pub fn segment_width(&self, own: &QString, room: i32, index: i32) -> i32 {
        let own: Vec<i32> = serde_json::from_str(&own.to_string()).expect("segment widths");
        let widths = layout::segment_widths(&own, room, 0);
        usize::try_from(index)
            .ok()
            .and_then(|index| widths.get(index).copied())
            .unwrap_or_default()
    }

    pub fn collapsible_title_width(&self, intrinsic: f64, room: f64) -> f64 {
        layout::collapsible_title_width(intrinsic, room)
    }

    pub fn form_grid_columns(
        &self,
        flowing: bool,
        card: bool,
        side_help: bool,
        wide: bool,
        compact_inline: bool,
    ) -> u32 {
        layout::form_grid_columns(flowing, card, side_help, wide, compact_inline)
    }

    pub fn form_row_floor(&self, described: bool, single: f64, two_lines: f64) -> f64 {
        match layout::row_height_measure(described) {
            Measure::DescribedRowHeight => two_lines,
            _ => single,
        }
    }

    pub fn form_measures_whole(
        &self,
        modifier: bool,
        formed: bool,
        listed: bool,
        trailing_switch: bool,
        kind: &QString,
        info: bool,
    ) -> bool {
        layout::form_measures_whole(
            modifier,
            formed,
            listed,
            trailing_switch,
            &String::from(kind),
            info,
        )
    }

    pub fn form_row_across(
        &self,
        horizontal: bool,
        compact: bool,
        stacks: bool,
        trailing_switch: bool,
    ) -> bool {
        layout::form_row_across(horizontal, compact, stacks, trailing_switch)
    }

    pub fn form_track_span(&self, note: bool, columns: u32) -> u32 {
        layout::form_child_track(form_child(note), columns).0
    }

    pub fn form_track_fill(&self, note: bool) -> bool {
        layout::form_child_track(form_child(note), 1).1
    }

    pub fn form_track_width(&self, note: bool) -> i32 {
        layout::form_child_track(form_child(note), 1).2
    }

    pub fn form_trailing_switch(&self, formed: bool, count: u32, starts_with_switch: bool) -> bool {
        layout::form_trailing_switch(formed, count, starts_with_switch)
    }
}

const fn form_child(note: bool) -> NodeKind {
    if note { NodeKind::Note } else { NodeKind::Info }
}
