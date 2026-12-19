// SPDX-License-Identifier: GPL-3.0-or-later
//! The reasons a row is unavailable, and the shortcut collisions the model names.

use super::*;

/// The line the Shortcuts tab shows for a collision, worded for the reader
/// (the row beside it already shows the combination, so it is not repeated).
/// The `log-*` wording of [`crate::runtime::hud_controller::render_shortcut_collision`]
/// is for the log only.
pub fn shortcut_collision_text(
    localizer: &Localizer,
    collision: &tessera_backend::BindingCollision,
) -> String {
    use tessera_backend::{BindingOwner, UnresolvedReason};

    match &collision.owner {
        BindingOwner::Occupied { owner } => match owner
            .as_deref()
            .and_then(|owner| holder_name(localizer, owner))
        {
            Some(owner) => localizer.text_with(
                "ui-shortcut-collision-occupied",
                &tessera_i18n::FluentArgs::from_iter([("owner", owner.as_str())]),
            ),
            None => localizer.text("ui-shortcut-collision-occupied-unknown"),
        },
        BindingOwner::Duplicate => localizer.text("ui-shortcut-collision-duplicate"),
        BindingOwner::Grabbed => localizer.text("ui-shortcut-collision-grabbed"),
        BindingOwner::System => localizer.text("ui-shortcuts-conflict-system-uses"),
        BindingOwner::Unresolved { reason } => localizer.text(match reason {
            UnresolvedReason::KeysymUnmapped => "ui-shortcut-collision-unmapped",
            UnresolvedReason::KeyNotInLayout => "ui-shortcut-collision-absent",
            UnresolvedReason::UnmodifiedTextKey => "ui-shortcut-collision-unmodified",
        }),
    }
}

/// How the reader names the holder the backend reported: a Tessera command by its row title,
/// an application by its name; a raw action id of the desktop (`move_window_left_key`) says
/// nothing to the reader, so it has no name.
fn holder_name(localizer: &Localizer, owner: &str) -> Option<String> {
    if tessera_ui::preferences::command_message_id(owner).is_some() {
        return Some(tessera_ui::preferences::command_label(owner, localizer));
    }
    // A settings holder is `schema key`: a dotted lowercase schema, then the key.
    let is_schema_key = owner.split_whitespace().next().is_some_and(|schema| {
        schema.matches('.').count() >= 2
            && schema
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-'))
    });
    let raw_id = is_schema_key || owner.contains('_') && !owner.contains(char::is_whitespace);
    (!owner.trim().is_empty() && !raw_id).then(|| owner.to_owned())
}

/// Who holds the chord of a collision, by name: `None` when the session simply cannot
/// register it (an unresolved key, a system refusal), so nobody holds it.
pub fn shortcut_collision_holder(
    localizer: &Localizer,
    collision: &tessera_backend::BindingCollision,
) -> Option<String> {
    use tessera_backend::BindingOwner;

    match &collision.owner {
        BindingOwner::Occupied { owner } => Some(
            owner
                .as_deref()
                .and_then(|owner| holder_name(localizer, owner))
                .unwrap_or_else(|| localizer.text("ui-shortcut-holder-other-app")),
        ),
        BindingOwner::Grabbed => Some(localizer.text("ui-shortcut-holder-other-app")),
        BindingOwner::Duplicate => Some(localizer.text("ui-shortcut-holder-tessera")),
        BindingOwner::System | BindingOwner::Unresolved { .. } => None,
    }
}
