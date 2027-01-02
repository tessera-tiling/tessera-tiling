// SPDX-License-Identifier: GPL-3.0-or-later
//! The conversions of lower-level failures into [`AppError`]: configuration, command,
//! backend and permission errors, each bound to its message id.

use tessera_core::CoreError;
use tessera_i18n::{Localizer, Message};

use super::AppError;
use super::app_error::{ErrorArg, ErrorContext, error_chain};
use super::ids::{
    COMMAND_GEOMETRY_REFUSED, COMMAND_INVALID_VALUE, COMMAND_NO_OUTPUT, COMMAND_NO_TILED_WINDOW,
    COMMAND_NO_WINDOW, COMMAND_UNSUPPORTED, message_ids,
};

impl AppError {
    /// A layout that could not be remembered because the configuration holds
    /// a malformed value under the key the detail names.
    pub fn malformed_layout(error: &tessera_config::MalformedExtension) -> Self {
        Self::with_detail(message_ids::LAYOUT_MALFORMED, error.key)
    }

    /// A configuration failure, rendered through the id the config crate
    /// assigns to its variant; the file path is the detail where there is one.
    pub fn config_error(error: &tessera_config::ConfigError) -> Self {
        let location = |path: &std::path::Path| {
            (!path.as_os_str().is_empty()).then(|| path.display().to_string())
        };
        let with_location = |location: Option<String>, tail: String| match location {
            Some(path) => format!("{path}: {tail}"),
            None => tail,
        };
        let detail = match error {
            tessera_config::ConfigError::NotFound { path } => location(path),
            tessera_config::ConfigError::Read { path, source }
            | tessera_config::ConfigError::Save { path, source }
            | tessera_config::ConfigError::SavedUnsynced { path, source, .. } => {
                Some(with_location(location(path), source.to_string()))
            }
            tessera_config::ConfigError::Parse { path, message, .. } => {
                Some(with_location(location(path), message.clone()))
            }
            tessera_config::ConfigError::Serialize { message } => Some(message.clone()),
            tessera_config::ConfigError::NotEditableInPlace => None,
            tessera_config::ConfigError::Invalid { path, .. } => location(path),
            tessera_config::ConfigError::ChangedDuringSave { path } => location(path),
        };
        let args: Vec<(&'static str, ErrorArg)> = error
            .message_args()
            .into_iter()
            .map(|(key, value)| (key, ErrorArg::Text(value)))
            .collect();
        Self {
            message_id: error.message_id(),
            detail,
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

    /// A configuration file that could not be written. A file that cannot be
    /// edited in place, or that changed under the save and kept changing, says
    /// so in its own words (the generic refusal would hide why the file is in
    /// the state it is in); every other write failure is
    /// [`message_ids::CONFIG_SAVE`] around the system error as the detail. A
    /// save whose directory flush failed is a success with a warning and
    /// never reaches here.
    pub fn config_save(error: &tessera_config::ConfigError) -> Self {
        let own_words = matches!(
            error,
            tessera_config::ConfigError::NotEditableInPlace
                | tessera_config::ConfigError::ChangedDuringSave { .. }
        );
        let forwarded = Self::config_error(error);
        Self {
            message_id: if own_words {
                forwarded.message_id
            } else {
                message_ids::CONFIG_SAVE
            },
            detail: forwarded.detail,
            is_config_save: true,
            write_refused: matches!(error, tessera_config::ConfigError::Save { .. }),
            exit_status: None,
            refused_moves: Vec::new(),
            context: if own_words {
                forwarded.context
            } else {
                ErrorContext::None
            },
        }
    }

    /// A command the tiling core refused, rendered through the catalog entry
    /// for its failure: a localized sentence, never the core's English `Display`.
    pub fn command(error: &CoreError) -> Self {
        let id = match error {
            CoreError::UnknownWindow(_) | CoreError::NoActiveWindow => COMMAND_NO_WINDOW,
            CoreError::NoTiledWindows | CoreError::NoWindowInDirection(_) => {
                COMMAND_NO_TILED_WINDOW
            }
            CoreError::UnknownOutput(_)
            | CoreError::NoOutputs
            | CoreError::InvalidScreenIndex(_) => COMMAND_NO_OUTPUT,
            CoreError::WorkspaceTopologyUnavailable => COMMAND_UNSUPPORTED,
            CoreError::OutputWithoutWorkspaces(_) => {
                tessera_i18n::ids::ERROR_APP_COMMAND_MONITOR_WITHOUT_WORKSPACES
            }
            CoreError::Unhandled => message_ids::COMMAND_UNAVAILABLE,
            CoreError::ExchangeRefused(facts) => {
                return Self::with_detail(COMMAND_GEOMETRY_REFUSED, facts.to_string());
            }
            CoreError::Layout(error) if error.is_refusal() => COMMAND_GEOMETRY_REFUSED,
            CoreError::InvalidWorkspace(_)
            | CoreError::InvalidMainPaneCount
            | CoreError::EmptyConfiguredLayouts
            | CoreError::InvalidResizeStep
            | CoreError::UnknownPreset
            | CoreError::InvalidPresetName
            | CoreError::Layout(_) => COMMAND_INVALID_VALUE,
        };
        Self::new(id)
    }

    /// A backend that could not be started ([`message_ids::BACKEND`]), with
    /// the backend's own description as the detail.
    pub fn backend_start(error: impl std::fmt::Display) -> Self {
        // Generic Display (io, probe text): the backend's diagnostic is the technical detail; typed variants go through `backend_start_error`.
        Self::with_detail(message_ids::BACKEND, error.to_string())
    }

    /// A backend that could not be started, keeping its probe refusals typed so
    /// each renders in the user's language. Other errors use [`Self::backend_start`].
    pub fn backend_start_error(error: &tessera_backend::BackendError) -> Self {
        let reasons = match error {
            tessera_backend::BackendError::UnavailableBackend { id, reason } => {
                vec![(*id, reason.clone())]
            }
            tessera_backend::BackendError::NoAvailableBackend { reasons } => reasons.clone(),
            _ => {
                return Self::with_detail(message_ids::BACKEND, error_chain(error));
            }
        };
        Self {
            message_id: message_ids::BACKEND,
            detail: Some(error_chain(error)),
            is_config_save: false,
            write_refused: false,
            exit_status: None,
            refused_moves: Vec::new(),
            context: if reasons.is_empty() {
                ErrorContext::None
            } else {
                ErrorContext::BackendReasons(reasons)
            },
        }
    }

    /// A backend that started and then failed an operation
    /// ([`message_ids::BACKEND_RUNTIME`]), with the backend's own description
    /// as the detail.
    pub fn backend_runtime(error: impl std::fmt::Display) -> Self {
        // Generic Display (io, observer text): the backend's diagnostic is the technical detail; typed variants go through `backend_operation`.
        Self::with_detail(message_ids::BACKEND_RUNTIME, error.to_string())
    }

    /// A running backend's refusal or failure. The id comes from the error's
    /// diagnostic code through [`Self::operation_diagnostic_message_id`], the
    /// one table; the backend's own description is the detail.
    pub fn backend_operation(
        error: impl std::borrow::Borrow<tessera_backend::BackendError>,
    ) -> Self {
        let error = error.borrow();
        if let tessera_backend::BackendError::PermissionRequired { operation } = error {
            return Self {
                context: ErrorContext::Unsupported(
                    *operation,
                    tessera_backend::UnsupportedReason::PermissionRequired,
                ),
                ..Self::new(Self::operation_diagnostic_message_id(error.code()))
            };
        }
        Self::backend_operation_with_detail(error, error_chain(error))
    }

    /// [`Self::backend_operation`] with a detail other than the backend's own
    /// description (for example one already rendered for a window list).
    pub fn backend_operation_with_detail(
        error: &tessera_backend::BackendError,
        detail: impl Into<String>,
    ) -> Self {
        let context = match error {
            tessera_backend::BackendError::UnsupportedOperation { operation, reason } => {
                ErrorContext::Unsupported(*operation, reason.clone())
            }
            tessera_backend::BackendError::PermissionRequired { operation } => {
                ErrorContext::Unsupported(
                    *operation,
                    tessera_backend::UnsupportedReason::PermissionRequired,
                )
            }
            _ => ErrorContext::None,
        };
        let id = Self::operation_diagnostic_message_id(error.code());
        Self {
            context,
            ..Self::with_detail(id, detail)
        }
    }

    /// A tiling operation the session lacks, refused with the backend's typed
    /// reason (none declared reads as not implemented). The reason is the
    /// catalog's sentence `--debug-info` shows for it, never the backend's
    /// English description.
    pub fn missing_operation(
        operation: tessera_backend::BackendOperation,
        reason: Option<&tessera_backend::UnsupportedReason>,
    ) -> Self {
        Self {
            context: ErrorContext::Unsupported(
                operation,
                reason
                    .cloned()
                    .unwrap_or(tessera_backend::UnsupportedReason::NotImplemented),
            ),
            ..Self::new(message_ids::BACKEND_MISSING_OPERATION)
        }
    }

    /// Whether the refusal waits on a permission the user has not granted, so
    /// what helps is the permission, not trying again.
    pub fn needs_permission(&self) -> bool {
        matches!(
            self.context,
            ErrorContext::Unsupported(_, tessera_backend::UnsupportedReason::PermissionRequired)
        )
    }

    /// The one sentence the user reads (HUD, notification, preferences footer)
    /// for a refusal that waits on the Accessibility permission; `None` for any
    /// other refusal. The log and `--debug-info` keep [`Self::render`].
    pub fn permission_notice(&self, localizer: &Localizer) -> Option<String> {
        self.needs_permission()
            .then(|| localizer.text(message_ids::TILING_NEEDS_PERMISSION))
    }

    /// The message id of a mutating operation's diagnostic code.
    ///
    /// The code is protocol-neutral and stable; the message is localized.
    /// `Denied` and `Unsupported` stay distinct: a refusal is
    /// [`message_ids::OPERATION_PERMISSION_REQUIRED`] or
    /// [`message_ids::OPERATION_REQUEST_FAILED`], and an operation the
    /// adapter does not offer is [`message_ids::BACKEND_UNSUPPORTED`].
    pub fn operation_diagnostic_message_id(code: tessera_backend::DiagnosticCode) -> Message {
        match code {
            tessera_backend::DiagnosticCode::PermissionRequired => {
                message_ids::OPERATION_PERMISSION_REQUIRED
            }
            tessera_backend::DiagnosticCode::RequestFailed => message_ids::OPERATION_REQUEST_FAILED,
            tessera_backend::DiagnosticCode::ClientSideDecoratedRefused => {
                message_ids::OPERATION_DECORATIONS_REFUSED
            }
            tessera_backend::DiagnosticCode::WindowFullscreen => {
                message_ids::OPERATION_WINDOW_FULLSCREEN
            }
            tessera_backend::DiagnosticCode::WindowFixed => message_ids::OPERATION_WINDOW_FIXED,
            tessera_backend::DiagnosticCode::ExtensionDisabled => {
                message_ids::OPERATION_EXTENSION_DISABLED
            }
            tessera_backend::DiagnosticCode::StaleEpoch => message_ids::OPERATION_STALE_EPOCH,
            tessera_backend::DiagnosticCode::WindowNotFound => {
                message_ids::OPERATION_WINDOW_NOT_FOUND
            }
            tessera_backend::DiagnosticCode::WorkspaceNotFound => {
                message_ids::OPERATION_WORKSPACE_NOT_FOUND
            }
            tessera_backend::DiagnosticCode::OperationAbsent => message_ids::BACKEND_UNSUPPORTED,
            tessera_backend::DiagnosticCode::CapabilityUnavailable => {
                message_ids::BACKEND_CAPABILITY_UNAVAILABLE
            }
            tessera_backend::DiagnosticCode::ConfirmationTimeout => {
                message_ids::OPERATION_CONFIRMATION_TIMEOUT
            }
            tessera_backend::DiagnosticCode::IncompleteObservation => {
                message_ids::OPERATION_INCOMPLETE_OBSERVATION
            }
            tessera_backend::DiagnosticCode::Superseded => message_ids::OPERATION_SUPERSEDED,
            tessera_backend::DiagnosticCode::ExternalChange => {
                message_ids::OPERATION_EXTERNAL_CHANGE
            }
        }
    }
}
