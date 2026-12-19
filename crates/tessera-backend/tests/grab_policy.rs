// SPDX-License-Identifier: GPL-3.0-or-later
//! The grab policy judges unresolved, reserved, duplicate and refused chords with no OS.

use std::convert::Infallible;

use tessera_backend::facets::{
    BindingOwner, GrabPlan, KeyBinding, KeyChord, Modifiers, PlannedGrab, ShortcutAction,
    UnresolvedReason, plan_grabs,
};

fn binding(key: &str, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: KeyChord {
            key: key.to_owned(),
            modifiers: Modifiers {
                control: true,
                ..Modifiers::NONE
            },
        },
        action,
    }
}

fn slot(binding: &KeyBinding) -> Result<String, UnresolvedReason> {
    match binding.chord.key.as_str() {
        "nowhere" => Err(UnresolvedReason::KeyNotInLayout),
        "first-spelling" | "alias-spelling" => Ok("same-key".to_owned()),
        key => Ok(key.to_owned()),
    }
}

fn pure_plan<'a>(
    bindings: &'a [KeyBinding],
    reserved: impl Fn(&String) -> Option<BindingOwner>,
) -> GrabPlan<'a, String> {
    let Ok(plan) = plan_grabs(bindings, slot, reserved, |_, _| Ok::<_, Infallible>(None));
    plan
}

fn owners(plan: &GrabPlan<'_, String>) -> Vec<BindingOwner> {
    plan.collisions
        .iter()
        .map(|collision| collision.owner.clone())
        .collect()
}

fn planned(grabs: &[PlannedGrab<'_, String>]) -> Vec<(String, ShortcutAction)> {
    grabs
        .iter()
        .map(|grab| (grab.slot.clone(), grab.binding.action))
        .collect()
}

#[test]
fn distinct_chords_are_all_planned_in_order() {
    let bindings = [
        binding("a", ShortcutAction::SwapMain),
        binding("b", ShortcutAction::ShrinkMain),
    ];

    let plan = pure_plan(&bindings, |_| None);

    assert!(plan.collisions.is_empty());
    assert_eq!(
        planned(&plan.grabs),
        [
            ("a".to_owned(), ShortcutAction::SwapMain),
            ("b".to_owned(), ShortcutAction::ShrinkMain)
        ]
    );
}

#[test]
fn the_second_binding_of_one_slot_is_a_duplicate_whatever_its_spelling() {
    let bindings = [
        binding("first-spelling", ShortcutAction::SwapMain),
        binding("alias-spelling", ShortcutAction::ShrinkMain),
    ];

    let plan = pure_plan(&bindings, |_| None);
    assert_eq!(
        planned(&plan.grabs),
        [("same-key".to_owned(), ShortcutAction::SwapMain)]
    );
    assert_eq!(plan.collisions.len(), 1);
    assert_eq!(plan.collisions[0].binding, bindings[1]);
    assert_eq!(owners(&plan), [BindingOwner::Duplicate]);
}

#[test]
fn a_reserved_slot_is_refused_with_its_owner_and_never_claims_the_slot() {
    let bindings = [
        binding("a", ShortcutAction::SwapMain),
        binding("a", ShortcutAction::ShrinkMain),
    ];

    let plan = pure_plan(&bindings, |slot| {
        (slot == "a").then_some(BindingOwner::System)
    });

    assert!(plan.grabs.is_empty());
    assert_eq!(owners(&plan), [BindingOwner::System, BindingOwner::System]);
}

#[test]
fn an_unresolved_chord_is_reported_and_does_not_hide_a_later_one() {
    let bindings = [
        binding("nowhere", ShortcutAction::SwapMain),
        binding("nowhere", ShortcutAction::ShrinkMain),
        binding("b", ShortcutAction::ShrinkMain),
    ];

    let plan = pure_plan(&bindings, |_| None);

    let unresolved = BindingOwner::Unresolved {
        reason: UnresolvedReason::KeyNotInLayout,
    };
    assert_eq!(owners(&plan), [unresolved.clone(), unresolved]);
    assert_eq!(
        planned(&plan.grabs),
        [("b".to_owned(), ShortcutAction::ShrinkMain)]
    );
}

#[test]
fn a_chord_the_platform_refuses_is_a_collision_at_its_own_position() {
    let bindings = [
        binding("a", ShortcutAction::SwapMain),
        binding("nowhere", ShortcutAction::ShrinkMain),
        binding("b", ShortcutAction::ShrinkMain),
        binding("a", ShortcutAction::ExpandMain),
    ];
    let mut installed = Vec::new();

    let Ok(plan) = plan_grabs(
        &bindings,
        slot,
        |_| None,
        |slot, _| {
            installed.push(slot.clone());
            Ok::<_, Infallible>((slot == "a").then_some(BindingOwner::occupied(None)))
        },
    );

    assert_eq!(installed, ["a", "b"]);
    assert_eq!(
        planned(&plan.grabs),
        [("b".to_owned(), ShortcutAction::ShrinkMain)]
    );
    assert_eq!(
        plan.collisions
            .iter()
            .map(|collision| (collision.binding.action, collision.owner.clone()))
            .collect::<Vec<_>>(),
        [
            (ShortcutAction::SwapMain, BindingOwner::occupied(None)),
            (
                ShortcutAction::ShrinkMain,
                BindingOwner::Unresolved {
                    reason: UnresolvedReason::KeyNotInLayout
                }
            ),
            (ShortcutAction::ExpandMain, BindingOwner::Duplicate),
        ]
    );
}

#[test]
fn an_install_error_ends_the_plan() {
    let bindings = [
        binding("a", ShortcutAction::SwapMain),
        binding("b", ShortcutAction::ShrinkMain),
    ];
    let mut calls = 0;

    let result = plan_grabs(
        &bindings,
        slot,
        |_| None,
        |_, _| {
            calls += 1;
            Err::<Option<BindingOwner>, _>("refused")
        },
    );

    assert_eq!(result.err(), Some("refused"));
    assert_eq!(calls, 1);
}
