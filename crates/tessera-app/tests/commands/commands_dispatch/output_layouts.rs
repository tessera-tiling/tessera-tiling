// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn select_layout_shortcut_toggles_back_but_the_select_command_only_sets() {
    use tessera_core::layout::LayoutId;

    let mut fx = fixture(CONFIG);
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);

    // `select-wide-layout` shortcut: Tall -> Wide, then back to Tall.
    fx.session
        .handle(Input::Action("select-wide-layout".into()))
        .result
        .unwrap();
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);
    fx.session
        .handle(Input::Action("select-wide-layout".into()))
        .result
        .unwrap();
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Tall,
        "shortcut toggles"
    );

    // `Command::SelectLayout` (preferences, tray, config) never toggles.
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Wide,
        "command sets"
    );
}

#[test]
fn reloading_the_configuration_does_not_toggle_the_active_layout_back() {
    use tessera_core::layout::LayoutId;

    let mut fx = fixture(CONFIG);
    // The shortcut leaves Tall behind, so a previous layout is on record.
    fx.session
        .handle(Input::Action("select-wide-layout".into()))
        .result
        .unwrap();
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);

    // Reload with `wide` first: the first configured layout is already current.
    std::fs::write(&fx.config, "layouts:\n  - wide\n  - tall\n").unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Wide,
        "reload sets the first layout instead of toggling back to Tall"
    );
}

#[test]
fn per_output_layout_survives_reload_and_restart() {
    use tessera_core::layout::LayoutId;
    use tessera_core::model::ArrangementMode;

    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    // Window 1, focused, lives on output A: only A leaves Tall.
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .map(drop)
    .unwrap();
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column
    );
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(b))].layout(),
        LayoutId::Tall
    );

    // The choice is on disk under the Tessera extension key, by the key of the output.
    fx.write_scheduled_save();
    let (stored, diagnostics) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(
        stored.output_layouts().get("port-a"),
        Some(&LayoutId::Column)
    );
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.field.as_deref()
                != Some(tessera_config::OUTPUT_LAYOUTS_KEY)),
        "the extension key is a supported key"
    );

    // Reload: the cycle starts with `tall`, yet A keeps its own layout.
    fx.session.handle(Input::Reload).result.unwrap();
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column
    );

    // Restart: a fresh session restores the arrangement and the layout of each output.
    let restarted = reopen(&fx.config, &fx.shared);
    let a = output_id(&restarted, "A");
    let b = output_id(&restarted, "B");
    assert_eq!(
        restarted.state().layouts()[&restarted.state().layout_slot(Some(a))].layout(),
        LayoutId::Column
    );
    assert_eq!(
        restarted.state().layouts()[&restarted.state().layout_slot(Some(b))].layout(),
        LayoutId::Tall
    );
}

#[test]
fn scope_and_arrangement_actions_reach_the_reducer() {
    let mut fx = fixture(CONFIG);
    let a = output_id(&fx.session, "A");

    // `scope-focused-output` is the only scope action that needs the session:
    // it resolves the output that owns the focused window.
    fx.session
        .handle(Input::Action("scope-focused-output".into()))
        .result
        .unwrap();
    assert_eq!(fx.session.state().policy.scope, TilingScope::Output(a));

    fx.session
        .handle(Input::Action("scope-all-outputs".into()))
        .result
        .unwrap();
    assert_eq!(fx.session.state().policy.scope, TilingScope::AllOutputs);

    fx.session
        .handle(Input::Action("arrangement-independent-per-output".into()))
        .result
        .unwrap();
    assert_eq!(
        fx.session.state().policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );

    fx.session
        .handle(Input::Action("arrangement-shared".into()))
        .result
        .unwrap();
    assert_eq!(
        fx.session.state().policy.arrangement,
        ArrangementMode::Shared
    );

    // `scope-focused-screen` is the historical spelling of the same choice.
    fx.session
        .handle(Input::Action("scope-focused-screen".into()))
        .result
        .unwrap();
    assert_eq!(fx.session.state().policy.scope, TilingScope::Output(a));
}

#[test]
fn scope_and_arrangement_actions_have_stable_ids_and_labels() {
    for id in [
        "scope-all-outputs",
        "scope-focused-output",
        "scope-focused-screen",
        "arrangement-shared",
        "arrangement-independent-per-output",
    ] {
        assert!(
            tessera_core::actions::RUNTIME_ACTION_IDS.contains(&id),
            "`{id}` must be exposed as a runtime action"
        );
        assert!(
            tessera_ui::command_message_id(id).is_some(),
            "`{id}` must resolve a catalog label"
        );
    }
    assert_eq!(
        tessera_core::actions::action_command("arrangement-independent-per-output"),
        Some(Command::SelectArrangement(
            ArrangementMode::IndependentPerOutput
        ))
    );
    assert_eq!(
        tessera_core::actions::action_command("scope-all-outputs"),
        Some(Command::SelectScope(TilingScope::AllOutputs))
    );
}

#[test]
fn saving_per_output_layouts_keeps_unknown_yaml_keys_and_entries() {
    use tessera_core::layout::LayoutId;
    use tessera_core::model::ArrangementMode;

    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\n\
         mystery-key:\n  nested: [1, 2]\n\
         tessera-output-layouts:\n  Offline-1: future-layout\n  B: wide\n",
    );
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    // B was stored as `wide` and restored; A is chosen now.
    let b = output_id(&fx.session, "B");
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(b))].layout(),
        LayoutId::Wide
    );
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .map(drop)
    .unwrap();
    fx.write_scheduled_save();

    let text = std::fs::read_to_string(&fx.config).unwrap();
    let (stored, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(
        stored.output_layouts().get("port-a"),
        Some(&LayoutId::Column)
    );
    assert_eq!(stored.output_layouts().get("port-b"), Some(&LayoutId::Wide));
    assert!(text.contains("mystery-key"), "unknown key kept: {text}");
    assert!(
        text.contains("Offline-1") && text.contains("future-layout"),
        "entry for an absent output and unknown layout kept: {text}"
    );
}

#[test]
fn the_builtin_display_keeps_no_screen_padding_while_the_other_output_keeps_its_own() {
    let mut fx = fixture_off_plan(
        "layouts:\n  - tall\n  - wide\n\
         screen-padding-top: 20\n\
         screen-padding-right: 20\n\
         screen-padding-bottom: 20\n\
         screen-padding-left: 20\n\
         disable-padding-on-builtin-display: true\n",
    );
    // The fake backend reports the first screen as the display built into the
    // machine.
    *fx.shared.builtin_output.lock().unwrap() = Some(SCREEN_A);

    fx.session.handle(Input::Start).result.unwrap();
    fx.shared.take();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Tall,
    )))
    .map(drop)
    .unwrap();
    // The same layout again sends nothing new while the frames are awaited;
    // the next inventory still contradicts them, so the conciliator sends
    // them again.
    fx.session.handle(Input::Tick).result.unwrap();

    let log = fx.shared.take();
    // The built-in output fills its work area: no padding at all.
    assert!(
        log.iter().any(|entry| entry == "geometry:1:0,0,500x800"),
        "built-in output keeps the padding: {log:?}"
    );
    // Every other output keeps the configured padding.
    assert!(
        log.iter()
            .any(|entry| entry == "geometry:3:1020,20,960x760"),
        "the external output lost its padding: {log:?}"
    );
}

/// The per-output layout a session starts with, once the outputs choose
/// their layout independently.
fn startup_output_layout(session: &App, name: &str) -> tessera_core::layout::LayoutId {
    let output = output_id(session, name);
    session.state().layouts()[&session.state().layout_slot(Some(output))].layout()
}

#[test]
fn restore_layouts_on_launch_off_ignores_the_persisted_output_layouts() {
    use tessera_core::layout::LayoutId;
    use tessera_core::model::ArrangementMode;

    // The stored layout for A is `column`; the configured cycle starts with
    // `tall`, so the two answers differ.
    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\n\
         restore-layouts-on-launch: false\n\
         tessera-output-layouts:\n  A: column\n",
    );
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();

    assert_eq!(
        startup_output_layout(&fx.session, "A"),
        LayoutId::Tall,
        "the preference off must start from the configured layout"
    );
    assert_eq!(
        startup_output_layout(&fx.session, "B"),
        LayoutId::Tall,
        "an output without a stored layout starts from the configured one"
    );
}

#[test]
fn restore_layouts_on_launch_on_applies_the_persisted_output_layouts() {
    use tessera_core::layout::LayoutId;
    use tessera_core::model::ArrangementMode;

    // The same configuration, with the preference on (its default).
    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\n\
         restore-layouts-on-launch: true\n\
         tessera-output-layouts:\n  A: column\n",
    );
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();

    assert_eq!(
        startup_output_layout(&fx.session, "A"),
        LayoutId::Column,
        "the preference on must apply the stored layout"
    );
    assert_eq!(
        startup_output_layout(&fx.session, "B"),
        LayoutId::Tall,
        "an output without a stored layout starts from the configured one"
    );
}

/// The preference governs the restart, not the record: the layouts the user
/// chose are still written while the preference is off.
#[test]
fn restore_layouts_on_launch_off_still_persists_the_chosen_layouts() {
    use tessera_core::layout::LayoutId;
    use tessera_core::model::ArrangementMode;

    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\n\
         restore-layouts-on-launch: false\n",
    );
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .map(drop)
    .unwrap();
    fx.write_scheduled_save();

    let (stored, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(
        stored.output_layouts().get("port-a"),
        Some(&LayoutId::Column),
        "the preference off must not destroy the stored layouts"
    );
}

/// Turning the preference off while the session runs governs the next
/// start, not the running layouts.
#[test]
fn restore_layouts_on_launch_changed_at_runtime_waits_for_the_next_start() {
    use tessera_core::layout::LayoutId;
    use tessera_core::model::ArrangementMode;
    use tessera_ui::preferences::PreferencesChange;

    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\n\
         tessera-output-layouts:\n  A: column\n",
    );
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    assert_eq!(
        startup_output_layout(&fx.session, "A"),
        LayoutId::Column,
        "the preference starts on, so the stored layout comes back"
    );

    // The user turns the preference off; the running layouts stay put.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetRestoreLayoutsOnLaunch(false),
    )
    .unwrap();
    assert_eq!(
        startup_output_layout(&fx.session, "A"),
        LayoutId::Column,
        "the change must not move the running layouts"
    );
    let (stored, _) = tessera_config::load_config(&fx.config).unwrap();
    assert!(
        !stored.preferences().unwrap().restore_layouts_on_launch,
        "the preference must be persisted"
    );

    // The next start honours it.
    let mut restarted = reopen(&fx.config, &fx.shared);
    restarted
        .handle(tessera_app::wiring::Input::Command(
            Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        ))
        .result
        .map(drop)
        .unwrap();
    assert_eq!(
        startup_output_layout(&restarted, "A"),
        LayoutId::Tall,
        "the next start must begin from the configured layout"
    );
}

#[test]
fn the_builtin_display_keeps_its_screen_padding_while_the_preference_is_off() {
    let mut fx = fixture_off_plan(
        "layouts:\n  - tall\n  - wide\n\
         screen-padding-top: 20\n\
         screen-padding-right: 20\n\
         screen-padding-bottom: 20\n\
         screen-padding-left: 20\n",
    );
    *fx.shared.builtin_output.lock().unwrap() = Some(SCREEN_A);

    fx.session.handle(Input::Start).result.unwrap();
    fx.shared.take();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Tall,
    )))
    .map(drop)
    .unwrap();
    // The same layout again sends nothing new while the frames are awaited;
    // the next inventory still contradicts them, so the conciliator sends
    // them again.
    fx.session.handle(Input::Tick).result.unwrap();

    let log = fx.shared.take();
    assert!(
        log.iter().any(|entry| entry == "geometry:1:20,20,480x760"),
        "the built-in output lost its padding: {log:?}"
    );
    assert!(
        log.iter()
            .any(|entry| entry == "geometry:3:1020,20,960x760"),
        "the external output lost its padding: {log:?}"
    );
}

/// A binding that names an undefined modifier group, or a group with a
/// modifier Tessera does not know, is a configuration problem: it says the
/// shortcut configuration is invalid, never that the backend failed.
#[test]
fn an_invalid_shortcut_configuration_is_reported_as_a_configuration_error() {
    let undefined_group = "layouts:\n  - tall\nfocus-main: {mod: mod3, key: a}\n";
    let unknown_modifier =
        "layouts:\n  - tall\nmod1:\n  - hyper\nfocus-main: {mod: mod1, key: a}\n";
    for (yaml, id, modifier) in [
        (
            undefined_group,
            "error-config-shortcut-modifier-group-undefined",
            "mod3",
        ),
        (
            unknown_modifier,
            "error-config-shortcut-modifier-unsupported",
            "hyper",
        ),
    ] {
        let mut fx = fixture(yaml);
        let Ok(Reply::Started {
            shortcuts: Err(error),
        }) = fx.session.handle(Input::Start).result
        else {
            panic!("the start reports the shortcut configuration: {yaml}");
        };
        assert_eq!(error.message_id(), message_ids::CONFIG_SHORTCUT, "{yaml}");
        for locale in tessera_i18n::shipped_locales() {
            let localizer = tessera_i18n::Localizer::with_locale(locale);
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("modifier", modifier);
            let detail = localizer.text_with(id, &args);
            let text = localizer.text(message_ids::CONFIG_SHORTCUT);
            assert_eq!(
                error.render_cause(&localizer),
                Some(detail.clone()),
                "{yaml}"
            );
            assert_eq!(error.render(&localizer), format!("{text}: {detail}"));
        }
    }
}
