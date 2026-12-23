// SPDX-License-Identifier: GPL-3.0-or-later
//! The localized sentence for each typed refusal, degradation or probe failure.

use tessera_i18n::{
    FluentArgs, Localizer, UI_PLUGIN_ENTRY_INVALID_FACTORIES, UI_PLUGIN_ENTRY_NO_HEADER,
    UI_PLUGIN_ENTRY_UNALIGNED_HEADER,
};
use tessera_ui::provider::{UiProviderId, UiUnavailableReason};

use super::{AppError, message_ids};

/// The localized sentence for one typed probe refusal; its technical values
/// (a window manager name, an operation) are arguments, never prose.
pub(super) fn unavailable_reason_text(
    localizer: &Localizer,
    reason: &tessera_backend::UnavailableReason,
) -> String {
    use tessera_backend::IntegrationKind as Kind;
    use tessera_backend::UnavailableReason as Reason;
    use tessera_backend::registry::ExtensionIntegrityFault;

    let mut args = FluentArgs::new();
    let id = match reason {
        Reason::DisplayConnectionFailed => message_ids::UNAVAILABLE_X11_CONNECTION,
        Reason::DisplayScreenMissing => message_ids::UNAVAILABLE_X11_SCREEN,
        Reason::ProtocolAtomsUnavailable => message_ids::UNAVAILABLE_EWMH_ATOMS,
        Reason::WindowManagerCheckAbsent => message_ids::UNAVAILABLE_WM_CHECK_ABSENT,
        Reason::WrongWindowManager { expected, found } => {
            args.set("expected", *expected);
            args.set("found", found.as_str());
            message_ids::UNAVAILABLE_WRONG_WM
        }
        Reason::WindowManagerQueryFailed { detail } => {
            args.set("detail", detail.as_str());
            message_ids::UNAVAILABLE_WM_QUERY_FAILED
        }
        Reason::IntegrationAbsent {
            kind: Kind::ShellExtension,
        } => message_ids::UNAVAILABLE_GNOME_EXTENSION,
        Reason::IntegrationIncompatible {
            kind: Kind::ShellExtension,
            detail,
        } => {
            args.set("detail", detail.as_str());
            message_ids::UNAVAILABLE_GNOME_EXTENSION_INCOMPATIBLE
        }
        Reason::PeerUnverified {
            kind: Kind::ShellExtension,
            detail,
        } => {
            args.set("detail", detail.as_str());
            message_ids::UNAVAILABLE_GNOME_EXTENSION_UNVERIFIED
        }
        Reason::ExtensionIntegrity(fault) => match fault {
            ExtensionIntegrityFault::Drifted { path } => {
                args.set("detail", path.display().to_string());
                message_ids::GNOME_EXTENSION_DRIFTED
            }
            ExtensionIntegrityFault::Missing { path } => {
                args.set("detail", path.display().to_string());
                message_ids::GNOME_EXTENSION_MISSING
            }
            ExtensionIntegrityFault::Unreadable { path, cause } => {
                args.set("detail", format!("{}: {cause}", path.display()));
                message_ids::GNOME_EXTENSION_UNREADABLE
            }
        },
        Reason::PeerRefused {
            kind: Kind::ShellExtension,
            detail,
        } => {
            args.set("detail", detail.as_str());
            message_ids::UNAVAILABLE_GNOME_EXTENSION_REFUSED_PEER
        }
        Reason::IntegrationAbsent {
            kind: Kind::CompositorScript,
        } => message_ids::UNAVAILABLE_KWIN_SCRIPT,
        Reason::IntegrationIncompatible {
            kind: Kind::CompositorScript,
            detail,
        } => {
            args.set("detail", detail.as_str());
            message_ids::UNAVAILABLE_KWIN_SCRIPT_INCOMPATIBLE
        }
        // A script this process loads has no controller slot: a refused peer reads as one
        // that is not proven to be the compositor.
        Reason::PeerUnverified {
            kind: Kind::CompositorScript,
            detail,
        }
        | Reason::PeerRefused {
            kind: Kind::CompositorScript,
            detail,
        } => {
            args.set("detail", detail.as_str());
            message_ids::UNAVAILABLE_KWIN_PEER_UNVERIFIED
        }
        Reason::MissingRequiredOperation { operation } => {
            args.set("operation", operation.to_string());
            message_ids::UNAVAILABLE_MISSING_OPERATION
        }
        Reason::InspectionSessionFailed { detail } => {
            args.set("detail", detail.as_str());
            message_ids::UNAVAILABLE_INSPECTION_FAILED
        }
        Reason::ClientStartFailed { detail } => {
            args.set("detail", detail.as_str());
            message_ids::UNAVAILABLE_WIN32_CLIENT
        }
    };
    localizer.text_with(id, &args)
}

/// The localized sentence for one typed degradation.
pub fn degraded_reason_text(
    localizer: &Localizer,
    reason: &tessera_backend::DegradedReason,
) -> String {
    use tessera_backend::{DegradedReason as Reason, IntegrationKind as Kind};

    let args = FluentArgs::new();
    let id = match reason {
        Reason::PhysicalOutputsOnly => message_ids::DEGRADED_PHYSICAL_OUTPUTS,
        Reason::ShortcutInventoryUnreadable => message_ids::DEGRADED_SHORTCUT_INVENTORY,
        Reason::InputControlPermissionMissing => message_ids::DEGRADED_ACCESSIBILITY_PERMISSION,
        Reason::DragDropPolled => message_ids::DEGRADED_DRAG_DROP_POLLED,
        Reason::IntegrationDrifted {
            kind: Kind::CompositorScript,
        } => message_ids::DEGRADED_KWIN_SCRIPT_DRIFTED,
        Reason::IntegrationDrifted {
            kind: Kind::ShellExtension,
        } => message_ids::DEGRADED_GNOME_EXTENSION_DRIFTED,
    };
    localizer.text_with(id, &args)
}

/// The localized sentence for one typed refusal of an operation; its technical
/// values (an attribute, an id, a native code) are arguments, never prose.
pub fn unsupported_reason_text(
    localizer: &Localizer,
    operation: tessera_backend::BackendOperation,
    reason: &tessera_backend::UnsupportedReason,
) -> String {
    use tessera_backend::UnsupportedReason as Reason;

    let mut args = FluentArgs::new();
    let id = match reason {
        Reason::NotImplemented => {
            args.set("operation", operation.to_string());
            message_ids::UNSUPPORTED_NOT_IMPLEMENTED
        }
        Reason::InspectionSessionReadOnly => message_ids::UNSUPPORTED_INSPECTION_READ_ONLY,
        Reason::OutputNotConnected { output } => {
            args.set("output", output.to_string());
            message_ids::UNSUPPORTED_OUTPUT_NOT_CONNECTED
        }
        Reason::UndocumentedInterfaceRequired => message_ids::UNSUPPORTED_UNDOCUMENTED_COM,
        Reason::PermissionRequired => message_ids::UNSUPPORTED_PERMISSION_REQUIRED,
        Reason::NoPublicMaximizeApi => message_ids::UNSUPPORTED_NO_PUBLIC_MAXIMIZE_API,
        Reason::NoPublicWorkspaceApi => message_ids::UNSUPPORTED_NO_PUBLIC_WORKSPACE_API,
        Reason::AttributeNotSettable { attribute } => {
            args.set("attribute", *attribute);
            message_ids::UNSUPPORTED_ATTRIBUTE_NOT_SETTABLE
        }
        Reason::AttributeUnsupported { attribute } => {
            args.set("attribute", *attribute);
            message_ids::UNSUPPORTED_ATTRIBUTE_UNSUPPORTED
        }
        Reason::PlatformCallUnsupported { call, code } => {
            args.set("call", *call);
            args.set("code", code.to_string());
            message_ids::UNSUPPORTED_PLATFORM_CALL
        }
        Reason::NotApplied { reason } => {
            args.set(
                "reason",
                localizer.text(AppError::operation_diagnostic_message_id(*reason)),
            );
            message_ids::UNSUPPORTED_NOT_APPLIED
        }
    };
    localizer.text_with(id, &args)
}

/// The localized sentence for one typed refusal of a UI provider; its technical
/// values (a library path, a version) are arguments, never prose.
pub fn ui_unavailable_text(localizer: &Localizer, reason: &UiUnavailableReason) -> String {
    let mut args = FluentArgs::new();
    let id = match reason {
        UiUnavailableReason::NotCompiled => message_ids::UI_UNAVAILABLE_NOT_COMPILED,
        UiUnavailableReason::NoDisplay => message_ids::UI_UNAVAILABLE_NO_DISPLAY,
        UiUnavailableReason::Provider {
            reason_id,
            args: pairs,
            ..
        } => {
            for (name, value) in pairs {
                args.set(*name, value.as_str());
            }
            *reason_id
        }
        UiUnavailableReason::PluginMissing { path } => {
            args.set("path", path.as_str());
            message_ids::UI_UNAVAILABLE_PLUGIN_MISSING
        }
        UiUnavailableReason::PluginCannotLoad { path, error } => {
            args.set("path", path.as_str());
            let error = if matches!(
                error.as_str(),
                UI_PLUGIN_ENTRY_NO_HEADER
                    | UI_PLUGIN_ENTRY_UNALIGNED_HEADER
                    | UI_PLUGIN_ENTRY_INVALID_FACTORIES
            ) {
                localizer.text(error)
            } else {
                error.clone()
            };
            args.set("error", error);
            message_ids::UI_UNAVAILABLE_PLUGIN_CANNOT_LOAD
        }
        UiUnavailableReason::PluginMismatch {
            path,
            expected,
            found,
        } => {
            args.set("path", path.as_str());
            args.set("expected", expected.as_str());
            args.set("found", found.as_str());
            message_ids::UI_UNAVAILABLE_PLUGIN_MISMATCH
        }
        UiUnavailableReason::PluginUnsafeLocation { path, fault } => {
            args.set("path", path.as_str());
            args.set("fault", fault.token());
            message_ids::UI_UNAVAILABLE_PLUGIN_UNSAFE
        }
        UiUnavailableReason::NotTheDesktopToolkit { desktop } if desktop.is_empty() => {
            message_ids::UI_UNAVAILABLE_NOT_DESKTOP_TOOLKIT_UNNAMED
        }
        UiUnavailableReason::NotTheDesktopToolkit { desktop } => {
            args.set("desktop", desktop.as_str());
            message_ids::UI_UNAVAILABLE_NOT_DESKTOP_TOOLKIT
        }
    };
    localizer.text_with(id, &args)
}

/// The providers a selection passed over, each with its reason: `gtk: …; adwaita: …`.
pub(crate) fn ui_reasons_text(
    localizer: &Localizer,
    reasons: &[(UiProviderId, UiUnavailableReason)],
) -> String {
    reasons
        .iter()
        .map(|(id, reason)| format!("{id}: {}", ui_unavailable_text(localizer, reason)))
        .collect::<Vec<_>>()
        .join("; ")
}
