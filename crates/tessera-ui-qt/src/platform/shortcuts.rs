// SPDX-License-Identifier: GPL-3.0-or-later
//! Exposes the core's Shortcuts page peers and forwards input from QML to the window
//! controller. The controller owns the page, its Escape, its search reveal, what it says and
//! where the focus goes; this file decides nothing.
#![allow(unsafe_code)]

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use serde_json::json;
use tessera_ui::SectionId;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::recorder::ShortcutCaptureMachine;

use crate::peers::json::{drawn_of, node_json};
use crate::peers::recorder::{QtKeyEvent, record_key};
use crate::platform::bridge;

#[derive(Default)]
pub struct ShortcutsControllerRust {
    data: QString,
    capture: ShortcutCaptureMachine,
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
        type ShortcutsController = super::ShortcutsControllerRust;
        /// Shows Shortcuts through the window controller.
        #[qinvokable]
        fn load(self: Pin<&mut ShortcutsController>);
        /// Reads the page again after the controller drew it.
        #[qinvokable]
        fn render(self: Pin<&mut ShortcutsController>);
        #[qinvokable]
        fn show_conflict(self: &ShortcutsController, recording: bool, has_conflict: bool) -> bool;
        #[qinvokable]
        fn show_change(self: &ShortcutsController, recording: bool) -> bool;
        #[qinvokable]
        fn change_enabled(
            self: &ShortcutsController,
            recorder_enabled: bool,
            has_change: bool,
            change_enabled: bool,
        ) -> bool;
        /// A chip, the clear button or the toggle of the base combinations was pressed.
        #[qinvokable]
        fn press(self: Pin<&mut ShortcutsController>, id: &QString);
        /// A search answer names `anchor`: the fold of the page that holds it opens.
        #[qinvokable]
        fn reveal(self: Pin<&mut ShortcutsController>, anchor: &QString);
        /// A box of a base combination was ticked or cleared.
        #[qinvokable]
        fn toggle(self: Pin<&mut ShortcutsController>, id: &QString, on: bool);
        /// The reader chose an entry of the "More" menu of a row.
        #[qinvokable]
        fn choose(self: Pin<&mut ShortcutsController>, id: &QString, index: i32);
        /// The search entry changed, or a recorder recorded `text`, a combination.
        #[qinvokable]
        fn edit(self: Pin<&mut ShortcutsController>, id: &QString, text: &QString);
        /// Escape on the page: the controller decides what it drops or whether the window
        /// closes. Always `true`: the window closes itself.
        #[qinvokable]
        fn escape(self: Pin<&mut ShortcutsController>) -> bool;
        /// A key press or release (`Qt::Key`, `Qt::KeyboardModifiers`, press flag) reached
        /// the recorder `id` while it records. The answer is what the native recorder does
        /// next: `listen` (it keeps recording), `stop` (it stops and keeps the focus) or
        /// `leave` (it stops and the focus moves on).
        #[qinvokable]
        fn capture(
            self: Pin<&mut ShortcutsController>,
            id: &QString,
            key: i32,
            modifiers: i32,
            pressed: bool,
        ) -> QString;
    }
}

impl qobject::ShortcutsController {
    fn load(self: Pin<&mut Self>) {
        let Some(app) = bridge::app() else { return };
        let open = app.controller().shown() == SectionId::Shortcuts;
        app.post(if open {
            WindowInput::ModelChanged
        } else {
            WindowInput::SectionPicked(SectionId::Shortcuts)
        });
        self.render();
    }

    fn show_conflict(&self, recording: bool, has_conflict: bool) -> bool {
        ShortcutCaptureMachine::shows_conflict(recording, has_conflict)
    }

    fn show_change(&self, recording: bool) -> bool {
        ShortcutCaptureMachine::shows_change(recording)
    }

    fn change_enabled(
        &self,
        recorder_enabled: bool,
        has_change: bool,
        change_enabled: bool,
    ) -> bool {
        ShortcutCaptureMachine::change_enabled(
            recorder_enabled,
            has_change.then_some(change_enabled),
        )
    }

    fn render(self: Pin<&mut Self>) {
        let Some(app) = bridge::app() else { return };
        let controller = app.controller();
        let Some(tree) = controller
            .finished_page()
            .filter(|_| controller.shown() == SectionId::Shortcuts)
        else {
            return;
        };
        let factory = app.factory();
        let heard = app.heard();
        let data = json!({
            "tree": node_json(&factory, tree.root()),
            "drawn": drawn_of(&factory),
            "changeText": ShortcutCaptureMachine::change_caption(&app.localizer()),
            "headerActions": tessera_ui::preferences::pages::shortcuts::HEADER_ACTIONS,
            "heard": { "seq": heard.seq, "text": heard.text, "focus": heard.focus },
        });
        // QML answers new data at once and can call back, for example when a recorder stops.
        drop(controller);
        self.set_data(QString::from(data.to_string()));
    }

    fn act(self: Pin<&mut Self>, id: &QString, edit: Edit) {
        let Some(app) = bridge::app() else { return };
        let id = id.to_string();
        let node = app
            .controller()
            .page()
            .filter(|page| page.section() == SectionId::Shortcuts)
            .and_then(|page| page.tree().nodes().find(|node| node.id.to_string() == id))
            .map(|node| node.id.clone());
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

    fn reveal(self: Pin<&mut Self>, anchor: &QString) {
        let Some(app) = bridge::app() else { return };
        app.post(WindowInput::SearchHit {
            section: SectionId::Shortcuts,
            anchor: anchor.to_string(),
        });
        self.render();
    }

    fn capture(
        mut self: Pin<&mut Self>,
        id: &QString,
        key: i32,
        modifiers: i32,
        pressed: bool,
    ) -> QString {
        let event = QtKeyEvent {
            key_code: key,
            modifiers,
            pressed,
        };
        let (next, text) = record_key(&mut self.as_mut().rust_mut().capture, event);
        if let Some(text) = text {
            self.act(id, Edit::Text(text));
        }
        QString::from(next)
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
