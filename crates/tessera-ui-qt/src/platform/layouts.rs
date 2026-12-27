// SPDX-License-Identifier: GPL-3.0-or-later
//! Exposes the core's Layouts page peers and forwards input from QML to the window controller.
//! The controller owns the page (the cycle, the card shown, the "Add to the cycle" question,
//! the refusal, what it says and where the focus goes) and the notices; this file decides
//! nothing.
#![allow(unsafe_code)]

use std::pin::Pin;

use cxx_qt_lib::QString;
use serde_json::json;
use tessera_ui::SectionId;
use tessera_ui::preferences::OrderArrow;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::component::NodeState;

use crate::peers::json::{drawn_json, node_json};
use crate::platform::bridge;
use crate::preferences::pages::layouts::*;
use crate::preferences::pages::settings::find;
use crate::preferences::pictures::{layout_detail_preview_url, layout_preview_url};

#[derive(Default)]
pub struct LayoutsControllerRust {
    data: QString,
}

#[cxx_qt::bridge]
mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, data)]
        type LayoutsController = super::LayoutsControllerRust;
        /// Shows Layouts through the window controller, or reads the session again.
        #[qinvokable]
        fn load(self: Pin<&mut LayoutsController>);
        /// Reads the Layouts peers after the window drew them.
        #[qinvokable]
        fn render(self: Pin<&mut LayoutsController>);
        /// A button or a card of the page was pressed.
        #[qinvokable]
        fn press(self: Pin<&mut LayoutsController>, id: &QString);
        /// A switch of the page was flipped.
        #[qinvokable]
        fn toggle(self: Pin<&mut LayoutsController>, id: &QString, on: bool);
        /// A choice of the page shows another option.
        #[qinvokable]
        fn choose(self: Pin<&mut LayoutsController>, id: &QString, index: i32);
        /// A number field of the page changed.
        #[qinvokable]
        fn number(self: Pin<&mut LayoutsController>, id: &QString, value: i32);
        /// Minus or plus (`by` steps) of a number of the page whose box reads `typed`.
        #[qinvokable]
        fn step(self: Pin<&mut LayoutsController>, id: &QString, by: i32, typed: &QString);
        /// What `key` does in the box of a number, by the rule of the core: `keep`, `drop`,
        /// `up`, `down` or nothing.
        #[qinvokable]
        #[cxx_name = "boxAct"]
        fn box_act(self: &LayoutsController, key: &QString, edited: bool) -> QString;
        /// Whether that minus or plus is on.
        #[qinvokable]
        #[cxx_name = "canStep"]
        fn can_step(self: &LayoutsController, id: &QString, by: i32, typed: &QString) -> bool;
        /// The reader typed `text` in a field of the page.
        #[qinvokable]
        fn edit(self: Pin<&mut LayoutsController>, id: &QString, text: &QString);
        /// A search answer names `anchor`: the controller shows it.
        #[qinvokable]
        fn reveal(self: Pin<&mut LayoutsController>, anchor: &QString);
        /// The core's Alt+Up key sequence.
        #[qinvokable]
        #[cxx_name = "moveOrderUpShortcut"]
        fn move_order_up_shortcut(self: &LayoutsController) -> QString;
        /// The core's Alt+Down key sequence.
        #[qinvokable]
        #[cxx_name = "moveOrderDownShortcut"]
        fn move_order_down_shortcut(self: &LayoutsController) -> QString;
        /// Alt+Up on the cycle row or the card `id`: its layout moves one place earlier.
        #[qinvokable]
        #[cxx_name = "moveOrderUp"]
        fn move_order_up(self: Pin<&mut LayoutsController>, id: &QString);
        /// Alt+Down on the cycle row or the card `id`: its layout moves one place later.
        #[qinvokable]
        #[cxx_name = "moveOrderDown"]
        fn move_order_down(self: Pin<&mut LayoutsController>, id: &QString);
        /// The cycle row `id` was dragged and dropped on the row `onto`: it takes its place.
        #[qinvokable]
        #[cxx_name = "dropOnto"]
        fn drop_onto(self: Pin<&mut LayoutsController>, id: &QString, onto: &QString);
        #[qinvokable]
        #[cxx_name = "acceptsRowDrop"]
        fn accepts_row_drop(self: &LayoutsController, same: bool, has_node: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "markerAtTop"]
        fn marker_at_top(self: &LayoutsController, target: i32, source: i32) -> bool;
        /// The picture of the layout `key` as a data URI, drawn with the main pane as the
        /// session holds it, in the `dark` or the light colors; `""` when it has none.
        #[qinvokable]
        fn preview(self: &LayoutsController, key: &QString, dark: bool) -> QString;
        /// The picture of the layout `key` for the detail pane: like `preview`, with the gap and
        /// the screen edges the user set.
        #[qinvokable]
        #[cxx_name = "detailPreview"]
        fn detail_preview(self: &LayoutsController, key: &QString, dark: bool) -> QString;
    }
}

impl qobject::LayoutsController {
    fn accepts_row_drop(&self, same: bool, has_node: bool) -> bool {
        tessera_ui::toolkit::event::reorder::accepts_layout_drop(same, has_node)
    }

    fn marker_at_top(&self, target: i32, source: i32) -> bool {
        use tessera_ui::toolkit::event::reorder::{DropEdge, drop_edge};
        drop_edge(i64::from(target), i64::from(source)) == DropEdge::Top
    }

    fn load(self: Pin<&mut Self>) {
        if let Some(app) = bridge::app() {
            let shown = app.controller().shown() == SectionId::Layouts;
            app.post(if shown {
                WindowInput::ModelChanged
            } else {
                WindowInput::SectionPicked(SectionId::Layouts)
            });
        }
        self.render();
    }

    fn render(self: Pin<&mut Self>) {
        let Some(app) = bridge::app() else { return };
        if app.controller().shown() != SectionId::Layouts {
            return;
        }
        let Some(tree) = app.controller().finished_page() else {
            return;
        };
        let factory = app.factory();
        let heard = app.heard();
        let data = json!({
            "tree": node_json(&factory, tree.root()),
            "dialog": app.question_json(),
            "drawn": drawn_json(&factory.picture_values()),
            "heard": { "seq": heard.seq, "text": heard.text, "focus": heard.focus },
        });
        self.set_data(QString::from(data.to_string()));
    }

    fn act(self: Pin<&mut Self>, id: &QString, edit: Edit) {
        if let Some(app) = bridge::app()
            && let Some(node) = find(&app, &id.to_string())
        {
            app.post(WindowInput::Edit(node, edit));
        }
        self.render();
    }

    fn press(self: Pin<&mut Self>, id: &QString) {
        self.act(id, Edit::Press);
    }

    fn toggle(self: Pin<&mut Self>, id: &QString, on: bool) {
        self.act(id, Edit::Toggle(on));
    }

    fn choose(self: Pin<&mut Self>, id: &QString, index: i32) {
        if let Ok(index) = usize::try_from(index) {
            self.act(id, Edit::Choice(index));
        }
    }

    fn number(self: Pin<&mut Self>, id: &QString, value: i32) {
        if let Ok(value) = u32::try_from(value) {
            self.act(id, Edit::Number(value));
        }
    }

    fn step(self: Pin<&mut Self>, id: &QString, by: i32, typed: &QString) {
        self.act(
            id,
            Edit::Step {
                by,
                typed: typed.to_string(),
            },
        );
    }

    fn box_act(&self, key: &QString, edited: bool) -> QString {
        use tessera_ui::toolkit::input::{BoxAct, BoxKey, box_act};
        let key = match key.to_string().as_str() {
            "return" => BoxKey::Return,
            "escape" => BoxKey::Escape,
            "up" => BoxKey::Up,
            "down" => BoxKey::Down,
            "left" => BoxKey::FocusLeft,
            _ => return QString::from(""),
        };
        QString::from(match box_act(key, edited) {
            Some(BoxAct::Keep) => "keep",
            Some(BoxAct::Drop) => "drop",
            Some(BoxAct::Step(by)) if by > 0 => "up",
            Some(BoxAct::Step(_)) => "down",
            None => "",
        })
    }

    fn can_step(&self, id: &QString, by: i32, typed: &QString) -> bool {
        let Some(app) = bridge::app() else {
            return false;
        };
        let Some(tree) = app.controller().finished_page() else {
            return false;
        };
        let Some(node) = find(&app, &id.to_string()).and_then(|id| tree.get(&id)) else {
            return false;
        };
        let NodeState::Number(number) = &node.state else {
            return false;
        };
        let (down, up) = number.steps(&typed.to_string());
        node.enabled && if by < 0 { down } else { up }
    }

    fn edit(self: Pin<&mut Self>, id: &QString, text: &QString) {
        self.act(id, Edit::Text(text.to_string()));
    }

    fn reveal(self: Pin<&mut Self>, anchor: &QString) {
        if let Some(app) = bridge::app() {
            app.post(WindowInput::SearchHit {
                section: SectionId::Layouts,
                anchor: anchor.to_string(),
            });
        }
        self.render();
    }

    fn move_order_up_shortcut(&self) -> QString {
        QString::from(OrderArrow::Up.shortcut_sequence())
    }

    fn move_order_down_shortcut(&self) -> QString {
        QString::from(OrderArrow::Down.shortcut_sequence())
    }

    fn move_order(self: Pin<&mut Self>, id: &QString, arrow: OrderArrow) {
        if let Some(app) = bridge::app()
            && let Some(node) = find(&app, &id.to_string())
        {
            app.post(WindowInput::Reorder { node, arrow });
        }
        self.render();
    }

    fn move_order_up(self: Pin<&mut Self>, id: &QString) {
        self.move_order(id, OrderArrow::Up);
    }

    fn move_order_down(self: Pin<&mut Self>, id: &QString) {
        self.move_order(id, OrderArrow::Down);
    }

    fn drop_onto(self: Pin<&mut Self>, id: &QString, onto: &QString) {
        if let Some(app) = bridge::app()
            && let Some(node) = find(&app, &id.to_string())
            && let Some(onto) = find(&app, &onto.to_string())
        {
            app.post(WindowInput::Drop { node, onto });
        }
        self.render();
    }

    fn preview(&self, key: &QString, dark: bool) -> QString {
        picture(key, dark, false, layout_preview_url)
    }

    fn detail_preview(&self, key: &QString, dark: bool) -> QString {
        picture(key, dark, true, layout_detail_preview_url)
    }
}
