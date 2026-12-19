// SPDX-License-Identifier: GPL-3.0-or-later
//! Picking the tested window by click.

use super::*;

impl RulesPageState {
    /// Starts the pick by click a [`RulesRequest::PickWindow`] asked for; `done` runs when it
    /// ends. A pick that cannot start says why in the editor.
    pub fn begin_pick(&mut self, done: Box<dyn FnOnce(ClickPickOutcome)>) {
        if self.editor.is_none() {
            return;
        }
        let started = self.state.start_click_picker(done);
        if let Some(editor) = self.editor.as_mut() {
            editor.picking = started.is_ok();
            editor.pick_level = if started.is_ok() {
                Level::Info
            } else {
                Level::Failure
            };
            editor.pick = Some(match started {
                Ok(()) => TextRef::new(tessera_i18n::ids::UI_CLICK_PICK_WAITING),
                Err(PickStartError::Unsupported) => {
                    TextRef::new(tessera_i18n::ids::UI_WINDOW_PICKER_UNSUPPORTED)
                }
                Err(PickStartError::NeedsPermission(detail) | PickStartError::Failed(detail)) => {
                    TextRef::new(tessera_i18n::ids::UI_CLICK_PICK_FAILED)
                        .arg("detail", TextArg::Data(detail))
                }
            });
        }
        self.rebuild();
        // What the picker says is what assistive technology hears: the pick started.
        self.announcement = self.editor.as_ref().and_then(|editor| editor.pick.clone());
    }

    /// The pick by click ended. A window fills the application of the form, and its title when
    /// it has one, and the focus goes to the application field of the editor; any other end
    /// says so and leaves the focus where it is. An editor that is no longer open ignores it.
    pub fn pick_ended(&mut self, outcome: ClickPickOutcome) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        editor.picking = false;
        self.focus_return = None;
        editor.pick_level = if matches!(outcome, ClickPickOutcome::Failed(_)) {
            Level::Failure
        } else {
            Level::Info
        };
        editor.pick = Some(match outcome {
            ClickPickOutcome::Picked(row) => {
                let chosen = RuleForm::from_window(&row);
                editor.app_display = Some(row.known_name().to_owned());
                editor.form.app = chosen.app;
                if !chosen.title.is_empty() {
                    editor.form.title = chosen.title;
                }
                self.focus_return = Some(
                    rule_editor::dialog_id(&self.window)
                        .child("when")
                        .child("app")
                        .child("entry"),
                );
                TextRef::new(tessera_i18n::ids::UI_CLICK_PICK_PICKED)
                    .arg("app", TextArg::Data(self.state.app_display_name(&row.app)))
            }
            ClickPickOutcome::Cancelled => TextRef::new(tessera_i18n::ids::UI_CLICK_PICK_CANCELLED),
            ClickPickOutcome::Failed(detail) => {
                TextRef::new(tessera_i18n::ids::UI_CLICK_PICK_FAILED)
                    .arg("detail", TextArg::Data(detail))
            }
        });
        self.rebuild();
        // What the picker says is what assistive technology hears: how the pick ended.
        self.announcement = self.editor.as_ref().and_then(|editor| editor.pick.clone());
    }
}
