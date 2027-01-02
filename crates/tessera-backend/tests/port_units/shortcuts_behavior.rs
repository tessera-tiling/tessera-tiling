// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::{BackendError, facets::*};

use std::collections::HashSet;
use std::time::Instant;

fn shortcut_binding(key: &str) -> Vec<KeyBinding> {
    vec![KeyBinding {
        chord: KeyChord {
            key: key.to_owned(),
            modifiers: Modifiers::default(),
        },
        action: ShortcutAction::FocusClockwise,
    }]
}

#[test]
fn shortcut_query_deadline_uses_core_policy() {
    let now = Instant::now();
    assert_eq!(
        shortcut_query_deadline(now),
        now + tessera_backend::timing::SHORTCUT_QUERY_DEADLINE
    );
}

#[test]
fn shortcut_query_drains_only_newest_parked_request() {
    let mut state: ShortcutQueryState<Vec<String>> = ShortcutQueryState::default();
    let first = state.request(shortcut_binding("a")).expect("first query");
    assert!(state.request(shortcut_binding("b")).is_none());
    let newest = shortcut_binding("c");
    assert!(state.request(newest.clone()).is_none());

    let next = state
        .finish(first, Ok(vec!["old".to_owned()]))
        .expect("newest query");
    assert_eq!(next.bindings, newest);
    assert!(!state.has_ready(), "superseded result must be dropped");

    assert!(
        state
            .finish(next.clone(), Ok(vec!["new".to_owned()]))
            .is_none()
    );
    let ready = state.take_ready().expect("latest result");
    assert_eq!(ready.request, next);
    assert_eq!(ready.occupied, Ok(vec!["new".to_owned()]));
}

#[test]
fn canceled_shortcut_query_cannot_publish_stale_completion() {
    let mut state: ShortcutQueryState<Vec<String>> = ShortcutQueryState::default();
    let active = state.request(shortcut_binding("a")).expect("active query");
    assert!(state.request(shortcut_binding("b")).is_none());

    state.cancel();

    assert!(state.finish(active, Ok(vec![])).is_none());
    assert!(!state.has_ready());
    assert_eq!(
        state
            .request(shortcut_binding("c"))
            .map(|request| request.bindings),
        Some(shortcut_binding("c")),
        "cancel clears parked request and releases claim when active request completes"
    );
}

#[test]
fn abandoning_shortcut_query_fails_newest_parked_request() {
    let mut state: ShortcutQueryState<Vec<String>> = ShortcutQueryState::default();
    let active = state.request(shortcut_binding("a")).expect("active query");
    let newest = shortcut_binding("b");
    assert!(state.request(newest.clone()).is_none());
    let error = BackendError::protocol(
        tessera_backend::BackendOperation::GlobalHotkeyRegister,
        "spawn failed",
    );

    state.abandon(active, error.clone());

    let ready = state.take_ready().expect("parked request error");
    assert_eq!(ready.request.bindings, newest);
    assert_eq!(ready.occupied, Err(error));
    assert!(
        state.request(shortcut_binding("c")).is_some(),
        "abandon releases query claim"
    );
}

#[test]
fn lock_mask_verdict_refuses_partial_grab_set() {
    assert_eq!(lock_mask_grab_verdict([true, true]), Ok(()));
    assert_eq!(
        lock_mask_grab_verdict([true, false, true]),
        Err(BindingOwner::Grabbed)
    );
}

#[test]
fn hotkey_registration_verdict_matches_installed_count() {
    let collision = || BindingCollision {
        binding: shortcut_binding("a").remove(0),
        owner: BindingOwner::Grabbed,
    };

    assert!(
        hotkey_registration_outcome(vec![collision()], 0).is_noop(),
        "all collided and nothing installed"
    );
    assert!(
        hotkey_registration_outcome(vec![collision()], 1).is_executed(),
        "at least one binding installed"
    );
    assert!(
        hotkey_registration_outcome(Vec::new(), 0).is_executed(),
        "no collisions means registration executed"
    );
}

#[test]
fn conflict_detection_display_and_default() {
    assert_eq!(ConflictDetection::default(), ConflictDetection::None);
    assert_eq!(ConflictDetection::None.to_string(), "none");
    assert_eq!(
        ConflictDetection::RegistrationOnly.to_string(),
        "registration-only"
    );
    assert_eq!(
        ConflictDetection::Authoritative.to_string(),
        "authoritative"
    );
}

#[test]
fn occupied_collision_without_owner_is_registration_only() {
    let owner = BindingOwner::Occupied { owner: None };
    assert_eq!(
        owner.conflict_detection(),
        ConflictDetection::RegistrationOnly
    );
    let display_str = owner.to_string();
    assert!(display_str.contains("unknown owner"));
    assert_eq!(owner.owner(), None);
}

#[test]
fn occupied_collision_with_owner_is_authoritative() {
    let owner = BindingOwner::occupied_command("xfce4-terminal");
    assert_eq!(owner.conflict_detection(), ConflictDetection::Authoritative);
    let display_str = owner.to_string();
    assert!(display_str.contains("xfce4-terminal"));
    assert_eq!(owner.owner(), Some("xfce4-terminal"));
}

#[test]
fn other_binding_owner_conflict_detection_levels() {
    let duplicate = BindingOwner::Duplicate;
    assert_eq!(
        duplicate.conflict_detection(),
        ConflictDetection::Authoritative
    );

    let grabbed = BindingOwner::Grabbed;
    assert_eq!(
        grabbed.conflict_detection(),
        ConflictDetection::RegistrationOnly
    );

    let unresolved = BindingOwner::Unresolved {
        reason: UnresolvedReason::KeysymUnmapped,
    };
    assert_eq!(unresolved.conflict_detection(), ConflictDetection::None);

    let system = BindingOwner::System;
    assert_eq!(
        system.conflict_detection(),
        ConflictDetection::Authoritative
    );
    assert!(system.to_string().contains("system shortcut"));
}

struct TestKeymap {
    reserved: std::collections::HashMap<(Modifiers, String), BindingOwner>,
}

impl ProtocolKeymap for TestKeymap {
    type Slot = (Modifiers, String);

    fn is_printable_key(&self, key: &str) -> bool {
        key.chars().count() == 1
    }

    fn resolve(&self, chord: &KeyChord) -> Result<Self::Slot, UnresolvedReason> {
        let key = tessera_core::actions::keys::neutral_key(&chord.key);
        if key == "unknown" {
            return Err(UnresolvedReason::KeysymUnmapped);
        }
        Ok((chord.modifiers, key.to_owned()))
    }

    fn reserved_owner(&self, slot: &Self::Slot) -> Option<BindingOwner> {
        self.reserved.get(slot).cloned()
    }
}

#[test]
fn plan_shortcut_registration_guards_printable_keys_dedups_and_cross_checks_inventory() {
    let mut reserved = std::collections::HashMap::new();
    let ctrl_q = (
        Modifiers {
            control: true,
            ..Modifiers::NONE
        },
        "q".to_owned(),
    );
    reserved.insert(ctrl_q, BindingOwner::occupied_command("window-close"));
    let keymap = TestKeymap { reserved };

    let bindings = vec![
        // 0: unmodified printable key -> UnmodifiedTextKey
        KeyBinding {
            chord: KeyChord {
                key: "a".to_owned(),
                modifiers: Modifiers {
                    shift: true,
                    ..Modifiers::NONE
                },
            },
            action: ShortcutAction::FocusClockwise,
        },
        // 1: valid modified printable key -> accepted at index 1
        KeyBinding {
            chord: KeyChord {
                key: "j".to_owned(),
                modifiers: Modifiers {
                    super_key: true,
                    ..Modifiers::NONE
                },
            },
            action: ShortcutAction::FocusCounterClockwise,
        },
        // 2: duplicate of index 1 -> Duplicate at index 2
        KeyBinding {
            chord: KeyChord {
                key: "j".to_owned(),
                modifiers: Modifiers {
                    super_key: true,
                    ..Modifiers::NONE
                },
            },
            action: ShortcutAction::FocusClockwise,
        },
        // 3: DE inventory reserved -> Occupied at index 3
        KeyBinding {
            chord: KeyChord {
                key: "q".to_owned(),
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::NONE
                },
            },
            action: ShortcutAction::ToggleFloat,
        },
        // 4: non-printable key without modifier -> accepted at index 4
        KeyBinding {
            chord: KeyChord {
                key: "F4".to_owned(),
                modifiers: Modifiers::NONE,
            },
            action: ShortcutAction::RelaunchController,
        },
        // 5: unmapped key -> KeysymUnmapped at index 5
        KeyBinding {
            chord: KeyChord {
                key: "unknown".to_owned(),
                modifiers: Modifiers {
                    control: true,
                    ..Modifiers::NONE
                },
            },
            action: ShortcutAction::FocusCounterClockwise,
        },
    ];

    let plan = plan_shortcut_registration(&keymap, &bindings);
    assert_eq!(plan.entries.len(), 2);
    assert_eq!(plan.entries[0].index, 1);
    assert_eq!(plan.entries[0].binding.chord.key, "j");
    assert_eq!(plan.entries[1].index, 4);
    assert_eq!(plan.entries[1].binding.chord.key, "F4");

    assert_eq!(plan.collisions.len(), 4);
    assert_eq!(plan.collisions[0].index, 0);
    assert_eq!(
        plan.collisions[0].collision.owner,
        BindingOwner::Unresolved {
            reason: UnresolvedReason::UnmodifiedTextKey,
        }
    );
    assert_eq!(plan.collisions[1].index, 2);
    assert_eq!(plan.collisions[1].collision.owner, BindingOwner::Duplicate);
    assert_eq!(plan.collisions[2].index, 3);
    assert_eq!(
        plan.collisions[2].collision.owner,
        BindingOwner::occupied_command("window-close")
    );
    assert_eq!(plan.collisions[3].index, 5);
    assert_eq!(
        plan.collisions[3].collision.owner,
        BindingOwner::Unresolved {
            reason: UnresolvedReason::KeysymUnmapped,
        }
    );
}

#[test]
fn hotkey_registrar_installs_collects_collisions_and_unregisters() {
    use tessera_backend_test_support::FakeClock as TestClock;

    struct FakeRegistrar {
        keymap: TestKeymap,
        grabbed_by_others: HashSet<(Modifiers, String)>,
        installed: Vec<(Modifiers, String)>,
        fail_release: bool,
    }

    impl HotkeyRegistrar for FakeRegistrar {
        type Slot = (Modifiers, String);
        type Keymap = TestKeymap;

        fn keymap(&self) -> &Self::Keymap {
            &self.keymap
        }

        fn install_grab(
            &mut self,
            slot: &Self::Slot,
            _binding: &KeyBinding,
        ) -> Result<Option<BindingOwner>, BackendError> {
            if self.grabbed_by_others.contains(slot) {
                Ok(Some(BindingOwner::Grabbed))
            } else {
                self.installed.push(slot.clone());
                Ok(None)
            }
        }

        fn release_all(&mut self) -> Result<bool, BackendError> {
            if self.fail_release {
                return Err(BackendError::protocol(
                    tessera_backend::BackendOperation::GlobalHotkeyUnregister,
                    "release failed",
                ));
            }
            let had = !self.installed.is_empty();
            self.installed.clear();
            Ok(had)
        }
    }

    let clock = TestClock::new();
    let super_mods = Modifiers {
        super_key: true,
        ..Modifiers::NONE
    };
    let mut registrar = FakeRegistrar {
        keymap: TestKeymap {
            reserved: std::collections::HashMap::new(),
        },
        grabbed_by_others: HashSet::from([(super_mods, "k".to_owned())]),
        installed: Vec::new(),
        fail_release: false,
    };

    let bindings = vec![
        KeyBinding {
            chord: KeyChord {
                key: "j".to_owned(),
                modifiers: super_mods,
            },
            action: ShortcutAction::FocusClockwise,
        },
        KeyBinding {
            chord: KeyChord {
                key: "k".to_owned(),
                modifiers: super_mods,
            },
            action: ShortcutAction::FocusCounterClockwise,
        },
    ];

    let reg = register_hotkeys(&mut registrar, &bindings, &clock).expect("register");
    let outcome = reg.observed().expect("applied");
    assert!(outcome.is_executed());
    assert_eq!(outcome.collisions().len(), 1);
    assert_eq!(outcome.collisions()[0].owner, BindingOwner::Grabbed);
    assert_eq!(registrar.installed, [(super_mods, "j".to_owned())]);
    registrar.fail_release = true;
    let failed =
        replace_hotkeys(&mut registrar, &bindings[1..], &clock).expect("replacement verdict");
    assert!(matches!(
        failed,
        tessera_backend::OperationResult::Partial { .. }
    ));
    assert_eq!(registrar.installed, [(super_mods, "j".to_owned())]);
    registrar.fail_release = false;
    let replaced = replace_hotkeys(&mut registrar, &bindings[..1], &clock).expect("replacement");
    assert!(replaced.observed().is_some());
    assert_eq!(registrar.installed, [(super_mods, "j".to_owned())]);

    let unreg = unregister_hotkeys(&mut registrar, &clock).expect("unregister");
    assert_eq!(unreg.observed(), Some(&HotkeyUnregisterOutcome::Executed));
    assert!(registrar.installed.is_empty());

    let noop = unregister_hotkeys(&mut registrar, &clock).expect("unregister noop");
    assert_eq!(noop.observed(), Some(&HotkeyUnregisterOutcome::NoOp));
}

#[test]
fn shared_hotkey_diagnostic_map_and_refusal_cover_taken_duplicate_and_denied() {
    assert_eq!(
        BindingOwner::occupied(None).diagnostic_id(),
        "log-warning-shortcut-collision-occupied"
    );
    assert_eq!(
        BindingOwner::occupied_command("spotlight").diagnostic_id(),
        "log-warning-shortcut-collision-occupied"
    );
    assert_eq!(
        BindingOwner::Duplicate.diagnostic_id(),
        "log-warning-shortcut-collision-duplicate"
    );
    assert_eq!(
        BindingOwner::Grabbed.diagnostic_id(),
        "log-warning-shortcut-collision-grabbed"
    );
    assert_eq!(
        BindingOwner::System.diagnostic_id(),
        "log-warning-shortcut-collision-system"
    );
    assert_eq!(
        BindingOwner::Unresolved {
            reason: UnresolvedReason::KeysymUnmapped,
        }
        .diagnostic_id(),
        "log-warning-shortcut-collision-unresolved"
    );
    assert_eq!(
        UnresolvedReason::KeysymUnmapped.diagnostic_id(),
        "log-warning-shortcut-unresolved-unmapped"
    );
    assert_eq!(
        UnresolvedReason::KeyNotInLayout.diagnostic_id(),
        "log-warning-shortcut-unresolved-absent"
    );
    assert_eq!(
        UnresolvedReason::UnmodifiedTextKey.diagnostic_id(),
        "log-warning-shortcut-unresolved-unmodified"
    );

    assert_eq!(
        BindingOwner::hotkey_refusal(true, "taken").unwrap(),
        Some(BindingOwner::Occupied { owner: None })
    );
    let denied = BindingOwner::hotkey_refusal(false, "access denied").unwrap_err();
    assert!(matches!(
        denied,
        BackendError::Protocol {
            operation: tessera_backend::capabilities::BackendOperation::GlobalHotkeyRegister,
            kind: tessera_backend::FaultKind::Refused,
            ref detail,
        } if detail == "access denied"
    ));
}

#[test]
fn incomplete_hotkey_reply_routes_only_confirmed_ids_and_stays_partial() {
    let bindings = [
        shortcut_binding("a").remove(0),
        shortcut_binding("b").remove(0),
    ];
    let (registered, collisions, complete) =
        account_hotkey_reply(&bindings, 10, [10, 11], &[10], Vec::new(), []);
    assert_eq!(registered, [10]);
    assert!(collisions.is_empty());
    assert!(!complete);
}

#[test]
fn shortcut_release_clears_routes_only_when_the_link_or_grab_is_gone() {
    assert!(HotkeyReleaseEvidence::Released.clears_routes());
    assert!(HotkeyReleaseEvidence::Unsupported.clears_routes());
    assert!(HotkeyReleaseEvidence::LinkLost.clears_routes());
    assert!(!HotkeyReleaseEvidence::Unconfirmed.clears_routes());
}
#[test]
fn repeat_suppression_is_selected_by_backend_and_action() {
    use tessera_backend::{BackendSlug, HotkeyRepeatPolicy, hotkey_repeat_policy};

    let windows = hotkey_repeat_policy(BackendSlug::new("windows")).expect("Windows policy");
    let xfwm4 = hotkey_repeat_policy(BackendSlug::new("xfwm4")).expect("Xfwm4 policy");

    assert_eq!(windows, HotkeyRepeatPolicy::SuppressAll);
    assert!(windows.suppresses(ShortcutAction::FocusClockwise));
    assert!(windows.suppresses(ShortcutAction::ShowShortcuts));
    assert_eq!(xfwm4, HotkeyRepeatPolicy::SuppressShowShortcuts);
    assert!(xfwm4.suppresses(ShortcutAction::ShowShortcuts));
    assert!(!xfwm4.suppresses(ShortcutAction::FocusClockwise));
    assert_eq!(hotkey_repeat_policy(BackendSlug::new("macos")), None);
}

#[test]
fn a_strict_grab_reply_keeps_known_ids_without_confirming_missing_duplicate_or_foreign_ids() {
    use tessera_backend::facets::HotkeyRegisterOutcome;

    for (reported, usable, complete) in [
        (&[11, 10][..], &[11, 10][..], true),
        (&[11][..], &[11][..], false),
        (&[10, 10, 11][..], &[10, 11][..], false),
        (&[20, 10, 11][..], &[10, 11][..], false),
    ] {
        let (got, accounted) = HotkeyRegisterOutcome::account_exact_grabs([10, 11], reported);
        assert_eq!(got, usable);
        assert_eq!(accounted, complete);
    }
}
