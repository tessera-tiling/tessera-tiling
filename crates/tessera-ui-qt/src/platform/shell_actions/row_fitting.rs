// SPDX-License-Identifier: GPL-3.0-or-later
//! QML conversions for preferences row fitting.
use cxx_qt_lib::QString;
use tessera_ui::toolkit::{component::NodeKind, layout, names::Measure};

use super::qobject::ShellActions;

impl ShellActions {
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
