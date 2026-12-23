// SPDX-License-Identifier: GPL-3.0-or-later
//! Each slot belongs to the registration that supplied it.
use super::{
    App, AppError,
    shortcuts::{change_and_register, primary_modifier, shortcut_change_error},
};
use tessera_backend::{KeyBinding, KeyChord, Modifiers, ShortcutAction};
use tessera_core::{
    actions::chord::{ModifierGroup, parse_shortcut_accelerator},
    saved_session::SessionName,
};

impl App {
    pub(super) fn add_session_keys(&self, bindings: &mut Vec<KeyBinding>) -> Vec<String> {
        let mut names = Vec::new();
        if self
            .require(crate::extensions::Feature::WINDOW_SESSIONS)
            .is_err()
        {
            return names;
        }
        let Ok(dir) = self.sessions_dir() else {
            return names;
        };
        for (name, keys) in self.store.config.session_shortcuts() {
            let Ok(session) = SessionName::new(&name) else {
                continue;
            };
            if tessera_config::read_session(dir, &session).is_err() {
                continue;
            }
            let Ok((key, groups)) =
                parse_shortcut_accelerator(&keys, primary_modifier(self.platform))
            else {
                continue;
            };
            let has = |group| {
                groups
                    .iter()
                    .any(|s| s.parse::<ModifierGroup>() == Ok(group))
            };
            let modifiers = Modifiers {
                control: has(ModifierGroup::Control),
                alt: has(ModifierGroup::Alt),
                shift: has(ModifierGroup::Shift),
                super_key: has(ModifierGroup::Super),
            };
            if !(modifiers.control || modifiers.alt || modifiers.super_key) {
                continue;
            }
            let chord = KeyChord { key, modifiers };
            if bindings.iter().any(|b| b.chord == chord) {
                continue;
            }
            let Ok(slot) = u8::try_from(names.len()) else {
                break;
            };
            names.push(name);
            bindings.push(KeyBinding {
                chord,
                action: ShortcutAction::OpenSession(slot),
            });
        }
        names
    }

    pub(super) fn refused_sessions(&self) -> Vec<String> {
        self.shortcuts
            .registration
            .iter()
            .flatten()
            .filter_map(|c| {
                let ShortcutAction::OpenSession(slot) = c.binding.action else {
                    return None;
                };
                self.window_sessions
                    .bindings
                    .get(usize::from(slot))
                    .cloned()
            })
            .collect()
    }

    pub(super) fn set_session_keys(&mut self, name: &str, keys: &str) -> Result<(), AppError> {
        let session = SessionName::new(name)
            .map_err(|_| AppError::new(tessera_i18n::ids::ERROR_SESSION_NAME))?;
        if tessera_config::read_session(self.sessions_dir()?, &session).is_err() {
            return Err(AppError::new(tessera_i18n::ids::ERROR_SESSION_NOT_FOUND));
        }
        change_and_register(self, |app| {
            app.store
                .config
                .set_session_shortcut(name, keys, primary_modifier(app.platform))
                .map_err(shortcut_change_error)
        })
    }

    pub(super) fn move_binding(
        &mut self,
        from: &SessionName,
        to: Option<&SessionName>,
    ) -> Result<(), AppError> {
        let Some(keys) = self.store.config.session_shortcuts().remove(from.as_str()) else {
            return Ok(());
        };
        change_and_register(self, |app| {
            let primary = primary_modifier(app.platform);
            let mut config = app.store.config.clone();
            config
                .set_session_shortcut(from.as_str(), "", primary)
                .map_err(shortcut_change_error)?;
            if let Some(to) = to {
                config
                    .set_session_shortcut(to.as_str(), &keys, primary)
                    .map_err(shortcut_change_error)?;
            }
            app.store.config = config;
            Ok(())
        })
    }

    pub(super) fn press_session(&mut self, slot: u8) {
        let Some(name) = self
            .window_sessions
            .bindings
            .get(usize::from(slot))
            .cloned()
        else {
            return;
        };
        if self
            .require(crate::extensions::Feature::WINDOW_SESSIONS)
            .is_err()
        {
            return;
        } else if self.opening_name() == Some(&name) {
            self.cancel_opening();
        } else if let Err(error) = self.restore_session_named(&name) {
            self.push_feedback(error.render(&self.localizer));
        }
    }
}
