// SPDX-License-Identifier: GPL-3.0-or-later
//! A key the system refused is not a shortcut in use.
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::panel::Panel;

/// "The shortcuts panel shows only the shortcuts in use": the system refused this one.
#[test]
fn a_refused_shortcut_is_not_shown_as_in_use() {
    let l = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&l);
    for command in ["toggle-float", "show-shortcuts"] {
        let accelerator = model.shortcuts.command_accelerators[command].clone();
        model
            .shortcuts
            .collisions
            .push(tessera_ui::preferences::ShortcutCollisionRow {
                command: command.into(),
                accelerator,
                owner: "another application".into(),
            });
    }
    let panel = Panel::build(&model, &l, 1, 0, "tall", [10, 132, 255]);
    let shown = panel
        .bands
        .iter()
        .flat_map(|b| b.columns.iter().flatten())
        .any(|i| i.commands.iter().any(|c| c == "toggle-float"));
    assert!(!shown, "toggle-float is shown as a shortcut that works");
    assert!(
        panel.toggle.is_empty(),
        "the refused key 'opens and closes'"
    );
}
