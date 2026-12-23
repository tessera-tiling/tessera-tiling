// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_app::{
    AppError, degraded_reason_text, message_ids, ui_unavailable_text, unsupported_reason_text,
};
use tessera_i18n::{
    Localizer, UI_PLUGIN_ENTRY_INVALID_FACTORIES, UI_PLUGIN_ENTRY_NO_HEADER,
    UI_PLUGIN_ENTRY_UNALIGNED_HEADER,
};
use tessera_ui::provider::{UiProviderId, UiUnavailableReason};

/// A typed refusal carries its technical values into the sentence, in every locale.
#[test]
fn typed_reasons_carry_their_values_in_both_locales() {
    use tessera_backend::UnsupportedReason as Unsupported;
    let (en, pt) = (
        Localizer::with_locale("en"),
        Localizer::with_locale("pt-BR"),
    );
    let operation = tessera_backend::BackendOperation::WindowMove;
    let unsupported = [
        Unsupported::OutputNotConnected { output: 7 },
        Unsupported::AttributeNotSettable {
            attribute: "AXSize",
        },
        Unsupported::PlatformCallUnsupported {
            call: "set_size",
            code: -25205,
        },
    ];
    let values = ["7", "AXSize", "-25205"];
    for (reason, value) in unsupported.iter().zip(values) {
        for localizer in [&en, &pt] {
            let text = unsupported_reason_text(localizer, operation, reason);
            assert!(text.contains(value), "{reason:?}: {text}");
            assert!(!text.contains("error-app-unsupported"), "{text}");
        }
    }

    let degraded = degraded_reason_text(&pt, &tessera_backend::DegradedReason::PhysicalOutputsOnly);
    assert!(degraded.contains("monitores físicos"), "{degraded}");

    let refused = UiUnavailableReason::PluginMismatch {
        path: "/usr/lib/tessera/libx.so".to_owned(),
        expected: "abi 1".to_owned(),
        found: "abi 2".to_owned(),
    };
    let text = ui_unavailable_text(&pt, &refused);
    for value in ["/usr/lib/tessera/libx.so", "abi 1", "abi 2"] {
        assert!(text.contains(value), "{text}");
    }
}

#[test]
fn plugin_entry_refusals_are_localized() {
    let ids = [
        UI_PLUGIN_ENTRY_NO_HEADER,
        UI_PLUGIN_ENTRY_UNALIGNED_HEADER,
        UI_PLUGIN_ENTRY_INVALID_FACTORIES,
    ];
    for localizer in [
        Localizer::with_locale("en"),
        Localizer::with_locale("pt-BR"),
    ] {
        for id in ids {
            let refusal = UiUnavailableReason::PluginCannotLoad {
                path: "/plugins/ui.so".to_owned(),
                error: id.to_owned(),
            };
            let text = ui_unavailable_text(&localizer, &refusal);
            assert!(text.contains(&localizer.text(id)), "{id}: {text}");
            assert!(!text.contains(id), "{id}: {text}");
        }
    }
}

/// One typed reason, the catalog id it must render, and the arguments that id takes.
type Row<R> = (R, tessera_i18n::Message, Vec<(&'static str, String)>);

fn pair(name: &'static str, value: &str) -> (&'static str, String) {
    (name, value.to_owned())
}

/// Every row renders exactly its own catalog id in both locales, and the rows reach
/// every variant: `slot` is a `match` without a wildcard, so a new variant fails
/// compilation here until it is given a slot and a row.
fn assert_maps_to_ids<R: std::fmt::Debug>(
    rows: impl Fn(&Localizer) -> Vec<Row<R>>,
    slot: fn(&R) -> usize,
    variants: usize,
    render: impl Fn(&Localizer, &R) -> String,
) {
    let mut reached = std::collections::BTreeSet::new();
    for localizer in [
        Localizer::with_locale("en"),
        Localizer::with_locale("pt-BR"),
    ] {
        for (reason, id, pairs) in rows(&localizer) {
            assert_eq!(
                render(&localizer, &reason),
                localizer.text_with_pairs(id, &pairs),
                "{reason:?} must render {id}"
            );
            reached.insert(slot(&reason));
        }
    }
    assert_eq!(reached.len(), variants, "a variant has no row");
}

/// Swapping two ids in a `match` of this module must fail here, not pass unseen.
#[test]
fn every_typed_reason_maps_to_its_message_id() {
    use tessera_backend::{
        BackendOperation, DegradedReason as Degraded, DiagnosticCode, IntegrationKind,
        UnsupportedReason as Unsupported,
    };
    use tessera_ui::provider::LocationFault;

    let operation = BackendOperation::WindowMove;
    assert_maps_to_ids(
        |localizer| {
            let nested = localizer.text(AppError::operation_diagnostic_message_id(
                DiagnosticCode::RequestFailed,
            ));
            vec![
                (
                    Unsupported::NotImplemented,
                    message_ids::UNSUPPORTED_NOT_IMPLEMENTED,
                    vec![pair("operation", &operation.to_string())],
                ),
                (
                    Unsupported::InspectionSessionReadOnly,
                    message_ids::UNSUPPORTED_INSPECTION_READ_ONLY,
                    vec![],
                ),
                (
                    Unsupported::OutputNotConnected { output: 7 },
                    message_ids::UNSUPPORTED_OUTPUT_NOT_CONNECTED,
                    vec![pair("output", "7")],
                ),
                (
                    Unsupported::UndocumentedInterfaceRequired,
                    message_ids::UNSUPPORTED_UNDOCUMENTED_COM,
                    vec![],
                ),
                (
                    Unsupported::PermissionRequired,
                    message_ids::UNSUPPORTED_PERMISSION_REQUIRED,
                    vec![],
                ),
                (
                    Unsupported::NoPublicMaximizeApi,
                    message_ids::UNSUPPORTED_NO_PUBLIC_MAXIMIZE_API,
                    vec![],
                ),
                (
                    Unsupported::NoPublicWorkspaceApi,
                    message_ids::UNSUPPORTED_NO_PUBLIC_WORKSPACE_API,
                    vec![],
                ),
                (
                    Unsupported::AttributeNotSettable {
                        attribute: "AXSize",
                    },
                    message_ids::UNSUPPORTED_ATTRIBUTE_NOT_SETTABLE,
                    vec![pair("attribute", "AXSize")],
                ),
                (
                    Unsupported::AttributeUnsupported {
                        attribute: "AXSize",
                    },
                    message_ids::UNSUPPORTED_ATTRIBUTE_UNSUPPORTED,
                    vec![pair("attribute", "AXSize")],
                ),
                (
                    Unsupported::PlatformCallUnsupported {
                        call: "set_size",
                        code: -25205,
                    },
                    message_ids::UNSUPPORTED_PLATFORM_CALL,
                    vec![pair("call", "set_size"), pair("code", "-25205")],
                ),
                (
                    Unsupported::NotApplied {
                        reason: DiagnosticCode::RequestFailed,
                    },
                    message_ids::UNSUPPORTED_NOT_APPLIED,
                    vec![pair("reason", &nested)],
                ),
            ]
        },
        |reason| match reason {
            Unsupported::NotImplemented => 0,
            Unsupported::InspectionSessionReadOnly => 1,
            Unsupported::OutputNotConnected { .. } => 2,
            Unsupported::UndocumentedInterfaceRequired => 3,
            Unsupported::PermissionRequired => 4,
            Unsupported::NoPublicMaximizeApi => 5,
            Unsupported::NoPublicWorkspaceApi => 6,
            Unsupported::AttributeNotSettable { .. } => 7,
            Unsupported::AttributeUnsupported { .. } => 8,
            Unsupported::PlatformCallUnsupported { .. } => 9,
            Unsupported::NotApplied { .. } => 10,
        },
        11,
        |localizer, reason| unsupported_reason_text(localizer, operation, reason),
    );

    assert_maps_to_ids(
        |_| {
            vec![
                (
                    Degraded::PhysicalOutputsOnly,
                    message_ids::DEGRADED_PHYSICAL_OUTPUTS,
                    vec![],
                ),
                (
                    Degraded::ShortcutInventoryUnreadable,
                    message_ids::DEGRADED_SHORTCUT_INVENTORY,
                    vec![],
                ),
                (
                    Degraded::InputControlPermissionMissing,
                    message_ids::DEGRADED_ACCESSIBILITY_PERMISSION,
                    vec![],
                ),
                (
                    Degraded::DragDropPolled,
                    message_ids::DEGRADED_DRAG_DROP_POLLED,
                    vec![],
                ),
                (
                    Degraded::IntegrationDrifted {
                        kind: IntegrationKind::CompositorScript,
                    },
                    message_ids::DEGRADED_KWIN_SCRIPT_DRIFTED,
                    vec![],
                ),
                (
                    Degraded::IntegrationDrifted {
                        kind: IntegrationKind::ShellExtension,
                    },
                    message_ids::DEGRADED_GNOME_EXTENSION_DRIFTED,
                    vec![],
                ),
            ]
        },
        |reason| match reason {
            Degraded::PhysicalOutputsOnly => 0,
            Degraded::ShortcutInventoryUnreadable => 1,
            Degraded::InputControlPermissionMissing => 2,
            Degraded::DragDropPolled => 3,
            Degraded::IntegrationDrifted {
                kind: IntegrationKind::CompositorScript,
            } => 4,
            Degraded::IntegrationDrifted {
                kind: IntegrationKind::ShellExtension,
            } => 5,
        },
        6,
        degraded_reason_text,
    );

    let path = || "/usr/lib/tessera/libx.so".to_owned();
    assert_maps_to_ids(
        |_| {
            vec![
                (
                    UiUnavailableReason::NotCompiled,
                    message_ids::UI_UNAVAILABLE_NOT_COMPILED,
                    vec![],
                ),
                (
                    UiUnavailableReason::NoDisplay,
                    message_ids::UI_UNAVAILABLE_NO_DISPLAY,
                    vec![],
                ),
                (
                    UiUnavailableReason::Provider {
                        provider: UiProviderId::GTK,
                        reason_id: message_ids::UI_UNAVAILABLE_PLUGIN_MISSING,
                        args: vec![pair("path", "/p")],
                    },
                    message_ids::UI_UNAVAILABLE_PLUGIN_MISSING,
                    vec![pair("path", "/p")],
                ),
                (
                    UiUnavailableReason::PluginMissing { path: path() },
                    message_ids::UI_UNAVAILABLE_PLUGIN_MISSING,
                    vec![pair("path", &path())],
                ),
                (
                    UiUnavailableReason::PluginCannotLoad {
                        path: path(),
                        error: "no such symbol".to_owned(),
                    },
                    message_ids::UI_UNAVAILABLE_PLUGIN_CANNOT_LOAD,
                    vec![pair("path", &path()), pair("error", "no such symbol")],
                ),
                (
                    UiUnavailableReason::PluginMismatch {
                        path: path(),
                        expected: "abi 1".to_owned(),
                        found: "abi 2".to_owned(),
                    },
                    message_ids::UI_UNAVAILABLE_PLUGIN_MISMATCH,
                    vec![
                        pair("path", &path()),
                        pair("expected", "abi 1"),
                        pair("found", "abi 2"),
                    ],
                ),
                (
                    UiUnavailableReason::PluginUnsafeLocation {
                        path: path(),
                        fault: LocationFault::ForeignOwner,
                    },
                    message_ids::UI_UNAVAILABLE_PLUGIN_UNSAFE,
                    vec![
                        pair("path", &path()),
                        pair("fault", LocationFault::ForeignOwner.token()),
                    ],
                ),
                (
                    UiUnavailableReason::NotTheDesktopToolkit {
                        desktop: String::new(),
                    },
                    message_ids::UI_UNAVAILABLE_NOT_DESKTOP_TOOLKIT_UNNAMED,
                    vec![],
                ),
                (
                    UiUnavailableReason::NotTheDesktopToolkit {
                        desktop: "KDE".to_owned(),
                    },
                    message_ids::UI_UNAVAILABLE_NOT_DESKTOP_TOOLKIT,
                    vec![pair("desktop", "KDE")],
                ),
            ]
        },
        |reason| match reason {
            UiUnavailableReason::NotCompiled => 0,
            UiUnavailableReason::NoDisplay => 1,
            UiUnavailableReason::Provider { .. } => 2,
            UiUnavailableReason::PluginMissing { .. } => 3,
            UiUnavailableReason::PluginCannotLoad { .. } => 4,
            UiUnavailableReason::PluginMismatch { .. } => 5,
            UiUnavailableReason::PluginUnsafeLocation { .. } => 6,
            UiUnavailableReason::NotTheDesktopToolkit { .. } => 7,
        },
        8,
        ui_unavailable_text,
    );
}
