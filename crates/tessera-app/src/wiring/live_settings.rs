// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings that parts outside the session keep a copy of, and the one way they get them:
//! the HUD, the notifier, and the scheme and accent listeners of the UI and its plugins.

use std::cell::RefCell;
use std::time::Duration;

use tessera_config::AppConfig;
use tessera_settings::NotificationStyle;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::{Hud, Notifier};

use super::App;

/// One reading of those settings.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct LiveSettings {
    hud_timeout: Duration,
    style: NotificationStyle,
    scheme: SchemeChoice,
    accent: Option<[u8; 3]>,
}

impl LiveSettings {
    pub(super) fn of(config: &AppConfig) -> Self {
        let preferences = config.preferences().unwrap_or_default();
        Self {
            hud_timeout: Duration::from_millis(preferences.hud_duration_ms.into()),
            style: preferences.notification_style,
            scheme: preferences.theme.into(),
            accent: preferences.accent_override(),
        }
    }
}

/// Gives the running parts the settings in force, whichever route changed them: the preferences
/// window calls it after a saved change, and every tick calls it for the changes the session
/// makes itself (a reload, a folder sync, a context profile). Without a change it does nothing.
pub(crate) fn apply_live_settings(
    session: &RefCell<App>,
    hud: &RefCell<Option<Hud>>,
    notifier: &RefCell<Notifier>,
) {
    let now = LiveSettings::of(session.borrow().config());
    // Released before the listeners run: they may read the session.
    let before = std::mem::replace(&mut session.borrow_mut().live_settings, now);
    if now == before {
        return;
    }
    if let Some(hud) = hud.borrow().as_ref() {
        hud.set_timeout(now.hud_timeout);
    }
    notifier.borrow_mut().set_style(now.style);
    if now.scheme != before.scheme {
        publish_scheme(now.scheme);
    }
    if now.accent != before.accent {
        crate::platform::publish_accent(now.accent);
    }
}

/// Puts the colour scheme in force in this binary's in-process listeners and in every UI plugin it loaded.
fn publish_scheme(choice: SchemeChoice) {
    tessera_ui::plugin::notify_scheme(choice);
    #[cfg(all(target_os = "linux", feature = "ui-plugins"))]
    crate::platform::ui_plugin::broadcast_scheme(choice);
}
