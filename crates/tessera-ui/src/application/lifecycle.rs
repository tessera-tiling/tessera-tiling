// SPDX-License-Identifier: GPL-3.0-or-later
//! The lifetime of a provider's application: registration, activation, the main loop.

use std::rc::Rc;

use crate::integration::detail_suffix;

/// Why a runtime call failed.
#[derive(Debug, thiserror::Error)]
pub enum UiRuntimeError {
    /// The provider has no wake source.
    #[error("error-app-platform-unsupported")]
    Unsupported,
    /// A filesystem or launcher failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// A catalog-backed failure from the provider, worded lazily in the caller's locale.
    #[error("{}", format_catalog_display(*message_id, args))]
    Catalog {
        message_id: tessera_i18n::Message,
        args: Vec<(&'static str, String)>,
    },
    /// A failure the toolkit reported as text.
    #[error("{0}")]
    Provider(String),
}

impl UiRuntimeError {
    /// Creates a catalog-backed runtime error with no arguments.
    pub fn catalog(message_id: tessera_i18n::Message) -> Self {
        Self::Catalog {
            message_id,
            args: Vec::new(),
        }
    }

    /// Creates a catalog-backed runtime error with named arguments.
    pub fn catalog_with(
        message_id: tessera_i18n::Message,
        args: Vec<(&'static str, String)>,
    ) -> Self {
        Self::Catalog { message_id, args }
    }

    /// The catalog id of this failure when backed by one.
    pub fn message_id(&self) -> Option<tessera_i18n::Message> {
        match self {
            Self::Unsupported => Some(tessera_i18n::ids::ERROR_APP_PLATFORM_UNSUPPORTED),
            Self::Catalog { message_id, .. } => Some(*message_id),
            Self::Io(_) | Self::Provider(_) => None,
        }
    }

    /// Renders the failure in the localizer's locale when backed by a catalog id;
    /// OS or toolkit error text is returned verbatim.
    pub fn text(&self, localizer: &tessera_i18n::Localizer) -> String {
        match self {
            Self::Unsupported => tessera_i18n::ids::ERROR_APP_PLATFORM_UNSUPPORTED.text(localizer),
            Self::Io(error) => error.to_string(),
            Self::Catalog { message_id, args } => {
                if args.is_empty() {
                    message_id.text(localizer)
                } else {
                    localizer.text_with_pairs(*message_id, args)
                }
            }
            Self::Provider(detail) => detail.clone(),
        }
    }
}

fn format_catalog_display(
    message_id: tessera_i18n::Message,
    args: &[(&'static str, String)],
) -> String {
    if args.is_empty() {
        return message_id.as_str().to_owned();
    }
    let formatted_args: Vec<String> = args
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    format!("{}: {}", message_id.as_str(), formatted_args.join(", "))
}

/// A failure of the provider's shell, as a catalog id and the OS detail the
/// composition root renders in its own locale.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{}{}", message_id.as_str(), detail_suffix(reason))]
pub struct UiRuntimeFailure {
    pub message_id: tessera_i18n::Message,
    pub reason: String,
}

impl UiRuntimeFailure {
    /// Renders the failure in the localizer's locale.
    pub fn text(&self, localizer: &tessera_i18n::Localizer) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("reason", self.reason.clone());
        localizer.text_with(self.message_id.as_str(), &args)
    }
}

/// Opaque lifetime guard for an active UI application.
pub trait UiApplicationHold {}

/// Registration, activation and the main loop of the application a provider runs.
pub trait AppLifecycle {
    fn application_id(&self) -> Option<String>;
    fn register(&self) -> Result<(), UiRuntimeError>;
    fn is_remote(&self) -> bool;
    fn activate(&self);
    fn connect_activate(&self, callback: Rc<dyn Fn()>);
    fn hold(&self) -> Box<dyn UiApplicationHold>;
    fn run(&self, args: &[&str]) -> u8;
    fn quit(&self);
    /// Drains the failures the provider's shell recorded where no result
    /// could carry them (a window that failed to open inside a callback).
    /// Providers without such failures keep the empty default.
    fn take_failures(&self) -> Vec<UiRuntimeFailure> {
        Vec::new()
    }
}

/// Why acquiring a single-instance application lock failed.
#[derive(Debug, thiserror::Error)]
pub enum SingleInstanceError {
    /// Another primary instance is already running for this session.
    #[error("error-app-already-running")]
    AlreadyRunning,
    /// Underlying lock or IPC failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Guards single-instance uniqueness for a running Tessera session.
pub trait SingleInstanceGuard {
    /// Returns `true` if this process holds the primary instance lock.
    fn is_primary(&self) -> bool;
}

/// Result of attempting to claim single-instance ownership via [`SingleInstancePort`].
pub enum InstanceClaim {
    /// This process is the primary instance and owns the returned guard.
    Primary(Box<dyn SingleInstanceGuard>),
    /// Another primary instance is already running.
    AlreadyRunning,
}

/// Port for acquiring a single-instance lock for a running Tessera session.
pub trait SingleInstancePort {
    /// Attempts to claim the single-instance lock.
    fn acquire(&self) -> Result<InstanceClaim, SingleInstanceError>;
}
