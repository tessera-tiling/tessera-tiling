// SPDX-License-Identifier: GPL-3.0-or-later
//! The looks the core dresses the HUD and the toast with: the measures of
//! the HUD card and the scheme of a notice.

use cxx_qt_lib::QString;

use std::rc::Rc;

use tessera_ui::accent::parse_hex_rgb;
use tessera_ui::toolkit::component::Tree;

use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::realize::Realizer;
use tessera_ui_tables::qt::QtTable;

use super::{app, qobject};
use crate::peers::factory::{QtFactory, realize_tree};
use crate::peers::json::anchor_json;
use crate::preferences::toast::{toast, toast_style};

/// The drawn values the window shown now was handed; the core's own while none is open. Every
/// look the window dresses is dressed in those, never in values of the library.
fn active_drawn() -> DrawnValues {
    app().map_or(DrawnValues::DEFAULT, |app| app.drawn())
}

/// The looks of the HUD and of the notices, as the QML reads them.
#[derive(Default)]
pub struct StyleCatalogRust {}

impl qobject::StyleCatalog {
    pub fn body_points(&self) -> f64 {
        QtTable::BODY_POINTS
    }

    pub fn style_values(&self, units: &QString) -> QString {
        let units = serde_json::from_str(&units.to_string()).expect("Kirigami measurements");
        let table = QtTable::from_units(&units);
        let mut values = serde_json::json!(table.values());
        for (name, value) in table.chrome(&active_drawn()) {
            values[name] = value.into();
        }
        QString::from(values.to_string().as_str())
    }

    /// The ink of the key hint in the search field, as `#rrggbb`.
    pub fn key_hint_ink(&self, dark: bool) -> QString {
        QString::from(DrawnValues::kde_key_hint_ink(dark).hex().as_str())
    }

    /// The least share of `ink` that an outline on `ground` keeps ([`QtTable::outline_floor`]).
    pub fn outline_floor(&self, ink: &QString, ground: &QString, frame: f64) -> f64 {
        let rgb = |color: &QString| parse_hex_rgb(&color.to_string());
        rgb(ink).zip(rgb(ground)).map_or(0.0, |(ink, ground)| {
            QtTable::outline_floor(ink, ground, frame)
        })
    }

    /// The measures and colours of the HUD card as a JSON object `HudCard.qml` is
    /// dressed with.
    pub fn hud_card_style(&self) -> QString {
        QString::from(crate::hud::card_style_json(&active_drawn()).as_str())
    }

    /// What the toast draws as a JSON object `Toast.qml` reads: the fill and the ink of
    /// each scheme, the measures and the time it stays, all from the core
    /// (`preferences/toast.rs`).
    pub fn toast_style(&self, error: bool, action: bool) -> QString {
        // The values the toast peer was realized with are what it draws.
        let mut realizer = Realizer::new(QtFactory::new(Rc::new(|_| {})));
        let node = toast(error, action);
        let anchor = tessera_ui::toolkit::layout::child_form(&node.layout, false).anchor;
        let localizer = app().map_or_else(
            || Rc::new(super::no_window_localizer()),
            |app| app.localizer(),
        );
        let realized = Tree::new(node)
            .ok()
            .and_then(|tree| realize_tree(&mut realizer, &active_drawn(), &localizer, &tree).ok());
        let style = match (realized, realizer.factory().drawn()) {
            (Some(()), Some(drawn)) => {
                let mut style = toast_style(&drawn, error, action);
                // Where the toast sits, and how far from the foot of the window, is what the
                // node declares ([`anchor_json`]).
                style["anchor"] = anchor.map_or(serde_json::Value::Null, |anchor| {
                    anchor_json(anchor, &drawn)
                });
                style
            }
            _ => serde_json::Value::Null,
        };
        QString::from(style.to_string().as_str())
    }
}
