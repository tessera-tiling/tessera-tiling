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

/// Only a run of digits hides the keys between the first and the last one.
#[rstest::rstest]
#[case::three_monitors(3, 3, "throw-screen-1", &["W", "E", "Y"])]
#[case::five_monitors(5, 3, "focus-screen-1", &["W", "E", "R", "Q", "G"])]
#[case::three_workspaces(3, 3, "throw-space-1", &["1", "2", "3"])]
#[case::ten_workspaces(3, 10, "throw-space-1", &["1", "…", "0"])]
fn a_line_shows_each_key_that_a_person_cannot_guess(
    #[case] monitors: usize,
    #[case] areas: usize,
    #[case] first: &str,
    #[case] wanted: &[&str],
) {
    let l = Localizer::with_locale("en");
    let model = PreferencesModel::new(&l);
    let panel = Panel::build(&model, &l, monitors, areas, "tall", [10, 132, 255]);
    let lines = panel
        .bands
        .iter()
        .flat_map(|band| band.columns.iter().flatten());
    let keys: Vec<_> = lines
        .filter(|line| line.commands[0] == first)
        .map(|line| line.keys.clone())
        .collect();
    assert_eq!(keys, [wanted]);
}

/// The panel and the page Shortcuts name a key in the same way, on every system.
#[rstest::rstest]
#[case::macos(tessera_ui::Platform::MacOs, &["⌥", "⇧"])]
#[case::windows(tessera_ui::Platform::Windows, &["Alt", "Shift"])]
#[case::linux(tessera_ui::Platform::Linux, &["Alt", "Shift"])]
fn the_keys_have_the_names_of_the_page_shortcuts(
    #[case] platform: tessera_ui::Platform,
    #[case] modifiers: &[&str],
) {
    let l = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&l);
    model.general.terms = tessera_ui::session_terms(Some(platform));
    let panel = Panel::build(&model, &l, 1, 1, "tall", [10, 132, 255]);
    assert_eq!(panel.bands[0].modifiers, modifiers);
    let swap = panel.bands[0].columns[1]
        .iter()
        .find(|line| line.commands[0] == "swap-main")
        .unwrap();
    assert_eq!(swap.keys, ["Enter"]);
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
