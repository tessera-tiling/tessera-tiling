// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcut bindings: registration with the backend and the preferences path
//! that rewrites them.
//!
//! The configuration is the source of truth for the bindings. Registration
//! translates the configuration into backend key bindings, and a shortcut
//! change is persisted before the backend is asked to re-grab the keys: a
//! failure rolls the configuration back and restores the previous bindings.

use super::preferences::unsupported;
use super::*;
use crate::runtime::hud_controller::report_shortcut_collisions;

use tessera_backend::{
    BackendOperation, BindingCollision, KeyBinding, KeyChord, Modifiers, OperationResult,
    ShortcutAction,
};
use tessera_config::{ShortcutError, parse_chord};
use tessera_core::actions::chord::ModifierGroup;
use tessera_ui::ShortcutAction as PreferencesShortcutAction;
use tessera_ui::hud::HudNotice;

const LOG_SHORTCUTS_ACTION_UNSUPPORTED: &str = "log-warning-shortcuts-action-unsupported";
const OPEN_SYSTEM_SETTINGS: &str = "ui-permission-open-settings";

/// A partial result, including a timeout, cannot rule out installed grabs.
pub(super) fn may_hold_keys<T>(result: &OperationResult<T>) -> bool {
    matches!(
        result,
        OperationResult::Applied { .. }
            | OperationResult::PendingConfirmation { .. }
            | OperationResult::Partial { .. }
    )
}

impl App {
    /// Registers the configured shortcut bindings with the backend.
    ///
    /// The outcome is kept in the session, so the preferences show the
    /// collisions without asking the display server again, and tell a
    /// registration that did not happen (no facet, denied, failed) from one
    /// with no collisions.
    pub(super) fn register_shortcuts(&mut self) -> Result<Vec<BindingCollision>, AppError> {
        let previous = self.shortcuts.registration.clone();
        self.shortcuts.pending = false;
        let registered = self.request_shortcut_registration();
        self.shortcuts.registration = match &registered {
            Ok(Some(collisions)) => Some(collisions.clone()),
            Ok(None) => previous.or_else(|| Some(Vec::new())),
            Err(_) => None,
        };
        registered.map(Option::unwrap_or_default)
    }

    fn request_shortcut_registration(&mut self) -> Result<Option<Vec<BindingCollision>>, AppError> {
        let bindings = self.wanted_keys()?;
        let facet = self
            .backend
            .hotkey_register()
            .map_err(AppError::backend_operation)?;
        let result = facet
            .register(&bindings)
            .map_err(AppError::backend_operation)?;
        self.shortcuts.release_due |= may_hold_keys(&result);
        match result {
            // The conflict inventory is read on the backend's worker thread:
            // the registration is confirmed by the next tick, which reports
            // the collisions then.
            OperationResult::PendingConfirmation { .. } => {
                self.shortcuts.pending = true;
                Ok(None)
            }
            result => Ok(Some(
                applied_shortcut_result("register", result)?.into_collisions(),
            )),
        }
    }

    /// Every key Tessera takes: those of the commands, then those of the saved sessions.
    pub(super) fn wanted_keys(&mut self) -> Result<Vec<KeyBinding>, AppError> {
        let mut bindings = self.configured_shortcuts()?;
        self.window_sessions.bindings = self.add_session_keys(&mut bindings);
        Ok(bindings)
    }

    /// Unregisters shortcut bindings from the backend so keys are released on shutdown.
    pub(super) fn unregister_shortcuts(&mut self) -> Result<(), AppError> {
        if !self.shortcuts.release_due {
            return Ok(());
        }
        let facet = self
            .backend
            .hotkey_unregister()
            .map_err(AppError::backend_operation)?;
        let result = facet.unregister().map_err(AppError::backend_operation)?;
        applied_shortcut_result("unregister", result)?;
        self.shortcuts.release_due = false;
        self.shortcuts.registration = None;
        Ok(())
    }

    /// The bindings the backend can carry out: a chord whose action it cannot perform is
    /// never registered (a grabbed key that does nothing is worse than a free one).
    pub(super) fn configured_shortcuts(&self) -> Result<Vec<KeyBinding>, AppError> {
        Ok(self
            .parsed_shortcuts()?
            .into_iter()
            .filter(|binding| self.backend_performs(binding.action))
            .collect())
    }

    /// Whether the backend declares what `action` needs. Throwing a window to a workspace
    /// takes the workspace topology and the window move (macOS has no public Spaces API).
    fn backend_performs(&self, action: ShortcutAction) -> bool {
        if !matches!(
            action,
            ShortcutAction::ThrowToWorkspace(_)
                | ShortcutAction::ThrowToWorkspacePrevious
                | ShortcutAction::ThrowToWorkspaceNext
        ) {
            return true;
        }
        let capabilities = self.backend.capabilities();
        capabilities.is_available(BackendOperation::WorkspaceEnumerate)
            && capabilities.is_available(BackendOperation::WindowWorkspaceMove)
    }

    /// Whether the backend withholds window mutations for want of a required permission grant.
    pub(super) fn accessibility_withheld(&self) -> bool {
        self.backend.withholds_window_mutations()
            && !self
                .backend
                .capabilities()
                .is_available(tessera_backend::BackendOperation::WindowMove)
    }

    /// The one notice answering a shortcut pressed while a denied permission
    /// withholds window mutations: it names "Tessera needs Accessibility" and the
    /// path to System Settings, once per denied grant. A grant ends the condition
    /// and arms the notice again. The notice is [`HudMessage::ShortcutNeedsAccessibility`],
    /// so the HUD catalog holds no id the message enum cannot render.
    pub(super) fn shortcut_needs_accessibility_notice(&mut self) -> Option<HudNotice> {
        if !self.accessibility_withheld() {
            self.shortcuts.accessibility_notice_shown = false;
            return None;
        }
        if self.shortcuts.accessibility_notice_shown {
            return None;
        }
        self.shortcuts.accessibility_notice_shown = true;
        let path = self.backend.system_settings_uri().map_or_else(
            || self.localizer.text(OPEN_SYSTEM_SETTINGS),
            |uri| uri.to_owned(),
        );
        Some(HudNotice::new(
            HudMessage::ShortcutNeedsAccessibility { path: &path },
            &self.localizer,
        ))
    }

    fn undefined_modifier_group(binding: &tessera_settings::shortcuts::KeyBinding) -> AppError {
        AppError::with_cause(
            message_ids::CONFIG_SHORTCUT,
            AppError::with_args(
                tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_MODIFIER_GROUP_UNDEFINED,
                vec![(
                    "modifier",
                    crate::error::ErrorArg::Text(binding.modifier.clone()),
                )],
            ),
        )
    }

    fn parsed_shortcuts(&self) -> Result<Vec<KeyBinding>, AppError> {
        let config = self
            .store
            .config
            .bindings()
            .map_err(|error| AppError::config_error(&error))?;
        let mut bindings = Vec::new();
        for (name, binding) in &config.commands {
            let tessera_settings::shortcuts::CommandBinding::Key(binding) = binding else {
                continue;
            };
            let Some(action) = ShortcutAction::from_key(name) else {
                // Every command key maps to an action; only keys outside
                // that vocabulary (for example `select-bsp-layout`) reach here.
                // They are skipped, never silently: the key is logged as a
                // structured field.
                tracing::warn!(
                    action = %name,
                    "{}",
                    self.localizer.text(LOG_SHORTCUTS_ACTION_UNSUPPORTED)
                );
                continue;
            };
            bindings.push(KeyBinding {
                chord: Self::chord_of(&config, binding)?,
                action,
            });
        }
        Ok(bindings)
    }

    /// The chord of `binding`, its modifier groups resolved by `config`.
    fn chord_of(
        config: &tessera_settings::shortcuts::Bindings,
        binding: &tessera_settings::shortcuts::KeyBinding,
    ) -> Result<KeyChord, AppError> {
        let parsed = parse_chord(binding).map_err(|_| Self::undefined_modifier_group(binding))?;
        let mut modifiers = Modifiers::NONE;
        for group in parsed.groups {
            let slot = match group {
                ModifierGroup::Mod1 => Some(&config.mod1),
                ModifierGroup::Mod2 => Some(&config.mod2),
                ModifierGroup::Mod3 => config.mod3.as_ref(),
                ModifierGroup::Mod4 => config.mod4.as_ref(),
                ModifierGroup::Shift => {
                    modifiers.shift = true;
                    continue;
                }
                ModifierGroup::Control => {
                    modifiers.control = true;
                    continue;
                }
                ModifierGroup::Alt => {
                    modifiers.alt = true;
                    continue;
                }
                ModifierGroup::Super => {
                    modifiers.super_key = true;
                    continue;
                }
            };
            let slot = slot.ok_or_else(|| Self::undefined_modifier_group(binding))?;
            for modifier in slot {
                match modifier.parse::<ModifierGroup>() {
                    Ok(ModifierGroup::Shift) => modifiers.shift = true,
                    Ok(ModifierGroup::Control) => modifiers.control = true,
                    Ok(ModifierGroup::Alt) => modifiers.alt = true,
                    Ok(ModifierGroup::Super) => modifiers.super_key = true,
                    _ => {
                        return Err(AppError::with_cause(
                            message_ids::CONFIG_SHORTCUT,
                            AppError::with_args(
                                tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_MODIFIER_UNSUPPORTED,
                                vec![(
                                    "modifier",
                                    crate::error::ErrorArg::Text(modifier.to_owned()),
                                )],
                            ),
                        ));
                    }
                }
            }
        }
        Ok(KeyChord {
            // Passed through in the config's neutral spelling; the
            // backend adapter translates it to its keysym.
            key: binding.key.clone(),
            modifiers,
        })
    }

    /// The configured shortcut that shows the current layout: the one that changes no window.
    pub(super) fn harmless_shortcut(config: &AppConfig) -> Option<KeyChord> {
        let config = config.bindings().ok()?;
        config.commands.iter().find_map(|(name, binding)| {
            let tessera_settings::shortcuts::CommandBinding::Key(binding) = binding else {
                return None;
            };
            (ShortcutAction::from_key(name) == Some(ShortcutAction::DisplayCurrentLayout))
                .then(|| Self::chord_of(&config, binding).ok())
                .flatten()
        })
    }
}
pub(super) fn shortcut_operation_error<T>(
    operation: &str,
    result: &OperationResult<T>,
) -> AppError {
    use crate::error::ErrorArg::Text;
    let (cause_id, extra) = match result {
        OperationResult::Applied { .. } => unreachable!("applied operation is not an error"),
        OperationResult::PendingConfirmation { operation_id, .. } => (
            tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_OPERATION_PENDING,
            ("id", Text(operation_id.to_string())),
        ),
        OperationResult::Denied { reason } => (
            tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_OPERATION_DENIED,
            ("reason", Text(reason.to_string())),
        ),
        OperationResult::Unsupported { reason } => (
            tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_OPERATION_UNSUPPORTED,
            ("reason", Text(reason.to_string())),
        ),
        OperationResult::Partial { detail, .. } => (
            tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_OPERATION_PARTIAL,
            ("detail", Text(detail.to_string())),
        ),
    };
    let message_id = result
        .diagnostic()
        .map(AppError::operation_diagnostic_message_id)
        .unwrap_or_else(|| {
            AppError::operation_diagnostic_message_id(
                tessera_backend::DiagnosticCode::ConfirmationTimeout,
            )
        });
    AppError::with_cause(
        message_id,
        AppError::with_args(
            cause_id,
            vec![("operation", Text(operation.to_owned())), extra],
        ),
    )
}

pub(super) fn applied_shortcut_result<T>(
    operation: &str,
    result: OperationResult<T>,
) -> Result<T, AppError> {
    match result {
        OperationResult::Applied { observed, .. } => Ok(observed),
        non_applied => Err(shortcut_operation_error(operation, &non_applied)),
    }
}

fn shortcut_config_key(action: PreferencesShortcutAction) -> &'static str {
    action.action_id()
}

/// The app's error for a refused shortcut change: the id and the structured
/// catalog cause rendered lazily when shown.
pub(super) fn shortcut_change_error(error: ShortcutError) -> AppError {
    let cause = match error {
        ShortcutError::InvalidAccelerator => {
            AppError::new(tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_ACCELERATOR_INVALID)
        }
        ShortcutError::NoFreeModifierGroup => {
            AppError::new(tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_NO_FREE_MODIFIER_GROUP)
        }
        ShortcutError::DuplicateChord { command } => AppError::with_args(
            tessera_i18n::ids::ERROR_UI_SHORTCUT_IN_USE,
            vec![(
                "owner",
                match command.strip_prefix("session:") {
                    Some(name) => crate::error::ErrorArg::Text(name.to_owned()),
                    None => crate::error::ErrorArg::CommandLabel(command),
                },
            )],
        ),
        ShortcutError::Config(error) => return AppError::config_error(&error),
    };
    AppError::with_cause(message_ids::PREFERENCES_CHANGE, cause)
}

pub(super) fn apply_shortcut_change(
    session: &mut App,
    action: PreferencesShortcutAction,
    accelerator: &str,
) -> Result<(), AppError> {
    apply_command_shortcut_change(session, shortcut_config_key(action), accelerator)
}

/// What `<Primary>` stands for on `platform`: Command on macOS, Control elsewhere.
pub(crate) fn primary_modifier(
    platform: Option<tessera_ui::Platform>,
) -> tessera_core::actions::chord::PrimaryModifier {
    if tessera_ui::desktop_limits(platform).primary_is_command {
        tessera_core::actions::chord::PrimaryModifier::Command
    } else {
        tessera_core::actions::chord::PrimaryModifier::Control
    }
}

/// Sets, saves and registers the accelerator of the command `command`; a
/// failure puts the file and the registration back as they were.
pub(super) fn apply_command_shortcut_change(
    session: &mut App,
    command: &str,
    accelerator: &str,
) -> Result<(), AppError> {
    change_and_register(session, |session| {
        session
            .store
            .config
            .set_shortcut(command, accelerator, primary_modifier(session.platform))
            .map_err(shortcut_change_error)
    })
}

/// Sets the keys of base combination `group` (1..=4); an empty list clears the
/// third or fourth group. Saves and registers like a shortcut change.
pub(super) fn apply_modifier_group_change(
    session: &mut App,
    group: u8,
    modifiers: Vec<String>,
) -> Result<(), AppError> {
    if !(1..=4).contains(&group) || (modifiers.is_empty() && group <= 2) {
        return Err(unsupported("modifier-group"));
    }
    change_and_register(session, |session| {
        let mut bindings = session
            .store
            .config
            .bindings()
            .map_err(|error| AppError::config_error(&error))?;
        let list = (!modifiers.is_empty()).then(|| modifiers.clone());
        match group {
            1 => bindings.mod1 = modifiers.clone(),
            2 => bindings.mod2 = modifiers.clone(),
            3 => bindings.mod3 = list,
            _ => bindings.mod4 = list,
        }
        session
            .store
            .config
            .set_bindings(&bindings)
            .map_err(|error| AppError::config_error(&error))
    })
}

/// Runs `change` on the session's configuration, saves and registers the
/// shortcuts; a failure puts the file and the registration back as they were.
pub(super) fn change_and_register(
    session: &mut App,
    change: impl FnOnce(&mut App) -> Result<(), AppError>,
) -> Result<(), AppError> {
    register_with_save(session, change, App::save_or_keep)
}

/// A file operation cannot proceed on a binding that only exists in memory.
pub(super) fn change_persisted_binding(
    session: &mut App,
    change: impl FnOnce(&mut App) -> Result<(), AppError>,
) -> Result<(), AppError> {
    register_with_save(session, change, |app| app.store.save())
}

fn register_with_save(
    session: &mut App,
    change: impl FnOnce(&mut App) -> Result<(), AppError>,
    save: fn(&mut App) -> Result<(), AppError>,
) -> Result<(), AppError> {
    let confirmed_config = session.store.config.clone();
    // The integration is reconnecting: the change is saved now and registered with every
    // other binding once it is back.
    if session.shortcuts.disconnected {
        change(session)?;
        return save(session).inspect_err(|_| session.store.config = confirmed_config);
    }
    if session.backend.hotkey_register().is_err() {
        // No facet, no registration: one sentence, nothing to save or roll back.
        return Err(AppError::with_cause(
            message_ids::PREFERENCES_CHANGE,
            AppError::new(tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_REGISTER_UNSUPPORTED),
        ));
    }
    change(session)?;
    let saves_before = session.store.successful_saves();
    let due_before = session.store.save_due();
    if let Err(refused) = save(session) {
        session.store.config = confirmed_config;
        return Err(refused);
    }

    match session.register_shortcuts() {
        Ok(collisions) => {
            report_shortcut_collisions(&session.localizer, &collisions);
            Ok(())
        }
        Err(registration_error) => {
            session.store.config = confirmed_config;
            // A file that did not take the change has nothing to put back.
            let config_rollback = if session.store.successful_saves() == saves_before {
                // Its retry goes with it; the save of an older change stays.
                session.store.save_due = due_before;
                Ok(())
            } else {
                session.save()
            };
            // The change is gone, so no answer may say that it applies.
            session.store.unsaved = None;
            let shortcut_rollback = session.register_shortcuts();
            match (config_rollback, shortcut_rollback) {
                (Ok(()), Ok(collisions)) => {
                    report_shortcut_collisions(&session.localizer, &collisions);
                    Err(registration_error)
                }
                (config_result, shortcut_result) => {
                    let rollback_arg = |result: Result<(), AppError>| match result {
                        Ok(()) => crate::error::ErrorArg::Message(
                            tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_ROLLBACK_SUCCEEDED,
                        ),
                        Err(error) => crate::error::ErrorArg::Error(Box::new(error)),
                    };
                    let shortcut_arg =
                        |result: Result<Vec<BindingCollision>, AppError>| match result {
                            Ok(_) => crate::error::ErrorArg::Message(
                                tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_ROLLBACK_SUCCEEDED,
                            ),
                            Err(error) => crate::error::ErrorArg::Error(Box::new(error)),
                        };
                    Err(AppError::with_cause(
                        message_ids::PREFERENCES_PARTIAL,
                        AppError::with_args(
                            tessera_i18n::ids::ERROR_CONFIG_SHORTCUT_UPDATE_FAILED,
                            vec![
                                (
                                    "registration",
                                    crate::error::ErrorArg::Error(Box::new(registration_error)),
                                ),
                                ("config", rollback_arg(config_result)),
                                ("shortcut", shortcut_arg(shortcut_result)),
                            ],
                        ),
                    ))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
