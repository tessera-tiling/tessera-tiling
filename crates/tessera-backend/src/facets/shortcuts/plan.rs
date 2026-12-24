// SPDX-License-Identifier: GPL-3.0-or-later
//! Grab and registration planning: which bindings a backend registers and which collide.

use std::collections::HashSet;
use std::hash::Hash;

use super::{BindingCollision, BindingOwner, KeyBinding, KeyChord, ShortcutForm, UnresolvedReason};

/// A binding the planner accepted, with the platform slot it resolved to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedGrab<'a, S> {
    pub slot: S,
    pub binding: &'a KeyBinding,
}

/// The bindings an adapter may install and the ones it must refuse.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GrabPlan<'a, S> {
    pub grabs: Vec<PlannedGrab<'a, S>>,
    pub collisions: Vec<BindingCollision>,
}

/// Judges `bindings` in order. `resolve` maps a binding to the slot the platform compares (a
/// keycode and modifier mask, a virtual key); its refusal is an unresolved collision.
/// `reserved` names the owner of a slot the platform already holds. A slot a second binding
/// resolves to is a duplicate, whatever the chord spelling.
///
/// A binding that passes is handed to `install`, which takes the grab and answers the owner
/// that refused it, if any; a refusal is a collision at the binding's own position. Its error
/// ends the plan. A pure caller installs nothing: `|_, _| Ok::<_, Infallible>(None)`.
pub fn plan_grabs<'a, S: Clone + Eq + Hash, E>(
    bindings: &'a [KeyBinding],
    mut resolve: impl FnMut(&KeyBinding) -> Result<S, UnresolvedReason>,
    reserved: impl Fn(&S) -> Option<BindingOwner>,
    mut install: impl FnMut(&S, &KeyBinding) -> Result<Option<BindingOwner>, E>,
) -> Result<GrabPlan<'a, S>, E> {
    let mut plan = GrabPlan {
        grabs: Vec::new(),
        collisions: Vec::new(),
    };
    let mut seen = HashSet::new();
    for binding in bindings {
        let refused = match resolve(binding) {
            Err(reason) => Some(BindingOwner::Unresolved { reason }),
            Ok(slot) => match reserved(&slot) {
                Some(owner) => Some(owner),
                None if !seen.insert(slot.clone()) => Some(BindingOwner::Duplicate),
                None => {
                    let owner = install(&slot, binding)?;
                    if owner.is_none() {
                        plan.grabs.push(PlannedGrab { slot, binding });
                    }
                    owner
                }
            },
        };
        if let Some(owner) = refused {
            plan.collisions.push(BindingCollision {
                binding: binding.clone(),
                owner,
            });
        }
    }
    Ok(plan)
}

/// Protocol-level keymap contract used by [`plan_shortcut_registration`].
pub trait ProtocolKeymap {
    /// Platform slot (for example keysym + modifier mask, or normalized accelerator string)
    /// used to detect duplicates and reserved system shortcuts.
    type Slot: Clone + Eq + Hash;

    /// What the platform compares when keys are pressed.
    fn form(&self) -> ShortcutForm<'_> {
        ShortcutForm::Key
    }

    /// Whether `key` is a printable/text-producing key that requires Control, Alt, or Super.
    fn is_printable_key(&self, key: &str) -> bool;

    /// Resolves `chord` into its protocol slot, or explains why it cannot be mapped.
    fn resolve(&self, chord: &KeyChord) -> Result<Self::Slot, UnresolvedReason>;

    /// Cross-checks `slot` against the desktop environment's reserved or occupied shortcut
    /// inventory.
    fn reserved_owner(&self, _slot: &Self::Slot) -> Option<BindingOwner> {
        None
    }
}

/// A binding accepted by [`plan_shortcut_registration`] along with its original position.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedEntry<S> {
    pub index: usize,
    pub slot: S,
    pub binding: KeyBinding,
}

/// A collision recorded by [`plan_shortcut_registration`] with its original position in the
/// input slice.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexedCollision {
    pub index: usize,
    pub collision: BindingCollision,
}

/// Pure registration plan produced by [`plan_shortcut_registration`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedRegistration<S> {
    pub entries: Vec<PlannedEntry<S>>,
    pub collisions: Vec<IndexedCollision>,
}

impl<S> PlannedRegistration<S> {
    /// Extracts the [`BindingCollision`] values in their original order.
    #[must_use]
    pub fn into_collisions(self) -> Vec<BindingCollision> {
        self.collisions
            .into_iter()
            .map(|entry| entry.collision)
            .collect()
    }
}

/// Plans shortcut registrations purely against `keymap`:
///
/// 1. Refuses unmodified printable/text keys with [`UnresolvedReason::UnmodifiedTextKey`].
/// 2. Resolves each chord, in the form of [`ProtocolKeymap::form`], via
///    [`ProtocolKeymap::resolve`].
/// 3. Cross-checks against the DE/system inventory via [`ProtocolKeymap::reserved_owner`].
/// 4. Deduplicates resolved slots in input order, preserving the original index of every
///    accepted entry and every [`BindingCollision`].
#[must_use]
pub fn plan_shortcut_registration<K: ProtocolKeymap>(
    keymap: &K,
    bindings: &[KeyBinding],
) -> PlannedRegistration<K::Slot> {
    let mut entries = Vec::new();
    let mut collisions = Vec::new();
    let mut seen = HashSet::new();

    for (index, binding) in bindings.iter().enumerate() {
        let refused = if keymap.is_printable_key(&binding.chord.key)
            && !binding.chord.modifiers.guards_text_key()
        {
            Some(BindingOwner::Unresolved {
                reason: UnresolvedReason::UnmodifiedTextKey,
            })
        } else {
            match keymap.resolve(&keymap.form().chord(&binding.chord)) {
                Err(reason) => Some(BindingOwner::Unresolved { reason }),
                Ok(slot) => {
                    if let Some(owner) = keymap.reserved_owner(&slot) {
                        Some(owner)
                    } else if !seen.insert(slot.clone()) {
                        Some(BindingOwner::Duplicate)
                    } else {
                        entries.push(PlannedEntry {
                            index,
                            slot,
                            binding: binding.clone(),
                        });
                        None
                    }
                }
            }
        };

        if let Some(owner) = refused {
            collisions.push(IndexedCollision {
                index,
                collision: BindingCollision {
                    binding: binding.clone(),
                    owner,
                },
            });
        }
    }

    PlannedRegistration {
        entries,
        collisions,
    }
}
