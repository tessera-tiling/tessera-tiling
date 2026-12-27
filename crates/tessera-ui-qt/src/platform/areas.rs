// SPDX-License-Identifier: GPL-3.0-or-later
//! Exposes the core's Areas page peers and forwards input from QML to the window controller.
//! The controller owns the page, its Undo notice and its request for a rule (it opens the
//! Rules page on a draft); this file decides nothing. The drag of a row onto a card is QML's
//! own state: the drop is the choice the row's node offers.
#![allow(unsafe_code)]

use std::pin::Pin;

use cxx_qt_lib::QString;
use serde_json::json;
use tessera_ui::SectionId;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::areas::{dragged_window, drop_edit};
use tessera_ui::preferences::window_controller::WindowInput;

use crate::platform::bridge;
use crate::preferences::pages::areas::*;

#[derive(Default)]
pub struct AreasControllerRust {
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
        type AreasController = super::AreasControllerRust;
        /// Shows Areas through the window controller, or reads the session again.
        #[qinvokable]
        fn load(self: Pin<&mut AreasController>);
        /// Reads the page again after the controller drew it.
        #[qinvokable]
        fn render(self: Pin<&mut AreasController>);
        /// A button, a chip, a card or a tab was pressed.
        #[qinvokable]
        fn press(self: Pin<&mut AreasController>, id: &QString);
        #[qinvokable]
        fn toggle(self: Pin<&mut AreasController>, id: &QString, on: bool);
        #[qinvokable]
        fn choose(self: Pin<&mut AreasController>, id: &QString, index: i32);
        #[qinvokable]
        fn edit(self: Pin<&mut AreasController>, id: &QString, text: &QString);
        /// A row was dropped on a card of the board.
        #[qinvokable]
        #[cxx_name = "dropRow"]
        fn drop_row(self: Pin<&mut AreasController>, row: &QString, card: &QString);
        /// Escape on the page: the controller decides what it drops or whether the window
        /// closes. Always `true`: the window closes itself.
        #[qinvokable]
        fn escape(self: Pin<&mut AreasController>) -> bool;
        #[qinvokable]
        #[cxx_name = "closeAfterEscape"]
        fn close_after_escape(self: &AreasController, handled: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "closedMoveIndex"]
        fn closed_move_index(self: &AreasController) -> i32;
    }
}

impl qobject::AreasController {
    fn close_after_escape(&self, handled: bool) -> bool {
        tessera_ui::toolkit::event::routing::closes_after_escape(handled)
    }

    fn closed_move_index(&self) -> i32 {
        tessera_ui::toolkit::event::routing::CLOSED_MOVE_INDEX
    }

    fn load(self: Pin<&mut Self>) {
        let Some(app) = bridge::app() else { return };
        let open = app.controller().shown() == SectionId::Session;
        app.post(if open {
            WindowInput::ModelChanged
        } else {
            WindowInput::SectionPicked(SectionId::Session)
        });
        self.render();
    }

    fn render(self: Pin<&mut Self>) {
        let Some(app) = bridge::app() else { return };
        let controller = app.controller();
        let Some(tree) = controller
            .finished_page()
            .filter(|_| controller.shown() == SectionId::Session)
        else {
            return;
        };
        let factory = app.factory();
        let data = json!({
            "tree": node_json(&factory, tree.root()),
            "drawn": drawn_json(&factory.picture_values()),
            "notice": app.page_notice(),
            "dialog": app.question_json(),
        });
        // QML answers new data at once and can call back.
        drop(controller);
        self.set_data(QString::from(data.to_string()));
    }

    fn act(self: Pin<&mut Self>, id: &QString, edit: Edit) {
        let Some(app) = bridge::app() else { return };
        let id = id.to_string();
        let node = crate::preferences::pages::settings::find(&app, &id);
        if let Some(node) = node {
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

    fn edit(self: Pin<&mut Self>, id: &QString, text: &QString) {
        self.act(id, Edit::Text(text.to_string()));
    }

    fn drop_row(self: Pin<&mut Self>, row: &QString, card: &QString) {
        let Some(app) = bridge::app() else { return };
        let (row, card) = (row.to_string(), card.to_string());
        let choice = app
            .controller()
            .page()
            .filter(|page| page.section() == SectionId::Session)
            .and_then(|page| {
                let tree = page.tree();
                let row = tree.nodes().find(|node| node.id.to_string() == row)?;
                let dragged = dragged_window(&row.id)?;
                let card = tree
                    .nodes()
                    .find(|node| node.id.key("card") == Some(card.as_str()))?;
                drop_edit(&dragged, &card.id, tree.nodes())
            });
        if let Some((node, edit)) = choice {
            app.post(WindowInput::Edit(node, edit));
            self.render();
        }
    }

    fn escape(self: Pin<&mut Self>) -> bool {
        let Some(app) = bridge::app() else {
            return false;
        };
        app.post(WindowInput::Escape);
        self.render();
        true
    }
}
