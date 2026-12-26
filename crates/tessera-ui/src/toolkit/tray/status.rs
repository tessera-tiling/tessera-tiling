// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// Whether windows are being organized, worded for the status line and the tooltip.
fn state_name(tiling_enabled: bool) -> TextArg {
    TextArg::Text(TextRef::new(if tiling_enabled {
        tessera_i18n::ids::UI_TRAY_STATE_ON
    } else {
        tessera_i18n::ids::UI_TRAY_STATE_OFF
    }))
}

/// The state and the active layout worded by `message_id`.
fn state_text(model: &TrayMenuModel, message: tessera_i18n::Message) -> TextRef {
    TextRef::new(message)
        .arg("state", state_name(model.tiling_enabled))
        .arg("layout", layout_name(model.active_layout))
}

/// The first, inert line of the menu; a missing grant replaces it with its reason.
pub(super) fn status_line(model: &TrayMenuModel) -> TextRef {
    if model.stopped {
        return TextRef::new(tessera_i18n::ids::UI_CONFIG_TRAY_STOPPED);
    }
    if !model.permission_missing
        && let Some(text) = &model.configuration_broken
    {
        return TextRef::verbatim(text);
    }
    if model.waiting_for_answer {
        return TextRef::new(tessera_i18n::ids::UI_WELCOME_WAIT);
    }
    if let Some(status) = &model.integration {
        return TextRef::new(status.reason());
    }
    if model.permission_missing {
        TextRef::new(tessera_i18n::ids::UI_TRAY_STATE_PERMISSION)
    } else {
        state_text(model, tessera_i18n::ids::UI_TRAY_STATE_LINE)
    }
}

/// The text of the tray icon itself, which the menu hangs from.
pub(super) fn tooltip(model: &TrayMenuModel) -> TextRef {
    if model.stopped {
        return TextRef::new(tessera_i18n::ids::UI_CONFIG_TRAY_STOPPED);
    }
    if !model.permission_missing
        && let Some(text) = &model.configuration_broken
    {
        return TextRef::verbatim(text);
    }
    if model.waiting_for_answer {
        return TextRef::new(tessera_i18n::ids::UI_WELCOME_TOOLTIP);
    }
    if model.permission_missing {
        TextRef::new(tessera_i18n::ids::UI_TRAY_TOOLTIP_PERMISSION)
    } else {
        state_text(model, tessera_i18n::ids::UI_TRAY_TOOLTIP)
    }
}
