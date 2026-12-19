// SPDX-License-Identifier: GPL-3.0-or-later
use super::{AreaWindow, AreasState, MoveStep};

impl AreasState {
    fn source_slot(&self, window: &AreaWindow) -> u32 {
        if self.monitors.is_empty() {
            window.area
        } else {
            window.output.unwrap_or(u32::MAX)
        }
    }

    /// The moves the button asks for, in inspection order.
    pub fn plan_move(&self) -> Vec<MoveStep> {
        let Some(to) = self.destination else {
            return Vec::new();
        };
        self.windows
            .iter()
            .filter_map(|window| {
                let from = self.source_slot(window);
                (self.selected.contains(&window.window) && from != to).then_some(MoveStep {
                    window: window.window,
                    from,
                    to,
                })
            })
            .collect()
    }

    /// The move of `window` to `to`, with no selection: empty when the window
    /// is unknown or already there.
    pub fn plan_move_one(&self, window: tessera_core::layout::WindowId, to: u32) -> Vec<MoveStep> {
        self.windows
            .iter()
            .filter(|row| row.window == window)
            .filter_map(|row| {
                let from = self.source_slot(row);
                (from != to).then_some(MoveStep { window, from, to })
            })
            .collect()
    }
}
