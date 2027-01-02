// SPDX-License-Identifier: GPL-3.0-or-later
//! The app's failure type: a message id, an untranslated detail and the typed
//! cause its prose is worded from.

use tessera_i18n::{Localizer, Message};
use tessera_ui::provider::{UiProviderId, UiUnavailableReason};

use super::ids::message_ids;
use super::reason_text::{ui_reasons_text, unavailable_reason_text, unsupported_reason_text};

/// `error` followed by each of its sources, joined with `": "`.
pub(super) fn error_chain(error: &dyn std::error::Error) -> String {
    let mut chain = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        chain.push_str(": ");
        chain.push_str(&cause.to_string());
        source = cause.source();
    }
    chain
}

/// A failure reported by the application, carried as a message id plus optional
/// untranslated diagnostic detail and/or structured typed cause rendered lazily
/// by [`AppError::render`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", self.display_text())]
pub struct AppError {
    pub(super) message_id: Message,
    pub(super) detail: Option<String>,
    pub(super) is_config_save: bool,
    pub(super) write_refused: bool,
    /// The exit status an extension gave this failure; `None` derives it ([`AppError::exit_code`]).
    pub(super) exit_status: Option<u8>,
    /// The typed cause [`AppError::render`] words from the catalog instead of
    /// `detail`; at most one applies.
    pub(super) context: ErrorContext,
    pub(super) refused_moves: Vec<tessera_core::observed::WindowMove>,
}

/// One argument to a catalog-backed error message, rendered lazily in the
/// caller's [`Localizer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ErrorArg {
    /// An untranslated technical value (a path, modifier name, operation name).
    Text(String),
    /// A zero-argument catalog message id.
    Message(Message),
    /// A command or action id rendered via [`tessera_ui::preferences::command_label`].
    CommandLabel(String),
    /// A nested [`AppError`] rendered recursively in the caller's locale.
    Error(Box<AppError>),
}

impl ErrorArg {
    fn render(&self, localizer: &Localizer) -> String {
        match self {
            Self::Text(value) => value.clone(),
            Self::Message(id) => id.text(localizer),
            Self::CommandLabel(command) => {
                tessera_ui::preferences::command_label(command, localizer)
            }
            Self::Error(error) => error.render(localizer),
        }
    }

    fn display_value(&self) -> String {
        match self {
            Self::Text(value) => value.clone(),
            Self::Message(id) => id.as_str().to_owned(),
            Self::CommandLabel(command) => command.clone(),
            Self::Error(error) => error.to_string(),
        }
    }
}

/// The mutually exclusive typed causes an [`AppError`] can carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ErrorContext {
    /// Only the id and detail.
    None,
    Room {
        output: String,
        minimum: bool,
    },
    Swap {
        refusal: Box<tessera_core::error::ExchangeRefusal>,
        applications: std::collections::BTreeMap<tessera_core::layout::WindowId, String>,
    },
    /// Typed probe refusals of a backend that could not start (never empty).
    BackendReasons(
        Vec<(
            tessera_backend::BackendSlug,
            tessera_backend::UnavailableReason,
        )>,
    ),
    /// Typed refusals of the UI providers passed over (never empty).
    UiReasons(Vec<(UiProviderId, UiUnavailableReason)>),
    /// The typed cause of a tray failure the host did not describe.
    Tray(tessera_ui::tray::TrayFailure),
    /// The typed refusal of an operation the backend cannot perform.
    Unsupported(
        tessera_backend::BackendOperation,
        tessera_backend::UnsupportedReason,
    ),
    /// The named variables of the error's own catalog message.
    Args(Vec<(&'static str, ErrorArg)>),
    /// A structured inner failure rendered lazily after this error's message.
    Cause(Box<AppError>),
}

impl AppError {
    pub(crate) fn with_refused_move(
        mut self,
        movement: tessera_core::observed::WindowMove,
    ) -> Self {
        self.refused_moves.push(movement);
        self
    }

    pub(crate) fn refused_moves(&self) -> &[tessera_core::observed::WindowMove] {
        &self.refused_moves
    }

    pub(crate) fn keep_refusals_from(&mut self, other: &Self) {
        self.refused_moves
            .extend(other.refused_moves.iter().cloned());
    }

    /// Creates an error without a diagnostic detail.
    pub fn new(message_id: Message) -> Self {
        Self {
            message_id,
            detail: None,
            is_config_save: false,
            write_refused: false,
            exit_status: None,
            refused_moves: Vec::new(),
            context: ErrorContext::None,
        }
    }

    /// Creates an error carrying an untranslated diagnostic detail.
    pub fn with_detail(message_id: Message, detail: impl Into<String>) -> Self {
        Self {
            message_id,
            detail: Some(detail.into()),
            is_config_save: false,
            write_refused: false,
            exit_status: None,
            refused_moves: Vec::new(),
            context: ErrorContext::None,
        }
    }

    /// Creates an error wrapping a structured inner cause rendered lazily.
    pub fn with_cause(message_id: Message, cause: AppError) -> Self {
        Self {
            message_id,
            detail: None,
            is_config_save: false,
            write_refused: false,
            exit_status: None,
            refused_moves: Vec::new(),
            context: ErrorContext::Cause(Box::new(cause)),
        }
    }

    /// Creates an error whose catalog message takes named arguments rendered lazily.
    pub(crate) fn with_args(message_id: Message, args: Vec<(&'static str, ErrorArg)>) -> Self {
        Self {
            message_id,
            detail: None,
            is_config_save: false,
            write_refused: false,
            exit_status: None,
            refused_moves: Vec::new(),
            context: if args.is_empty() {
                ErrorContext::None
            } else {
                ErrorContext::Args(args)
            },
        }
    }

    /// A UI runtime lifecycle or wake failure, preserving catalog-backed causes
    /// for lazy localization.
    pub fn ui_runtime(message_id: Message, error: &tessera_ui::UiRuntimeError) -> Self {
        match error {
            tessera_ui::UiRuntimeError::Unsupported => Self::with_cause(
                message_id,
                Self::new(tessera_i18n::ids::ERROR_APP_PLATFORM_UNSUPPORTED),
            ),
            tessera_ui::UiRuntimeError::Catalog {
                message_id: inner_id,
                args,
            } => Self::with_cause(
                message_id,
                Self::with_args(
                    *inner_id,
                    args.iter()
                        .map(|(key, value)| (*key, ErrorArg::Text(value.clone())))
                        .collect(),
                ),
            ),
            tessera_ui::UiRuntimeError::Io(io_error) => {
                Self::with_detail(message_id, io_error.to_string())
            }
            tessera_ui::UiRuntimeError::Provider(detail) => Self::with_detail(message_id, detail),
        }
    }
}

impl AppError {
    /// The refusal of the command gate, worded from its catalog id.
    pub fn gate_refused(refusal: tessera_core::gate::GateRefusal) -> Self {
        Self::new(
            Message::new(refusal.message_id)
                .expect("a command gate refuses only with an id the catalogs define"),
        )
        .with_exit_status(Some(refusal.exit_status))
    }

    /// The same failure, ending a command with `status` when it is `Some`: an
    /// extension's refusal keeps the status the extension chose.
    pub fn with_exit_status(self, status: Option<u8>) -> Self {
        Self {
            exit_status: status,
            ..self
        }
    }

    /// The exit status an extension gave this failure, if one did.
    pub fn exit_status(&self) -> Option<u8> {
        self.exit_status
    }

    /// Creates an error whose catalog message takes named text arguments.
    pub fn with_text_args(message_id: Message, args: Vec<(&'static str, String)>) -> Self {
        Self::with_args(
            message_id,
            args.into_iter()
                .map(|(key, value)| (key, ErrorArg::Text(value)))
                .collect(),
        )
    }
}

impl AppError {
    /// The process exit status this failure ends a command with: the one an
    /// extension gave it, 5 when a session was restored only in part, 1 otherwise
    /// (3 is kept for a missing session precondition).
    pub fn exit_code(&self) -> u8 {
        if let Some(status) = self.exit_status {
            status
        } else if self.message_id == tessera_i18n::ids::ERROR_SESSION_PARTIAL {
            5
        } else {
            1
        }
    }

    /// The stable i18n id for this failure.
    pub fn message_id(&self) -> Message {
        self.message_id
    }

    /// The untranslated diagnostic detail, when there is one.
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }

    /// Whether writing the configuration file failed on disk.
    pub fn is_write_refused(&self) -> bool {
        self.write_refused
    }

    /// Whether saving the configuration failed, including a value the session refused.
    pub fn is_config_save(&self) -> bool {
        self.is_config_save
    }

    fn display_text(&self) -> String {
        if let Some(detail) = self.detail.as_deref() {
            return format!("{}{}", self.message_id, app_error_suffix(Some(detail)));
        }
        match &self.context {
            ErrorContext::Cause(cause) => format!("{}: {cause}", self.message_id),
            ErrorContext::Args(args) if !args.is_empty() => {
                let formatted: Vec<String> = args
                    .iter()
                    .map(|(key, value)| format!("{key}={}", value.display_value()))
                    .collect();
                format!("{}: {}", self.message_id, formatted.join(", "))
            }
            _ => self.message_id.as_str().to_owned(),
        }
    }

    pub(crate) fn with_room(mut self, output: String, minimum: bool) -> Self {
        self.context = ErrorContext::Room { output, minimum };
        self
    }
    pub(crate) fn with_swap(
        mut self,
        refusal: &tessera_core::error::ExchangeRefusal,
        applications: std::collections::BTreeMap<tessera_core::layout::WindowId, String>,
    ) -> Self {
        self.detail = None;
        self.context = ErrorContext::Swap {
            refusal: Box::new(refusal.clone()),
            applications,
        };
        self
    }

    pub(crate) fn is_swap(&self) -> bool {
        matches!(self.context, ErrorContext::Swap { .. })
    }

    fn swap_conflict(&self, localizer: &Localizer) -> Option<String> {
        let ErrorContext::Swap {
            refusal,
            applications,
        } = &self.context
        else {
            return None;
        };
        Some(tessera_ui::hud::swap_conflict_text(
            refusal,
            localizer,
            |window| applications.get(&window).cloned(),
        ))
    }

    /// The announcement of this error: a failure, in the words of [`Self::render`].
    pub(crate) fn notice(&self, localizer: &Localizer) -> tessera_ui::hud::HudNotice {
        tessera_ui::hud::HudNotice::told(
            tessera_ui::toolkit::component::Level::Failure,
            self.render(localizer),
        )
    }
    /// The monitor whose windows do not fit, when what they need is room and not a smaller
    /// minimum size.
    pub(crate) fn output_without_room(&self) -> Option<&str> {
        match &self.context {
            ErrorContext::Room {
                output,
                minimum: false,
            } => Some(output),
            _ => None,
        }
    }

    pub(crate) fn room_notice(&self, localizer: &Localizer) -> Option<tessera_ui::hud::HudNotice> {
        if let Some(conflict) = self.swap_conflict(localizer) {
            return Some(tessera_ui::hud::HudNotice::told(
                tessera_ui::toolkit::component::Level::Warning,
                format!("{}: {conflict}", localizer.text("ui-swap-offer-title")),
            ));
        }
        let ErrorContext::Room { output, minimum } = &self.context else {
            return None;
        };
        let message = if *minimum {
            tessera_ui::HudMessage::MinimumSizeDoesNotFit { output }
        } else {
            tessera_ui::HudMessage::WindowsDoNotFit { output }
        };
        Some(tessera_ui::hud::HudNotice::new(message, localizer))
    }

    /// Renders only the underlying cause or diagnostic detail when present,
    /// without the outer message prefix.
    pub fn render_cause(&self, localizer: &Localizer) -> Option<String> {
        match &self.context {
            ErrorContext::Cause(cause) => Some(cause.render(localizer)),
            ErrorContext::BackendReasons(reasons) => Some(
                reasons
                    .iter()
                    .map(|(id, reason)| {
                        format!("{id}: {}", unavailable_reason_text(localizer, reason))
                    })
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
            ErrorContext::UiReasons(reasons) => Some(ui_reasons_text(localizer, reasons)),
            ErrorContext::Tray(failure) => Some(failure.text(localizer)),
            ErrorContext::Unsupported(operation, reason) => {
                Some(unsupported_reason_text(localizer, *operation, reason))
            }
            ErrorContext::Swap { .. } => self.swap_conflict(localizer),
            ErrorContext::Room { .. } => self.room_notice(localizer).map(|notice| notice.text),
            ErrorContext::None | ErrorContext::Args(_) => self.detail.clone(),
        }
    }

    /// Renders the failure for a human in the given localizer's locale.
    pub fn render(&self, localizer: &Localizer) -> String {
        let text = match &self.context {
            ErrorContext::Args(args) => {
                let pairs: Vec<(&'static str, String)> = args
                    .iter()
                    .map(|(name, value)| (*name, value.render(localizer)))
                    .collect();
                localizer.text_with_pairs(self.message_id, &pairs)
            }
            _ => localizer.text(self.message_id),
        };

        match self.render_cause(localizer) {
            Some(cause) => format!("{text}: {cause}"),
            None => text,
        }
    }
}

impl AppError {
    /// A tray operation the interface could not complete; the detail is the
    /// host's own description of the failure.
    ///
    /// The id is [`message_ids::TRAY`]: the tray icon could not be published,
    /// which is what an update or a removal refused by the host means.
    pub fn tray(error: &tessera_ui::tray::TrayError) -> Self {
        use tessera_ui::tray::{TrayError, TrayFailure};
        let detail = match error {
            TrayError::Unsupported(platform) => (*platform).to_owned(),
            TrayError::ServiceUnavailable(TrayFailure::Host(reason))
            | TrayError::SpawnFailed(TrayFailure::Host(reason)) => reason.clone(),
            TrayError::ServiceUnavailable(failure @ TrayFailure::ServiceStopped)
            | TrayError::SpawnFailed(failure @ TrayFailure::ServiceStopped) => {
                return Self {
                    message_id: message_ids::TRAY,
                    detail: None,
                    is_config_save: false,
                    write_refused: false,
                    exit_status: None,
                    refused_moves: Vec::new(),
                    context: ErrorContext::Tray(failure.clone()),
                };
            }
        };
        Self::with_detail(message_ids::TRAY, detail)
    }

    /// The failure of a user-interface selection; its passed-over providers, typed,
    /// are worded by [`AppError::render`] in the reader's language.
    pub fn ui(error: &tessera_ui::UiError) -> Self {
        match error {
            tessera_ui::UiError::NoProviderCompiled => {
                Self::new(message_ids::PLATFORM_UNSUPPORTED_UI)
            }
            tessera_ui::UiError::NoAvailableProvider { reasons } => Self {
                message_id: message_ids::UI_NO_PROVIDER_AVAILABLE,
                detail: None,
                is_config_save: false,
                write_refused: false,
                exit_status: None,
                refused_moves: Vec::new(),
                context: if reasons.is_empty() {
                    ErrorContext::None
                } else {
                    ErrorContext::UiReasons(reasons.clone())
                },
            },
        }
    }
}

fn app_error_suffix(detail: Option<&str>) -> String {
    detail.map(|value| format!(": {value}")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_available_provider_names_each_passed_over_provider_in_both_locales() {
        let error = AppError::ui(&tessera_ui::UiError::NoAvailableProvider {
            reasons: vec![(UiProviderId::GTK, UiUnavailableReason::NoDisplay)],
        });
        assert_eq!(error.message_id, message_ids::UI_NO_PROVIDER_AVAILABLE);

        let en = error.render(&Localizer::with_locale("en"));
        let pt = error.render(&Localizer::with_locale("pt-BR"));
        assert!(en.contains(": gtk: no display"), "{en}");
        assert!(pt.contains(": gtk: sem tela"), "{pt}");
        assert!(!en.contains(message_ids::UI_NO_PROVIDER_AVAILABLE.as_str()));
        assert!(!pt.contains(message_ids::UI_NO_PROVIDER_AVAILABLE.as_str()));
    }

    /// A macOS Accessibility refusal is a typed permission error: pt-BR text
    /// carries neither the backend's English nor the AxError Debug name.
    #[test]
    fn macos_accessibility_refusal_renders_without_english_or_debug_in_pt_br() {
        let error =
            AppError::backend_operation(tessera_backend::BackendError::PermissionRequired {
                operation: tessera_backend::BackendOperation::WindowMove,
            });
        assert_eq!(error.message_id, message_ids::OPERATION_PERMISSION_REQUIRED);
        let pt = error.render(&Localizer::with_locale("pt-BR"));
        assert!(pt.contains("permissão"), "{pt}");
        assert!(!pt.contains("Accessibility permission required"), "{pt}");
        assert!(!pt.contains("ApiDisabled"), "{pt}");
        assert!(!pt.contains("requires"), "{pt}");
    }

    #[test]
    fn structured_cause_and_args_render_lazily_in_every_locale() {
        let error = AppError::with_cause(
            message_ids::PREFERENCES_CHANGE,
            AppError::with_args(
                tessera_i18n::ids::ERROR_UI_SHORTCUT_IN_USE,
                vec![("owner", ErrorArg::CommandLabel("focus-screen-1".to_owned()))],
            ),
        );
        assert_eq!(error.detail(), None);
        assert_eq!(
            error.to_string(),
            "error-app-preferences-change: error-ui-shortcut-in-use: owner=focus-screen-1"
        );

        let en = error.render(&Localizer::with_locale("en"));
        let pt = error.render(&Localizer::with_locale("pt-BR"));
        assert_ne!(en, pt);
        assert!(!en.contains("error-"), "{en}");
        assert!(!pt.contains("error-"), "{pt}");
        assert!(
            en.contains(&tessera_ui::preferences::command_label(
                "focus-screen-1",
                &Localizer::with_locale("en")
            )),
            "{en}"
        );
        assert!(
            pt.contains(&tessera_ui::preferences::command_label(
                "focus-screen-1",
                &Localizer::with_locale("pt-BR")
            )),
            "{pt}"
        );
    }
}
