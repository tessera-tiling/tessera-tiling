// SPDX-License-Identifier: GPL-3.0-or-later
//! The `appearance.look` control of the neutral preferences page is the
//! window-decorations choice (`window-decorations`: keep them, or hide them on
//! tiled windows), as in the GTK window. It shows the value the configuration
//! holds and requests only that change.

use tessera_i18n::Localizer;
use tessera_settings::{Settings, UiStyle, WindowDecorations};
use tessera_ui::SectionId;
use tessera_ui::preferences::edit::{Edit, change_for, choices};
use tessera_ui::preferences::{DecorationsSupport, PreferencesChange, PreferencesModel};
use tessera_ui::view_model::{
    ControlKind, PreferencesDraft, SectionControlDescriptor, UiModel, UiStyleChoice,
    window_decorations_message_id,
};

const CONTROL: &str = "spacing.look";
const KEEP: tessera_i18n::Message = tessera_i18n::ids::UI_WINDOW_DECORATIONS_KEEP;
const HIDE_TILED: tessera_i18n::Message = tessera_i18n::ids::UI_WINDOW_DECORATIONS_HIDE_TILED;

/// The model of a session whose configuration holds `config`, over an adapter that
/// can hide decorations (the choice is not shown otherwise) and a registry that offers
/// two looks besides `auto`.
fn model_of(config: &Settings) -> UiModel {
    let mut model = UiModel::for_locale("en");
    model.preferences = PreferencesModel::from_config(config.clone(), &model.localizer());
    model.preferences.general.decorations_support = DecorationsSupport::Supported {
        refusals: Vec::new(),
    };
    model.preferences.general.ui_styles = vec![
        UiStyleChoice::AUTO,
        UiStyleChoice {
            style: UiStyle::new("gtk"),
            label_id: tessera_i18n::ids::UI_UI_STYLE_GTK,
        },
        UiStyleChoice {
            style: UiStyle::new("adwaita"),
            label_id: tessera_i18n::ids::UI_UI_STYLE_ADWAITA,
        },
    ];
    model
}

/// The model of a session whose configuration holds `decorations`.
fn model_with(decorations: WindowDecorations) -> UiModel {
    let mut config = Settings::default();
    save(
        &mut config,
        PreferencesChange::SetWindowDecorations(decorations),
    );
    model_of(&config)
}

/// Saves one appearance change the way the composition root does: its own
/// preference field and nothing else.
fn save(config: &mut Settings, change: PreferencesChange) {
    let preferences = &mut config.preferences;
    match change {
        PreferencesChange::SetUiStyle(style) => preferences.ui_style = style,
        PreferencesChange::SetWindowDecorations(decorations) => {
            preferences.window_decorations = decorations;
        }
        other => panic!("{other:?} is not an appearance change"),
    }
}

fn control(draft: &PreferencesDraft) -> SectionControlDescriptor {
    draft
        .section_controls(SectionId::Spacing)
        .into_iter()
        .find(|control| control.id == CONTROL)
        .expect("the General page has the control")
}

/// The choice is two radios; only "hide on organized windows"
/// carries a help line.
#[test]
fn the_decorations_are_two_radios_and_only_the_second_has_help() {
    let control = control(&PreferencesDraft::from_model(model_with(
        WindowDecorations::Keep,
    )));
    let options: Vec<_> = control
        .options
        .iter()
        .map(|option| (option.label_id, option.description_id))
        .collect();

    assert_eq!(control.kind, ControlKind::Radio);
    assert_eq!(
        options,
        [
            (KEEP, None),
            (
                HIDE_TILED,
                Some(tessera_i18n::ids::UI_WINDOW_DECORATIONS_HIDE_TILED_HELP)
            )
        ]
    );
}

#[test]
fn the_control_shows_the_decorations_the_configuration_holds() {
    let localizer = Localizer::with_locale("en");
    for (decorations, id) in [
        (WindowDecorations::Keep, KEEP),
        (WindowDecorations::HideTiled, HIDE_TILED),
    ] {
        let shown = control(&PreferencesDraft::from_model(model_with(decorations))).value;

        assert_eq!(shown, id.text(&localizer), "{decorations:?}");
        // The native windows select the option whose text is the shown value.
        assert!(
            choices(CONTROL, &model_with(decorations).preferences, &localizer).contains(&shown),
            "{decorations:?}: {shown:?} is not an option"
        );
    }
}

#[test]
fn the_options_are_the_two_decorations_and_each_requests_its_own() {
    let localizer = Localizer::with_locale("en");
    let model = model_with(WindowDecorations::Keep);
    let options = [
        (KEEP, WindowDecorations::Keep),
        (HIDE_TILED, WindowDecorations::HideTiled),
    ];

    assert_eq!(
        choices(CONTROL, &model.preferences, &localizer),
        options.map(|(id, _)| id.text(&localizer))
    );
    for (index, (_, decorations)) in options.into_iter().enumerate() {
        assert_eq!(
            change_for(CONTROL, Edit::Choice(index), &model.preferences, &localizer),
            Some(Ok(PreferencesChange::SetWindowDecorations(decorations)))
        );
    }
    assert_eq!(
        change_for(
            CONTROL,
            Edit::Choice(options.len()),
            &model.preferences,
            &localizer
        ),
        None
    );
}

/// The look (`ui-style`) and the decorations are two preferences of one
/// session: changing one leaves the other as it was, and both hold together.
#[test]
fn the_look_and_the_decorations_change_in_one_session_independently() {
    let localizer = Localizer::with_locale("en");
    let shown = |config: &Settings, section, id: &str| {
        PreferencesDraft::from_model(model_of(config))
            .section_controls(section)
            .into_iter()
            .find(|control| control.id == id)
            .expect("the page has the control")
            .value
    };
    let look = |config: &Settings| shown(config, SectionId::Application, "application.ui-style");
    let decorations = |config: &Settings| shown(config, SectionId::Spacing, CONTROL);

    let mut config = Settings::default();
    let (look_before, decorations_before) = (look(&config), decorations(&config));
    let preferences = model_of(&config).preferences;
    let new_look = preferences.general.ui_styles[1].clone();
    assert_eq!(
        change_for(
            "application.ui-style",
            Edit::Choice(1),
            &preferences,
            &localizer
        ),
        Some(Ok(PreferencesChange::SetUiStyle(new_look.style.clone())))
    );
    assert_eq!(
        change_for(CONTROL, Edit::Choice(1), &preferences, &localizer),
        Some(Ok(PreferencesChange::SetWindowDecorations(
            WindowDecorations::HideTiled
        )))
    );

    save(
        &mut config,
        PreferencesChange::SetUiStyle(new_look.style.clone()),
    );
    assert_eq!(look(&config), new_look.label_id.text(&localizer));
    assert_ne!(look(&config), look_before);
    assert_eq!(decorations(&config), decorations_before);

    save(
        &mut config,
        PreferencesChange::SetWindowDecorations(WindowDecorations::HideTiled),
    );
    assert_eq!(
        decorations(&config),
        window_decorations_message_id(WindowDecorations::HideTiled).text(&localizer)
    );
    assert_ne!(decorations(&config), decorations_before);
    assert_eq!(look(&config), new_look.label_id.text(&localizer));
}
