// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::facets::{
    BindingOwner, KeyBinding, KeyChord, Modifiers, ShortcutAction, UnresolvedReason,
};
use tessera_backend_gnome::hotkeys::{
    GnomeHotkeyCollisionDto, GnomeHotkeyRefusal, GnomeHotkeysRegistered, judge_registration,
    keysym_name, plan_registration,
};
use tessera_core::actions::keys;

fn binding(key: &str, shift: bool, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: KeyChord {
            key: key.to_owned(),
            modifiers: Modifiers {
                alt: true,
                shift,
                ..Modifiers::NONE
            },
        },
        action,
    }
}

fn bindings() -> Vec<KeyBinding> {
    vec![
        binding("space", true, ShortcutAction::CycleLayoutForward),
        binding("nonsense-key", false, ShortcutAction::FocusClockwise),
        binding("space", true, ShortcutAction::ToggleFloat),
        binding("j", false, ShortcutAction::FocusMain),
    ]
}

#[test]
fn the_plan_sends_what_resolves_under_the_position_of_its_binding() {
    let plan = plan_registration(&bindings(), 0);
    let sent: Vec<(u32, &str)> = plan
        .entries
        .iter()
        .map(|entry| (entry.id, entry.accelerator.as_str()))
        .collect();
    assert_eq!(sent, vec![(0, "<Alt><Shift>space"), (3, "<Alt>j")]);
}

#[test]
fn an_unresolvable_key_and_a_repeated_chord_are_collisions_before_anything_is_sent() {
    let plan = plan_registration(&bindings(), 0);
    let owners: Vec<(u32, &BindingOwner)> = plan
        .refused
        .iter()
        .map(|(id, collision)| (*id, &collision.owner))
        .collect();
    assert_eq!(
        owners,
        vec![
            (
                1,
                &BindingOwner::Unresolved {
                    reason: UnresolvedReason::KeysymUnmapped
                }
            ),
            (2, &BindingOwner::Duplicate),
        ]
    );
}

fn bare(key: &str, shift: bool) -> KeyBinding {
    KeyBinding {
        chord: KeyChord {
            key: key.to_owned(),
            modifiers: Modifiers {
                shift,
                ..Modifiers::NONE
            },
        },
        action: ShortcutAction::FocusMain,
    }
}

#[test]
fn a_text_key_without_control_alt_or_super_is_refused_and_a_function_key_is_sent() {
    let all = vec![
        bare("a", false),
        bare("a", true),
        bare("space", false),
        bare("comma", true),
        bare("f12", false),
        bare("escape", false),
    ];
    let plan = plan_registration(&all, 0);
    let sent: Vec<&str> = plan
        .entries
        .iter()
        .map(|entry| entry.accelerator.as_str())
        .collect();
    assert_eq!(sent, vec!["F12", "Escape"]);
    let refused: Vec<(u32, &BindingOwner)> = plan
        .refused
        .iter()
        .map(|(id, collision)| (*id, &collision.owner))
        .collect();
    let owner = BindingOwner::Unresolved {
        reason: UnresolvedReason::UnmodifiedTextKey,
    };
    assert_eq!(
        refused,
        vec![(0, &owner), (1, &owner), (2, &owner), (3, &owner)],
        "reported per binding, never dropped"
    );
}

#[test]
fn binding_ids_do_not_collapse_after_u16_range() {
    let bindings = vec![bare("a", false); usize::from(u16::MAX) + 2];
    let plan = plan_registration(&bindings, 0);

    assert_eq!(plan.refused[usize::from(u16::MAX)].0, u32::from(u16::MAX));
    assert_eq!(
        plan.refused[usize::from(u16::MAX) + 1].0,
        u32::from(u16::MAX) + 1
    );
}

fn answer(registered: &[u32], collisions: Vec<GnomeHotkeyCollisionDto>) -> GnomeHotkeysRegistered {
    GnomeHotkeysRegistered {
        epoch: 1,
        operation_id: 1,
        registered: registered.to_vec(),
        collisions,
    }
}

#[test]
fn a_fully_answered_registration_routes_each_grab_to_its_action_and_names_every_collision() {
    let all = bindings();
    let plan = plan_registration(&all, 0);
    let judged = judge_registration(
        &all,
        &plan,
        &answer(
            &[3],
            vec![GnomeHotkeyCollisionDto {
                id: 0,
                reason: GnomeHotkeyRefusal::Occupied,
                owner: Some("org.gnome.desktop.wm.keybindings switch-input-source".to_owned()),
            }],
        ),
    );
    assert!(judged.complete);
    assert_eq!(judged.registered, vec![3]);
    let owners: Vec<(&u32, &BindingOwner)> = judged
        .collisions
        .iter()
        .map(|(id, c)| (id, &c.owner))
        .collect();
    assert_eq!(owners.len(), 3, "unresolved, occupied and duplicate");
    assert_eq!(
        owners[0],
        (
            &0,
            &BindingOwner::occupied_command("org.gnome.desktop.wm.keybindings switch-input-source")
        )
    );
}

#[test]
fn a_refusal_without_a_known_owner_is_a_grab_held_elsewhere() {
    let all = bindings();
    let plan = plan_registration(&all, 0);
    let judged = judge_registration(
        &all,
        &plan,
        &answer(
            &[0],
            vec![GnomeHotkeyCollisionDto {
                id: 3,
                reason: GnomeHotkeyRefusal::Grabbed,
                owner: None,
            }],
        ),
    );
    let refused = judged.collisions.iter().find(|(id, _)| *id == 3).unwrap();
    assert_eq!(refused.1.owner, BindingOwner::Grabbed);
}

#[test]
fn a_chord_the_extension_neither_grabbed_nor_refused_is_not_a_complete_answer() {
    let all = bindings();
    let plan = plan_registration(&all, 0);
    let judged = judge_registration(&all, &plan, &answer(&[0], Vec::new()));
    assert!(!judged.complete, "chord 3 was sent and never answered");
    let judged = judge_registration(&all, &plan, &answer(&[0, 3, 9], Vec::new()));
    assert!(!judged.complete, "id 9 was never sent");
    assert!(!judged.registered.contains(&9));
    let judged = judge_registration(
        &all,
        &plan,
        &answer(
            &[0, 3],
            vec![GnomeHotkeyCollisionDto {
                id: 3,
                reason: GnomeHotkeyRefusal::Grabbed,
                owner: None,
            }],
        ),
    );
    assert!(!judged.complete, "id 3 is both grabbed and refused");
}

/// A key the preferences accept must have a keysym, so a key added to the core table fails
/// this test until the table above maps it.
#[test]
fn every_key_the_config_accepts_has_a_keysym() {
    let keys = keys::named_key_spellings()
        .map(str::to_owned)
        .chain((1..=keys::MAX_FUNCTION_KEY).map(|n| format!("F{n}")));
    for key in keys {
        let canonical = keys::accelerator_key(&key).unwrap();
        assert!(keysym_name(&canonical).is_some(), "{canonical}");
    }
}
