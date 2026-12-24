// SPDX-License-Identifier: GPL-3.0-or-later
//! The keys of a line stand in the order of the words beside them.
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::panel::Panel;

/// The commands and the keys of the line `first` belongs to, and its text for a screen reader.
fn line(model: &PreferencesModel, first: &str) -> (Vec<String>, Vec<String>, String) {
    let l = Localizer::with_locale("en");
    Panel::build(model, &l, 2, 3, "tall", [10, 132, 255])
        .bands
        .into_iter()
        .flat_map(|band| band.columns.into_iter().flatten())
        .find(|line| line.commands.iter().any(|command| command == first))
        .map(|line| (line.commands, line.keys, line.accessible))
        .unwrap_or_else(|| panic!("no line has {first}"))
}

/// "Focus: previous · next" beside "K J" teaches the wrong key.
#[rstest::rstest]
#[case::focus("focus-ccw", "focus-cw", ["J", "K"])]
#[case::swap("swap-ccw", "swap-cw", ["J", "K"])]
#[case::focus_monitor("focus-screen-ccw", "focus-screen-cw", ["P", "N"])]
#[case::move_to_monitor("swap-screen-ccw", "swap-screen-cw", ["H", "L"])]
#[case::move_to_workspace("throw-space-left", "throw-space-right", ["B", "F"])]
#[case::main_area("shrink-main", "expand-main", ["H", "L"])]
#[case::main_windows("increase-main", "decrease-main", [",", "."])]
fn the_first_key_of_a_pair_is_the_key_of_the_first_word(
    #[case] first: &str,
    #[case] second: &str,
    #[case] defaults: [&str; 2],
) {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    let (commands, keys, accessible) = line(&model, first);
    assert_eq!(commands, [first, second]);
    assert_eq!(keys, defaults);
    let last = |key: &str| accessible.rfind(&format!("+{key}")).unwrap();
    assert!(last(defaults[0]) < last(defaults[1]), "{accessible}");

    for (command, key) in [(first, "F7"), (second, "F3")] {
        let accelerator = model
            .shortcuts
            .command_accelerators
            .get_mut(command)
            .unwrap();
        let modifiers = accelerator.rfind('>').unwrap() + 1;
        accelerator.replace_range(modifiers.., key);
    }
    let (commands, keys, _) = line(&model, first);
    assert_eq!(commands, [first, second]);
    assert_eq!(keys, ["F7", "F3"]);
}
