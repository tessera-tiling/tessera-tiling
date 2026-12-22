// SPDX-License-Identifier: GPL-3.0-or-later
//! Exposes the core's About page peers and forwards input from QML to the window controller.
//! The controller owns the page, its folds, the two questions it asks (the integration consent
//! and "Restore layouts?"), the license opener's outcome, the copy confirmations and the way
//! to the Shortcuts conflicts; this file decides nothing.
#![allow(unsafe_code)]

use std::pin::Pin;

use cxx_qt_lib::QString;
use serde_json::json;
use tessera_ui::SectionId;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::fold::FoldState;

use crate::peers::json::{drawn_of, node_json};
use crate::platform::bridge;
use crate::preferences::pages::about::*;

#[derive(Default)]
pub struct AboutControllerRust {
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
        type AboutController = super::AboutControllerRust;
        /// Shows About through the window controller, or reads the session again when shown.
        #[qinvokable]
        fn load(self: Pin<&mut AboutController>);
        /// Reads the About peers after the window drew them.
        #[qinvokable]
        fn render(self: Pin<&mut AboutController>);
        /// A button, a fold or a button of the open question was pressed.
        #[qinvokable]
        fn press(self: Pin<&mut AboutController>, id: &QString);
        /// A search answer names `anchor`: the fold that holds it opens. Says the id of that
        /// fold, empty when no fold holds it.
        #[qinvokable]
        fn reveal(self: Pin<&mut AboutController>, anchor: &QString) -> QString;
    }
}

impl qobject::AboutController {
    fn load(self: Pin<&mut Self>) {
        let Some(app) = bridge::app() else { return };
        app.post(if shown(&app) {
            WindowInput::ModelChanged
        } else {
            WindowInput::SectionPicked(SectionId::About)
        });
        self.render();
    }

    fn render(self: Pin<&mut Self>) {
        let Some(app) = bridge::app() else { return };
        let controller = app.controller();
        let Some(page) = controller
            .page()
            .filter(|page| page.section() == SectionId::About)
        else {
            return;
        };
        let factory = app.factory();
        let data = json!({
            "tree": node_json(&factory, page.tree().root()),
            "dialog": app.question_json(),
            "drawn": drawn_of(&factory),
            "busy": app.integration_busy(),
            "result": page.tree().get(&tessera_ui::preferences::pages::integration::result_id(&page.tree().root().id)).and_then(|node|match &node.state{tessera_ui::toolkit::component::NodeState::Text(text)=>Some(text.clone()),_=>app.integration_result().map(|(text,_)|text)}).unwrap_or_default(),
        });
        self.set_data(QString::from(data.to_string()));
    }

    fn press(self: Pin<&mut Self>, id: &QString) {
        if let Some(app) = bridge::app()
            && let Some(node) = find(&app, &id.to_string())
        {
            app.post(WindowInput::Edit(node, Edit::Press));
        }
        self.render();
    }

    fn reveal(self: Pin<&mut Self>, anchor: &QString) -> QString {
        let anchor = anchor.to_string();
        let Some(app) = bridge::app() else {
            return QString::default();
        };
        let fold = app
            .controller()
            .page()
            .and_then(|page| FoldState::fold_of_anchor(page.tree(), &anchor))
            .map(|id| id.to_string())
            .unwrap_or_default();
        app.post(WindowInput::SearchHit {
            section: SectionId::About,
            anchor,
        });
        self.render();
        QString::from(fold)
    }
}
