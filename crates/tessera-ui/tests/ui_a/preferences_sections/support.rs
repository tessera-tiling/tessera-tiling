// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) fn english() -> Localizer {
    Localizer::with_locale("en")
}

pub(crate) fn portuguese() -> Localizer {
    Localizer::with_locale("pt-BR")
}

pub(crate) fn with_collision(action: ShortcutAction) -> Vec<ShortcutRowDescription> {
    let mut shortcuts = ShortcutsPaneModel::default();
    shortcuts.collisions.push(ShortcutCollisionRow {
        command: action.action_id().into(),
        accelerator: "<Super>j".into(),
        owner: "GNOME Shell".into(),
    });
    let mut rows = describe_shortcuts(&english());
    mark_shortcut_conflicts(&mut rows, &shortcuts);
    rows
}
