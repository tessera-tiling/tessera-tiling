// SPDX-License-Identifier: GPL-3.0-or-later
//! Translate live Quick measurements into the frame map for a Preferences panel.

use std::collections::HashMap;

use cxx_qt_lib::QString;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::layout::{Size, Viewport, direction_of, solve};
use tessera_ui_tables::qt::QtTable;

use super::{app, qobject};
use crate::preferences::shell::panel_tree;

impl qobject::ShellActions {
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
}
