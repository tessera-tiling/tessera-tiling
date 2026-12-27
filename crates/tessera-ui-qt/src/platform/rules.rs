// SPDX-License-Identifier: GPL-3.0-or-later
//! Exposes the core's Rules page and its rule editor peers and forwards input from QML to the
//! window controller. The controller owns the page, the editor, the pick by click, the
//! reorder, what the page says and its Undo notice; this file decides nothing.
#![allow(unsafe_code)]

use std::pin::Pin;

use cxx_qt_lib::{QSizeF, QString};
use serde_json::json;
use tessera_ui::SectionId;
use tessera_ui::preferences::OrderArrow;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::event::reorder::{self, ORDER_REASONS};
use tessera_ui::toolkit::id::NodeId;

use crate::peers::json::{drawn_of, node_json};
use crate::platform::bridge;
use crate::preferences::app::QtApp;
use crate::preferences::pages::settings::{editor_json, find};

#[derive(Default)]
pub struct RulesControllerRust {
    data: QString,
}

#[cxx_qt::bridge]
mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        include!("cxx-qt-lib/qsizef.h");
        type QSizeF = cxx_qt_lib::QSizeF;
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
        /// A search answer names `anchor`: the controller shows it.
        #[qinvokable]
        fn reveal(self: Pin<&mut RulesController>, anchor: &QString);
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
        /// The row `id` of an area rule was dragged and dropped on the row `onto`: its rule takes
        /// the place of the other.
        #[qinvokable]
        #[cxx_name = "dropOnto"]
        fn drop_onto(self: Pin<&mut RulesController>, id: &QString, onto: &QString);
        #[qinvokable]
        #[cxx_name = "acceptsRowDrop"]
        fn accepts_row_drop(
            self: &RulesController,
            same: bool,
            source: &QString,
            target: &QString,
            earlier: bool,
            later: bool,
        ) -> bool;
        #[qinvokable]
        #[cxx_name = "usesOrderKeycaps"]
        fn uses_order_keycaps(self: &RulesController, group: &QString, has_hint: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "unorderedMoveSpace"]
        fn unordered_move_space(
            self: &RulesController,
            has_order: bool,
            wide: bool,
            control: f64,
            gap: f64,
        ) -> QSizeF;
    }
}

impl qobject::RulesController {
    fn accepts_row_drop(
        &self,
        same: bool,
        source: &QString,
        target: &QString,
        earlier: bool,
        later: bool,
    ) -> bool {
        reorder::accepts_rule_drop(
            same,
            &String::from(source),
            &String::from(target),
            earlier,
            later,
        )
    }

    fn uses_order_keycaps(&self, group: &QString, has_hint: bool) -> bool {
        reorder::uses_order_keycaps(&String::from(group), has_hint)
    }

    fn unordered_move_space(&self, has_order: bool, wide: bool, control: f64, gap: f64) -> QSizeF {
        let (width, height) =
            reorder::unordered_move_space(has_order, wide, control, gap).unwrap_or_default();
        QSizeF::new(width, height)
    }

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
            "dialog": editor_json(&app, page),
            "drawn": drawn_of(&factory),
            "notice": app.page_notice(),
            "heard": { "seq": heard.seq, "text": heard.text, "focus": heard.focus },
            "orderHint": app.order_hint_json(),
            "orderReasons": ORDER_REASONS,
        });
        // QML answers new data at once and can call back.
        drop(controller);
        self.set_data(QString::from(data.to_string()));
    }

    /// The reader acted on the node `id` of the page or of its editor.
    fn act(self: Pin<&mut Self>, id: &QString, edit: Edit) {
        let Some(app) = bridge::app() else { return };
        if let Some(node) = rule_node(&app, &id.to_string()) {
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

    fn reveal(self: Pin<&mut Self>, anchor: &QString) {
        let Some(app) = bridge::app() else { return };
        app.post(WindowInput::SearchHit {
            section: SectionId::Rules,
            anchor: anchor.to_string(),
        });
        self.render();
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

    fn drop_onto(self: Pin<&mut Self>, id: &QString, onto: &QString) {
        if let Some(app) = bridge::app()
            && let Some(node) = rule_node(&app, &id.to_string())
            && let Some(onto) = rule_node(&app, &onto.to_string())
        {
            app.post(WindowInput::Drop { node, onto });
        }
        self.render();
    }
}

/// The node of the Rules page or of its editor that `id` names.
fn rule_node(app: &QtApp, id: &str) -> Option<NodeId> {
    if app.controller().shown() != SectionId::Rules {
        return None;
    }
    find(app, id)
}
