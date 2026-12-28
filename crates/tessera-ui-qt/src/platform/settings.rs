// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt settings pages (Application, AI agents, Appearance, Mouse): the trees `tessera_ui`
//! declares for them ([`SettingsState`]), realized through the Qt peer factory.
//!
//! The controller keeps no value of a page, no timer and decides no rule: the page, its
//! question and the integration change are the core controller's ([`QtApp`]). QML tells it what
//! the reader did to a node, and it hands that to the controller as an input. What QML draws is
//! the two trees, as JSON, with the drawn values of the realization.
#![allow(unsafe_code)]

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::recorder::ShortcutCaptureMachine;

use crate::peers::recorder::{QtKeyEvent, record_key};
use crate::platform::bridge;
use crate::preferences::pages::settings::*;

#[derive(Default)]
pub struct SettingsPolicyRust;

#[derive(Default)]
pub struct SettingsControllerRust {
    data: QString,
    /// Whether an integration change runs: the buttons are off meanwhile.
    busy: bool,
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
        #[qml_singleton]
        type SettingsPolicy = super::SettingsPolicyRust;
        #[qinvokable]
        #[cxx_name = "areasTail"]
        fn areas_tail(self: &SettingsPolicy) -> QString;
        #[qinvokable]
        #[cxx_name = "helpFoldIndex"]
        fn help_fold_index(self: &SettingsPolicy, name: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "recoveryActions"]
        fn recovery_actions(self: &SettingsPolicy) -> QString;
        #[qinvokable]
        #[cxx_name = "pageCache"]
        fn page_cache(self: &SettingsPolicy) -> i32;
        #[qinvokable]
        #[cxx_name = "switchDiagram"]
        fn switch_diagram(self: &SettingsPolicy, has_picture: bool, compact: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "revealThreshold"]
        fn reveal_threshold(self: &SettingsPolicy, enabled: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "ruleListAnchor"]
        fn rule_list_anchor(self: &SettingsPolicy, has_row: bool) -> QString;
        #[qobject]
        #[qml_element]
        #[qproperty(QString, data)]
        #[qproperty(bool, busy)]
        type SettingsController = super::SettingsControllerRust;
        /// Opens the page of the section at position `section` of the sidebar, or reads the
        /// session again when it is open.
        #[qinvokable]
        fn load(self: Pin<&mut SettingsController>, section: i32);
        /// A button, or a node that carries no value, was pressed.
        #[qinvokable]
        fn press(self: Pin<&mut SettingsController>, id: &QString);
        /// A switch or a radio button was ticked or cleared.
        #[qinvokable]
        fn toggle(self: Pin<&mut SettingsController>, id: &QString, on: bool);
        /// The reader chose an entry of a pop-up.
        #[qinvokable]
        fn choose(self: Pin<&mut SettingsController>, id: &QString, index: i32);
        /// An entry or a number box ended an edit with `text`.
        #[qinvokable]
        fn edit(self: Pin<&mut SettingsController>, id: &QString, text: &QString);
        /// A key press or release reached a recorder of the page while it records. The answer is
        /// JSON: what the recorder does next (`next`, as `ShortcutsController.capture` answers)
        /// and the `text` it recorded, which it sends as an edit once it has stopped.
        #[qinvokable]
        fn capture(
            self: Pin<&mut SettingsController>,
            key: i32,
            modifiers: i32,
            pressed: bool,
        ) -> QString;
        /// A knob or a spin box ended an edit with `value`.
        #[qinvokable]
        fn number(self: Pin<&mut SettingsController>, id: &QString, value: i32);
        /// The controller drew the page again: reads it.
        #[qinvokable]
        fn render(self: Pin<&mut SettingsController>);
        /// Escape on a control of the page, the neutral event: the page drops the latest draft
        /// it holds and the answer is whether it took the Escape. `false`: the window closes.
        #[qinvokable]
        fn escape(self: Pin<&mut SettingsController>) -> bool;
        /// A search answer names the control `anchor` of the open page: the core opens the
        /// folds above it.
        #[qinvokable]
        fn reveal(self: Pin<&mut SettingsController>, anchor: &QString);
    }
}

impl qobject::SettingsPolicy {
    fn areas_tail(&self) -> QString {
        use tessera_ui::toolkit::component::settings::AREAS_TAIL;
        QString::from(serde_json::json!(AREAS_TAIL).to_string())
    }
    fn help_fold_index(&self, name: &QString) -> i32 {
        use tessera_ui::toolkit::component::settings::HELP_FOLDS;
        let name = String::from(name);
        HELP_FOLDS
            .iter()
            .position(|fold| *fold == name)
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1)
    }
    fn recovery_actions(&self) -> QString {
        use tessera_ui::toolkit::component::settings::RECOVERY_ACTIONS;
        QString::from(serde_json::json!(RECOVERY_ACTIONS).to_string())
    }
    fn page_cache(&self) -> i32 {
        tessera_ui::toolkit::component::settings::PAGE_CACHE
    }
    fn switch_diagram(&self, has_picture: bool, compact: bool) -> bool {
        tessera_ui::toolkit::component::settings::show_switch_diagram(has_picture, compact)
    }
    fn reveal_threshold(&self, enabled: bool) -> bool {
        tessera_ui::toolkit::component::settings::reveal_threshold(enabled)
    }
    fn rule_list_anchor(&self, has_row: bool) -> QString {
        QString::from(tessera_ui::toolkit::component::settings::rule_list_anchor(
            has_row,
        ))
    }
}

impl qobject::SettingsController {
    /// Opens the page of the section at position `section` of the sidebar, or reads the
    /// session again when it is open.
    fn load(mut self: Pin<&mut Self>, section: i32) {
        if let Some(app) = bridge::app()
            && let Some(section) = usize::try_from(section)
                .ok()
                .and_then(|position| app.sections().get(position).copied())
        {
            let shown = {
                let controller = app.controller();
                controller
                    .page()
                    .is_some_and(|page| page.section() == section)
            };
            app.post(if shown {
                WindowInput::ModelChanged
            } else {
                WindowInput::SectionPicked(section)
            });
            self.as_mut().render();
        }
    }

    fn render(mut self: Pin<&mut Self>) {
        let json = bridge::app()
            .and_then(|app| json(&app))
            .map(|json| json.to_string())
            .unwrap_or_default();
        let busy = bridge::app().is_some_and(|app| app.integration_busy());
        self.as_mut().set_data(QString::from(json));
        self.as_mut().set_busy(busy);
    }

    fn act(self: Pin<&mut Self>, id: &QString, input: Edit) {
        if let Some(app) = bridge::app()
            && let Some(node) = find(&app, &id.to_string())
        {
            app.post(WindowInput::Edit(node, input));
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

    fn edit(self: Pin<&mut Self>, id: &QString, text: &QString) {
        self.act(id, Edit::Text(text.to_string()));
    }

    fn capture(mut self: Pin<&mut Self>, key: i32, modifiers: i32, pressed: bool) -> QString {
        let event = QtKeyEvent {
            key_code: key,
            modifiers,
            pressed,
        };
        let (next, text) = record_key(&mut self.as_mut().rust_mut().capture, event);
        let answer = serde_json::json!({ "next": next, "text": text });
        QString::from(answer.to_string())
    }

    fn number(self: Pin<&mut Self>, id: &QString, value: i32) {
        if let Ok(value) = u32::try_from(value) {
            self.act(id, Edit::Number(value));
        }
    }

    fn reveal(self: Pin<&mut Self>, anchor: &QString) {
        if let Some(app) = bridge::app() {
            let section = app.controller().page().map(|page| page.section());
            if let Some(section) = section {
                app.post(WindowInput::SearchHit {
                    section,
                    anchor: anchor.to_string(),
                });
            }
        }
        self.render();
    }

    /// Escape, the neutral event: the controller answers (the question closes, the box shows
    /// its confirmed value, or the window closes). It always takes it.
    fn escape(self: Pin<&mut Self>) -> bool {
        if let Some(app) = bridge::app() {
            app.post(WindowInput::Escape);
        }
        self.render();
        true
    }
}
