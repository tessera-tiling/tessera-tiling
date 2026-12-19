// SPDX-License-Identifier: GPL-3.0-or-later
//! The conflict a shortcut row shows is the sentence the model words, once.

use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::sections::{
    describe_command_shortcuts, describe_shortcuts, mark_shortcut_conflicts,
};
use tessera_ui::{ShortcutAction, ShortcutCollisionRow};

const SENTENCE: &str = "Already used by Some App.";

fn collision(command: &str) -> ShortcutCollisionRow {
    ShortcutCollisionRow {
        command: command.into(),
        accelerator: "<Super>j".into(),
        owner: SENTENCE.into(),
    }
}

#[test]
fn a_command_row_carries_the_collision_sentence_unwrapped() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model
        .shortcuts
        .collisions
        .push(collision(ShortcutAction::FocusMain.action_id()));
    let rows = describe_command_shortcuts(&localizer, &model);
    let row = rows
        .iter()
        .find(|row| row.command == ShortcutAction::FocusMain.action_id())
        .expect("the focus-main row");
    assert_eq!(row.conflict.as_deref(), Some(SENTENCE));
}

#[test]
fn an_action_row_carries_the_collision_sentence_unwrapped() {
    let localizer = Localizer::with_locale("en");
    let mut shortcuts = tessera_ui::preferences::ShortcutsPaneModel::default();
    shortcuts
        .collisions
        .push(collision(ShortcutAction::FocusMain.action_id()));
    let mut rows = describe_shortcuts(&localizer);
    mark_shortcut_conflicts(&mut rows, &shortcuts);
    let row = rows
        .iter()
        .find(|row| row.action == ShortcutAction::FocusMain)
        .expect("the focus-main row");
    assert_eq!(row.conflict.as_deref(), Some(SENTENCE));
}
