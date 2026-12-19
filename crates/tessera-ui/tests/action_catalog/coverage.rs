// SPDX-License-Identifier: GPL-3.0-or-later
//! What the catalog covers: every command id the production renders, every action id
//! with a message of its own and every message id with text in every shipped locale.

use std::collections::HashSet;

use tessera_i18n::{FluentArgs, Localizer, manifest, shipped_locales};
use tessera_ui::{ShortcutAction, ShortcutActionExt, message_ids, scope_output_label};

#[test]
fn every_catalog_ui_command_id_has_a_production_caller() {
    use tessera_ui::preferences::{
        COMMAND_IDS, PARAMETERIZED_COMMAND_IDS, command_entries, command_message_id,
    };

    let catalog_command_ids = tessera_i18n::manifest::catalog_ids_with_prefix("ui-command-");

    assert!(
        !catalog_command_ids.is_empty(),
        "catalog must contain ui-command-* entries"
    );

    // 1. COMMAND_IDS and PARAMETERIZED_COMMAND_IDS are the manifest of the
    //    whole command vocabulary and the preferences window validates them at
    //    construction, so the catalog and the lists cannot drift either way.
    let all_command_set: HashSet<&str> = COMMAND_IDS
        .iter()
        .chain(PARAMETERIZED_COMMAND_IDS)
        .map(|id| id.as_str())
        .collect();
    assert_eq!(
        all_command_set.len(),
        catalog_command_ids.len(),
        "the command ids and the catalog must describe the same command vocabulary"
    );
    for id in &catalog_command_ids {
        assert!(
            all_command_set.contains(id),
            "catalog id {id} is orphan: missing from the command ids"
        );
    }

    // 2. Every non-parameterized id is rendered by the command reference the
    //    shortcuts section appends, through `command_entries`.
    let parameterized: HashSet<&str> = PARAMETERIZED_COMMAND_IDS
        .iter()
        .map(|id| id.as_str())
        .collect();
    let expected: HashSet<&str> = catalog_command_ids
        .iter()
        .copied()
        .filter(|id| !parameterized.contains(id))
        .collect();
    let rendered: HashSet<&str> = COMMAND_IDS.iter().map(|id| id.as_str()).collect();
    assert_eq!(
        rendered, expected,
        "COMMAND_IDS must be exactly the parameters-free command ids"
    );

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let entries = command_entries(&localizer);
        assert_eq!(entries.len(), COMMAND_IDS.len());
        for (entry, id) in entries.iter().zip(COMMAND_IDS) {
            let name = id.as_str();
            assert_eq!(entry.message_id, *id);
            assert_eq!(
                entry.label,
                id.text(&localizer),
                "the reference must show the catalog name of {name}"
            );
            assert_ne!(entry.label, name, "{locale}: missing catalog id {name}");
            assert!(
                !entry.label.contains('{'),
                "{locale}: {name} still has an unresolved placeable"
            );
        }
    }

    // 3. Every ui-command-* resolves through `command_message_id`, which
    //    names the shortcut rows in production.
    for action in ShortcutAction::ALL {
        assert_eq!(
            command_message_id(action.action_id()),
            Some(action.message_id()),
            "command_message_id must name `{}`",
            action.action_id()
        );
    }
    for (action, id) in [
        ("command1", tessera_i18n::ids::UI_COMMAND_CUSTOM),
        ("throw-space-7", tessera_i18n::ids::UI_COMMAND_THROW_SPACE),
        ("focus-screen-3", tessera_i18n::ids::UI_COMMAND_FOCUS_SCREEN),
        ("throw-screen-2", tessera_i18n::ids::UI_COMMAND_THROW_SCREEN),
        (
            "select-grid-layout",
            tessera_i18n::ids::UI_COMMAND_SELECT_LAYOUT,
        ),
        (
            "select-tall-layout",
            tessera_i18n::ids::UI_COMMAND_SELECT_TALL_LAYOUT,
        ),
        (
            "select-wide-layout",
            tessera_i18n::ids::UI_COMMAND_SELECT_WIDE_LAYOUT,
        ),
        (
            "select-maximized-layout",
            tessera_i18n::ids::UI_COMMAND_SELECT_MAXIMIZED_LAYOUT,
        ),
        (
            "select-column-layout",
            tessera_i18n::ids::UI_COMMAND_SELECT_COLUMN_LAYOUT,
        ),
    ] {
        assert_eq!(
            command_message_id(action),
            Some(id),
            "command_message_id({action}) must resolve the `{}` template",
            id.as_str()
        );
    }

    // 4. The manifest that `message_ids()` exports stays a subset of the
    //    command reference.
    let ui_messages: HashSet<&str> = tessera_ui::message_ids().into_iter().collect();
    for id in COMMAND_IDS {
        assert!(
            ui_messages.contains(id.as_str()),
            "command id {} must be in message_ids()",
            id.as_str()
        );
    }
}

#[test]
fn every_listed_core_action_has_a_presentation_message_id() {
    use tessera_core::actions::{MAX_SCREEN_ACTION, MAX_SPACE_ACTION, action_ids};
    use tessera_ui::command_message_id;

    let ids = action_ids();
    for id in &ids {
        let message = command_message_id(id)
            .unwrap_or_else(|| panic!("no message id for `{id}`"))
            .as_str();
        assert!(
            message.starts_with("ui-command-")
                || message.starts_with("ui-label-")
                || message.starts_with("ui-action-"),
            "unexpected message id `{message}` for `{id}`"
        );
        // The resolved message id must exist in the catalog manifest and in every shipped catalog.
        assert!(
            tessera_i18n::manifest::catalog_ids().contains(message),
            "action `{id}` resolves to `{message}`, which is missing from the default catalog manifest"
        );
        for locale in tessera_i18n::shipped_locales() {
            let source = tessera_i18n::manifest::catalog_source(locale)
                .unwrap_or_else(|| panic!("missing catalog source for `{locale}`"));
            let ids = tessera_i18n::manifest::message_ids(source);
            assert!(
                ids.contains(message),
                "locale `{locale}` is missing message `{message}` for action `{id}`"
            );
        }
    }
    assert!(ids.contains(&format!("focus-screen-{MAX_SCREEN_ACTION}")));
    assert!(ids.contains(&format!("throw-space-{MAX_SPACE_ACTION}")));
}

/// Strips the trailing `-<n>` of the numbered families so `focus-screen-3` counts as `focus-screen`.
fn family(id: &str) -> &str {
    match id.rsplit_once('-') {
        Some((head, n)) if n.parse::<u32>().is_ok() => head,
        _ => id,
    }
}

#[test]
fn action_ids_share_a_message_id_only_where_documented() {
    use std::collections::BTreeMap;
    use tessera_core::actions::action_ids;
    use tessera_ui::command_message_id;

    let mut by_message: BTreeMap<&str, std::collections::BTreeSet<String>> = BTreeMap::new();
    for id in action_ids() {
        let message = command_message_id(&id)
            .unwrap_or_else(|| panic!("no message id for `{id}`"))
            .as_str();
        by_message
            .entry(message)
            .or_default()
            .insert(family(&id).to_owned());
    }
    let shared: Vec<String> = by_message
        .iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(message, ids)| format!("{message}: {ids:?}"))
        .collect();
    // Intentional sharing: the four user commands are all "custom command"; swap-screen-<n> reuses
    // the throw-screen label. Any other pair sharing a label would be indistinguishable in Preferences.
    assert_eq!(
        shared,
        [
            r#"ui-command-custom: {"command1", "command2", "command3", "command4"}"#,
            r#"ui-command-throw-screen: {"swap-screen", "throw-screen"}"#,
        ],
        "actions sharing one catalog label"
    );
}

#[test]
fn every_ui_id_is_localized_in_both_locales() {
    // An id whose text takes arguments is an id the catalog gives Fluent variables, read per
    // locale. Its caller (production, or the test that fills it) is what `catalog_usage`
    // demands for every id, and `catalog_interpolation_and_cli_parity` (both in tessera-i18n)
    // renders each of them with arguments. This test only checks that no other id leaves a
    // `{` placeable unfilled.
    let placeable_by_locale: Vec<_> = shipped_locales()
        .into_iter()
        .map(|locale| {
            let source = manifest::catalog_source(locale).expect("locale is shipped");
            (locale, super::common::variables_by_id(source))
        })
        .collect();
    assert!(placeable_by_locale.iter().all(|(_, ids)| !ids.is_empty()));

    let ids = message_ids();
    assert!(!ids.is_empty());

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);

        for &id in &ids {
            assert!(
                id.starts_with("ui-") || id.starts_with("error-ui-"),
                "{id} must use the ui- or error-ui- area"
            );
            let text = localizer.text_with(id, &FluentArgs::new());

            assert_ne!(text, id, "missing id {id} in locale {locale}");
            assert!(
                !text.trim().is_empty(),
                "empty text for id {id} in locale {locale}"
            );
            if text.contains('{') {
                let (_, placeable) = placeable_by_locale
                    .iter()
                    .find(|(found, _)| *found == locale)
                    .expect("every supported locale was read");
                assert!(
                    placeable.contains_key(id),
                    "id {id} in locale {locale} needs formatting arguments"
                );
            }
        }
    }

    // The ids with variables are covered through the helpers that fill them in.
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let label = scope_output_label(&localizer, "HDMI-1");

        assert!(label.contains("HDMI-1"), "{label}");
        assert!(!label.contains('{'), "{label}");
        assert_ne!(label, "ui-action-scope-output-named");
    }
}
