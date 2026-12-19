// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_app::wiring::{
    App, Input, preferences_model, shortcut_collision_holder, shortcut_collision_text,
};
use tessera_app_test_support::harness::session::{scripted_session, session_with_config};
use tessera_app_test_support::{IsolatedFactory, NO_WORKSPACE_MOVE_FACTORY, Script};
use tessera_backend::{
    BindingCollision, BindingOwner, KeyBinding, KeyChord, Modifiers, ShortcutAction,
};
use tessera_i18n::Localizer;

/// A session started on a backend of its own that reports `collisions` for its shortcut
/// registration on the next poll (a registration the desktop confirms asynchronously).
macro_rules! started {
    ($collisions:expr) => {{
        static SCRIPT: Script = Script::new();
        static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));
        *SCRIPT.shortcut_pending.lock().unwrap() = Some($collisions);
        start(&FACTORY)
    }};
}

fn start(factory: &'static IsolatedFactory) -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let mut session = scripted_session(path, factory);
    session.handle(Input::Start).result.unwrap();
    (dir, session)
}

/// The poll that confirms the pending registration.
fn confirm(session: &mut App) {
    session.handle(Input::Tick).result.unwrap();
}

/// The collisions the session kept from its last registration reach the
/// model, each on the command its binding was for (a main one or any
/// other) and worded by the HUD's own text, without asking the display
/// server again.
#[test]
fn the_model_carries_the_collisions_the_registration_reported() {
    let collision = |command: &str| BindingCollision {
        binding: KeyBinding {
            chord: KeyChord {
                key: "Return".to_owned(),
                modifiers: Modifiers::NONE,
            },
            action: ShortcutAction::from_key(command).expect("an action"),
        },
        owner: BindingOwner::Occupied {
            owner: Some("xfce4-terminal".to_owned()),
        },
    };
    let (_dir, mut session) = started!(vec![collision("focus-main"), collision("focus-cw")]);
    assert!(
        preferences_model(&session).shortcuts.collisions.is_empty(),
        "the registration is not confirmed yet"
    );
    confirm(&mut session);

    let model = preferences_model(&session);
    let commands: Vec<&str> = model
        .shortcuts
        .collisions
        .iter()
        .map(|row| row.command.as_str())
        .collect();
    assert_eq!(commands, ["focus-main", "focus-cw"]);
    for row in &model.shortcuts.collisions {
        assert!(row.owner.contains("xfce4-terminal"), "{}", row.owner);
        assert_eq!(
            model.shortcuts.command_accelerators.get(&row.command),
            Some(&row.accelerator)
        );
    }
}

/// Only a chord another owner holds is a conflict with a holder's name; a key the
/// session cannot register has no holder.
#[test]
fn only_a_held_chord_names_a_holder() {
    use tessera_backend::UnresolvedReason;
    let collision = |command: &str, owner| BindingCollision {
        binding: KeyBinding {
            chord: KeyChord {
                key: "Return".to_owned(),
                modifiers: Modifiers::NONE,
            },
            action: ShortcutAction::from_key(command).expect("an action"),
        },
        owner,
    };
    let (_dir, mut session) = started!(vec![
        collision(
            "focus-main",
            BindingOwner::Occupied {
                owner: Some("xfce4-terminal".to_owned()),
            },
        ),
        collision(
            "focus-cw",
            BindingOwner::Unresolved {
                reason: UnresolvedReason::KeysymUnmapped,
            },
        ),
        collision("focus-ccw", BindingOwner::System),
    ]);
    confirm(&mut session);
    let holders = preferences_model(&session).shortcuts.collision_holders;
    assert_eq!(holders["focus-main"].as_deref(), Some("xfce4-terminal"));
    assert_eq!(holders["focus-cw"], None);
    assert_eq!(holders["focus-ccw"], None);
}

/// A backend that cannot throw a window to a workspace leaves the throw rows off the
/// Shortcuts page (no row, no note); one that can lists them.
#[test]
fn the_throw_rows_are_listed_only_when_the_backend_can_throw() {
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let throw_rows = |model: &tessera_ui::PreferencesModel| -> Vec<String> {
        tessera_ui::preferences::sections::describe_command_shortcuts(&localizer, model)
            .into_iter()
            .map(|row| row.command)
            .filter(|command| command.starts_with("throw-space"))
            .collect()
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let session = scripted_session(path, &NO_WORKSPACE_MOVE_FACTORY);
    let model = preferences_model(&session);
    assert!(throw_rows(&model).is_empty(), "{:?}", throw_rows(&model));
    assert!(
        model
            .shortcuts
            .collisions
            .iter()
            .all(|row| !row.command.starts_with("throw-space")),
        "{:?}",
        model.shortcuts.collisions
    );

    let (_dir, session) = session_with_config("");
    let listed = throw_rows(&preferences_model(&session));
    assert!(
        listed.iter().any(|id| id == "throw-space-left"),
        "{listed:?}"
    );
}

/// With the workspace move the throw rows are editable: a new combination is stored.
#[test]
fn supported_throw_rows_can_be_edited() {
    let (_dir, mut session) = session_with_config("");
    session
        .handle(Input::Preferences(
            tessera_ui::PreferencesChange::SetCommandShortcut {
                command: "throw-space-1".to_owned(),
                accelerator: "<Control><Alt>F9".to_owned(),
            },
        ))
        .result
        .unwrap();
    let accelerator = &preferences_model(&session).shortcuts.command_accelerators["throw-space-1"];
    assert!(accelerator.contains("F9"), "{accelerator}");
}

/// The tab words a collision for the reader: no `log-*` prefix, no chord
/// in the neutral config spelling, no keysym jargon, and an owner nobody
/// could name does not leave a dangling "bound to".
#[test]
fn the_tab_words_collisions_for_the_reader_not_the_log() {
    use tessera_backend::UnresolvedReason;

    let collision = |owner| BindingCollision {
        binding: KeyBinding {
            chord: KeyChord {
                key: "Return".to_owned(),
                modifiers: Modifiers::NONE,
            },
            action: ShortcutAction::from_key("focus-main").expect("focus-main is an action"),
        },
        owner,
    };
    let known = collision(BindingOwner::Occupied {
        owner: Some("xfce4-terminal".to_owned()),
    });
    let unknown = collision(BindingOwner::Occupied { owner: None });
    let grabbed = collision(BindingOwner::Grabbed);
    let duplicate = collision(BindingOwner::Duplicate);
    let unmapped = collision(BindingOwner::Unresolved {
        reason: UnresolvedReason::KeysymUnmapped,
    });
    let absent = collision(BindingOwner::Unresolved {
        reason: UnresolvedReason::KeyNotInLayout,
    });
    let unmodified = collision(BindingOwner::Unresolved {
        reason: UnresolvedReason::UnmodifiedTextKey,
    });

    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let lines = [
            &known,
            &unknown,
            &grabbed,
            &duplicate,
            &unmapped,
            &absent,
            &unmodified,
        ]
        .map(|collision| shortcut_collision_text(&localizer, collision));
        for line in &lines {
            assert!(!line.trim().is_empty(), "{locale}");
            assert!(!line.starts_with("ui-"), "{locale}: missing id in {line:?}");
            assert!(
                !line.contains("Return"),
                "{locale}: neutral chord in {line:?}"
            );
            assert!(!line.contains("keysym"), "{locale}: jargon in {line:?}");
        }
        assert!(
            lines[0].contains("xfce4-terminal"),
            "{locale}: {}",
            lines[0]
        );
        for (index, line) in lines.iter().enumerate() {
            assert_eq!(
                lines.iter().filter(|other| *other == line).count(),
                1,
                "{locale}: line {index} is told apart from the others"
            );
        }
    }

    let en = Localizer::with_locale("en");
    assert_eq!(
        shortcut_collision_text(&en, &unknown),
        en.text("ui-shortcut-collision-occupied-unknown")
    );
    assert_eq!(
        shortcut_collision_text(&en, &duplicate),
        en.text("ui-shortcut-collision-duplicate")
    );
}

/// A holder the desktop reports by its raw action id (`move_window_left_key`) is not
/// named to the reader; an application keeps its name.
#[test]
fn a_conflict_never_names_the_holder_by_a_raw_action_id() {
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let collision = |owner: &str| BindingCollision {
        binding: KeyBinding {
            chord: KeyChord {
                key: "Left".to_owned(),
                modifiers: Modifiers::NONE,
            },
            action: ShortcutAction::from_key("focus-main").expect("focus-main is an action"),
        },
        owner: BindingOwner::Occupied {
            owner: Some(owner.to_owned()),
        },
    };
    let raw = collision("move_window_left_key");
    let text = shortcut_collision_text(&localizer, &raw);
    assert!(!text.contains("move_window_left_key"), "{text}");
    assert_eq!(
        text,
        localizer.text("ui-shortcut-collision-occupied-unknown")
    );
    let holder = shortcut_collision_holder(&localizer, &raw).unwrap();
    assert!(!holder.contains('_'), "{holder}");
    assert!(
        shortcut_collision_text(&localizer, &collision("xfce4-terminal"))
            .contains("xfce4-terminal")
    );
}

/// GNOME reports the holder of a chord as `schema key` (a settings path), not a name.
#[test]
fn a_schema_key_holder_reads_as_another_application() {
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let collision = BindingCollision {
        binding: KeyBinding {
            chord: KeyChord {
                key: "Left".to_owned(),
                modifiers: Modifiers::NONE,
            },
            action: ShortcutAction::from_key("focus-main").expect("focus-main is an action"),
        },
        owner: BindingOwner::Occupied {
            owner: Some("org.gnome.desktop.wm.keybindings move-to-workspace-left".to_owned()),
        },
    };
    let text = shortcut_collision_text(&localizer, &collision);
    assert_eq!(
        text,
        localizer.text("ui-shortcut-collision-occupied-unknown")
    );
    assert!(
        !text.contains("gnome") && !text.contains("workspace"),
        "{text}"
    );
    let holder = shortcut_collision_holder(&localizer, &collision).unwrap();
    assert!(!holder.contains("gnome"), "{holder}");
}
