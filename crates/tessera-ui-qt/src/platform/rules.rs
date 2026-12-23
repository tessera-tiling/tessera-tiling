// SPDX-License-Identifier: GPL-3.0-or-later
//! Exposes the core's Rules page and its rule editor peers and forwards input from QML to the
//! window controller. The controller owns the page, the editor, the pick by click, the
//! reorder, what the page says and its Undo notice; this file decides nothing.
#![allow(unsafe_code)]

use std::pin::Pin;

use cxx_qt_lib::QString;
use serde_json::json;
use tessera_ui::SectionId;
use tessera_ui::preferences::OrderArrow;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::NodeId;

use crate::peers::json::{drawn_of, node_json};
use crate::platform::bridge;
use crate::preferences::app::QtApp;

#[derive(Default)]
pub struct RulesControllerRust {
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
        type RulesController = super::RulesControllerRust;
        /// Shows Rules through the window controller, or reads the session again.
        #[qinvokable]
        fn load(self: Pin<&mut RulesController>);
        /// Reads the page again after the controller drew it.
        #[qinvokable]
        fn render(self: Pin<&mut RulesController>);
        /// A button of the rules page was pressed.
        #[qinvokable]
        fn press(self: Pin<&mut RulesController>, id: &QString);
        /// A switch of the rules page was flipped.
        #[qinvokable]
        fn toggle(self: Pin<&mut RulesController>, id: &QString, on: bool);
        /// A pop-up of the rules page shows another option.
        #[qinvokable]
        fn choose(self: Pin<&mut RulesController>, id: &QString, index: i32);
        /// A number field of the rules page changed.
        #[qinvokable]
        fn number(self: Pin<&mut RulesController>, id: &QString, value: i32);
        /// A field of the rules page changed.
        #[qinvokable]
        fn edit(self: Pin<&mut RulesController>, id: &QString, text: &QString);
        /// Escape on the rules page: the controller decides what it drops or whether the
        /// window closes. Always `true`: the window closes itself.
        #[qinvokable]
        fn escape(self: Pin<&mut RulesController>) -> bool;
        /// The core's Alt+Up shortcut sequence.
        #[qinvokable]
        #[cxx_name = "moveOrderUpShortcut"]
        fn move_order_up_shortcut(self: &RulesController) -> QString;
        /// The core's Alt+Down shortcut sequence.
        #[qinvokable]
        #[cxx_name = "moveOrderDownShortcut"]
        fn move_order_down_shortcut(self: &RulesController) -> QString;
        /// The reader moved an area rule earlier: `earlier` is the button of that move.
        #[qinvokable]
        #[cxx_name = "moveOrderUp"]
        fn move_order_up(self: Pin<&mut RulesController>, earlier: &QString, later: &QString);
        /// The reader moved an area rule later: `later` is the button of that move.
        #[qinvokable]
        #[cxx_name = "moveOrderDown"]
        fn move_order_down(self: Pin<&mut RulesController>, earlier: &QString, later: &QString);
        /// The reader dropped an area rule at `from` onto the place `to`.
        #[qinvokable]
        #[cxx_name = "moveOrderTo"]
        fn move_order_to(self: Pin<&mut RulesController>, from: i32, to: i32);
        /// The row `id` of an area rule was dragged and dropped on the row `onto`: its rule takes
        /// the place of the other.
        #[qinvokable]
        #[cxx_name = "dropOnto"]
        fn drop_onto(self: Pin<&mut RulesController>, id: &QString, onto: &QString);
    }
}

impl qobject::RulesController {
    fn load(self: Pin<&mut Self>) {
        let Some(app) = bridge::app() else { return };
        let open = app.controller().shown() == SectionId::Rules;
        app.post(if open {
            WindowInput::ModelChanged
        } else {
            WindowInput::SectionPicked(SectionId::Rules)
        });
        self.render();
    }

    fn render(self: Pin<&mut Self>) {
        let Some(app) = bridge::app() else { return };
        let controller = app.controller();
        let Some(page) = controller
            .page()
            .filter(|page| page.section() == SectionId::Rules)
        else {
            return;
        };
        let tree = controller.finished_page().expect("the Rules page is open");
        let factory = app.factory();
        let heard = app.heard();
        let data = json!({
            "tree": node_json(&factory, tree.root()),
            "dialog": page.dialog().and_then(|tree| node_json(&app.dialog_factory(), tree.root())),
            "drawn": drawn_of(&factory),
            "notice": app.page_notice(),
            "heard": { "seq": heard.seq, "text": heard.text, "focus": heard.focus },
            "orderHint": app.order_hint_json(),
        });
        self.set_data(QString::from(data.to_string()));
    }

    /// The reader acted on the node `id` of the page or of its editor.
    fn act(self: Pin<&mut Self>, id: &QString, edit: Edit) {
        let Some(app) = bridge::app() else { return };
        if let Some(node) = find(&app, &id.to_string()) {
            app.post(WindowInput::Edit(node, edit));
            self.render();
        }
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

    fn edit(self: Pin<&mut Self>, id: &QString, text: &QString) {
        self.act(id, Edit::Text(text.to_string()));
    }

    fn escape(self: Pin<&mut Self>) -> bool {
        let Some(app) = bridge::app() else {
            return false;
        };
        app.post(WindowInput::Escape);
        self.render();
        true
    }

    fn move_order_up_shortcut(&self) -> QString {
        QString::from(OrderArrow::Up.shortcut_sequence())
    }

    fn move_order_down_shortcut(&self) -> QString {
        QString::from(OrderArrow::Down.shortcut_sequence())
    }

    fn move_order(self: Pin<&mut Self>, earlier: &QString, later: &QString, arrow: OrderArrow) {
        let id = if arrow.moves_earlier() {
            earlier
        } else {
            later
        };
        self.act(id, Edit::Press);
    }

    fn move_order_up(self: Pin<&mut Self>, earlier: &QString, later: &QString) {
        self.move_order(earlier, later, OrderArrow::Up);
    }

    fn move_order_down(self: Pin<&mut Self>, earlier: &QString, later: &QString) {
        self.move_order(earlier, later, OrderArrow::Down);
    }

    fn move_order_to(self: Pin<&mut Self>, from: i32, to: i32) {
        let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) else {
            return;
        };
        let Some(app) = bridge::app() else { return };
        app.post(WindowInput::MoveItem { from, to });
        self.render();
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
}

/// The node of the Rules page or of its editor that `id` names.
fn find(app: &QtApp, id: &str) -> Option<NodeId> {
    let controller = app.controller();
    controller
        .page()
        .filter(|page| page.section() == SectionId::Rules)
        .and_then(|page| {
            let named = |tree: &Tree| {
                tree.nodes()
                    .find(|node| node.id.to_string() == id)
                    .map(|node| node.id.clone())
            };
            named(page.tree()).or_else(|| page.dialog().and_then(named))
        })
}
