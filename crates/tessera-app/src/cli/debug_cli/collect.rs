// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads what the dump reports: the configuration the controller would load
//! and the window system, through the backend-neutral inspection facet.

use std::path::{Path, PathBuf};

use tessera_backend::{
    AppDebugInfo, BackendError, CapabilityReport, EnvironmentDebugInfo, InspectionFacet,
    OperationSet, WindowDebugInfo,
};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_config::{AppConfig, ConfigOverrides, ConfigSelection, load_native_config};
use tessera_core::rules::WindowRuleSet;
use tessera_core::{ArrangementMode, TilingScope};

use super::{
    ConfigStatus, DebugInfoReport, InspectionFailure, InspectionRead, UiPluginDebugInfo, UiRefusal,
};
use crate::AppError;
use crate::platform::SessionEnvironment;
use tessera_i18n::Localizer;
use tessera_settings::UiStyle;

/// Gathers the `--debug-info` report from the live session.
pub fn collect_debug_info(
    include_apps: bool,
    platform: Option<tessera_ui::Platform>,
) -> Result<DebugInfoReport, AppError> {
    let variables = SessionEnvironment::from_process();
    let session = inspection_session(&variables);
    collect_debug_info_with_session(include_apps, platform, variables, session)
}

fn collect_debug_info_with_session(
    include_apps: bool,
    platform: Option<tessera_ui::Platform>,
    variables: SessionEnvironment,
    session: Result<tessera_backend::BackendSession, AppError>,
) -> Result<DebugInfoReport, AppError> {
    let (config_path, config_status, rules, locale, ui_style) = inspect_config();
    // A backend that fails to start must not kill the whole dump: the report
    // still carries its capability lines (every operation unavailable, each
    // named), with the inventory fields left empty. Mirrors
    // `open_windows_model`, where an un-inspectable backend degrades instead of
    // reading as an empty desktop. The failure itself is named in the report.
    let reports_mouse_resize = session
        .as_ref()
        .is_ok_and(|backend| backend.reports_mouse_resize());
    let (inspection, capabilities, backend_experimental, hidden_controls) = match session {
        Ok(session) => {
            let inspection = read_inspection(session.inspection(), &rules, include_apps, locale);
            let hidden_controls = crate::wiring::unavailable_controls(
                &session,
                &Localizer::with_locale(locale),
                crate::platform::in_flatpak_sandbox(),
                platform,
            );
            (
                inspection,
                session.capabilities().clone(),
                session.support_tier().is_experimental(),
                hidden_controls,
            )
        }
        Err(error) => (
            Inspection {
                environment: EnvironmentDebugInfo::default(),
                windows: Vec::new(),
                apps: include_apps.then(Vec::new),
                failures: vec![InspectionFailure {
                    read: InspectionRead::Inspection,
                    error: error.render(&Localizer::with_locale(locale)),
                }],
            },
            CapabilityReport::from_operations(OperationSet::empty()),
            false,
            std::collections::BTreeMap::<String, String>::new(),
        ),
    };
    // After the preview: loading the plugins is part of building the registry.
    let ui = ui_status(locale, crate::platform::preview_ui(ui_style));

    Ok(DebugInfoReport {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        locale: locale.to_owned(),
        desktop: variables.desktop,
        session_type: variables.session_type,
        display: variables.display,
        host: crate::platform::host_facts(),
        config_path,
        config_status,
        // A fresh session's defaults: the headless dump has no controller to
        // ask, and these two values have no configuration key yet.
        scope: TilingScope::default(),
        arrangement: ArrangementMode::default(),
        environment: inspection.environment,
        windows: inspection.windows,
        apps: inspection.apps,
        inspection_failures: inspection.failures,
        capabilities,
        reports_mouse_resize,
        backend_experimental,
        ui,
        ui_plugins: crate::platform::loaded_ui_plugins()
            .into_iter()
            .map(|(path, providers)| UiPluginDebugInfo { path, providers })
            .collect(),
        hidden_controls,
    })
}

/// The conciliator's view as the running daemon reports it over the control
/// socket in `runtime_dir`, so the CLI has no second data path. `None` when no
/// daemon answers or the answer is not a view.
pub fn read_conciliator(runtime_dir: &Path) -> Option<serde_json::Value> {
    let mut view = crate::platform::send_control_request_in(
        runtime_dir,
        tessera_control::Request::Read(tessera_control::ReadRequest::ReadReconciliation),
    )
    .ok()?
    .body?;
    let fields = view.as_object_mut()?;
    // The envelope the control port adds to every answer is not the conciliator's.
    fields.remove("ok");
    fields.remove("pid");
    fields.contains_key("orders").then_some(view)
}

/// What the dump read from the window system, and the failures among the reads.
struct Inspection {
    environment: EnvironmentDebugInfo,
    windows: Vec<WindowDebugInfo>,
    apps: Option<Vec<AppDebugInfo>>,
    /// Every read that failed, named: the dump reports them instead of showing
    /// an empty inventory that reads like a healthy session.
    failures: Vec<InspectionFailure>,
}

/// Reads the window system through the inspection facet, naming every read
/// that failed instead of hiding it behind an empty inventory.
fn read_inspection(
    inspection: Result<&dyn InspectionFacet, BackendError>,
    rules: &WindowRuleSet,
    include_apps: bool,
    locale: &str,
) -> Inspection {
    let mut failures = Vec::new();
    let (environment, windows, apps) = match inspection {
        Ok(facet) => {
            let environment = settle(
                &mut failures,
                locale,
                InspectionRead::Environment,
                facet.environment(),
                EnvironmentDebugInfo::default(),
            );
            let windows = settle(
                &mut failures,
                locale,
                InspectionRead::Windows,
                facet.windows(
                    InspectionRequest {
                        scope: InspectionScope::ManagedOnly,
                        titles: TitleVisibility::Redacted,
                    },
                    rules,
                ),
                Vec::new(),
            );
            let apps = include_apps.then(|| {
                settle(
                    &mut failures,
                    locale,
                    InspectionRead::Apps,
                    facet.apps(InspectionScope::All, rules),
                    Vec::new(),
                )
            });
            (environment, windows, apps)
        }
        Err(error) => {
            push_failure(&mut failures, locale, InspectionRead::Inspection, &error);
            (
                EnvironmentDebugInfo::default(),
                Vec::new(),
                include_apps.then(Vec::new),
            )
        }
    };
    Inspection {
        environment,
        windows,
        apps,
        failures,
    }
}

/// The read's value, or `fallback` with the failure named in the report.
fn settle<T>(
    failures: &mut Vec<InspectionFailure>,
    locale: &str,
    read: InspectionRead,
    result: Result<T, BackendError>,
    fallback: T,
) -> T {
    result.unwrap_or_else(|error| {
        push_failure(failures, locale, read, &error);
        fallback
    })
}

fn push_failure(
    failures: &mut Vec<InspectionFailure>,
    locale: &str,
    read: InspectionRead,
    error: &BackendError,
) {
    failures.push(InspectionFailure {
        read,
        error: failure_text(locale, error),
    });
}

/// The failure of an inspection read, in the report's language: the id the
/// backend error maps to, rendered from the catalog.
fn failure_text(locale: &str, error: &BackendError) -> String {
    AppError::backend_operation(error).render(&Localizer::with_locale(locale))
}

/// The report's UI-provider field: a refusal is rendered in the report's
/// language, never as the raw message id.
pub fn ui_status(
    locale: &str,
    preview: Result<tessera_ui::UiChoice, AppError>,
) -> Result<tessera_ui::UiChoice, UiRefusal> {
    preview.map_err(|error| render_ui_error(locale, &error))
}

/// Renders a UI preview failure for `--debug-info` in the report's language.
pub fn render_ui_error(locale: &str, error: &AppError) -> UiRefusal {
    let localizer = tessera_i18n::Localizer::with_locale(locale);
    UiRefusal(error.render(&localizer))
}

/// Opens the read-only inspection session of the session's backend.
///
/// The dump never takes a window-manager role: it only reads the window
/// system, so it works even where no window manager owns the display. A
/// backend that is reached through an extension (GNOME) is dialed first, as
/// the controller does, or the report would describe an unconnected backend
/// with every operation unavailable.
pub(super) fn inspection_session(
    variables: &SessionEnvironment,
) -> Result<tessera_backend::BackendSession, AppError> {
    crate::platform::connect_integrations_for(variables.backend_facts())?;
    crate::platform::backend_registry_for(variables.backend_facts())?
        .select_inspection()
        .map_err(AppError::backend_start)
}

/// Loads the window rules of the active configuration, falling back to the
/// defaults when it is missing or unusable (the dump reports why separately).
pub(super) fn load_rules() -> WindowRuleSet {
    inspect_config().2
}

/// The configuration the controller would read: its path, status, window
/// rules, language and UI style. Nothing is created on disk.
pub(super) fn inspect_config() -> (
    Option<PathBuf>,
    ConfigStatus,
    WindowRuleSet,
    &'static str,
    UiStyle,
) {
    let links = crate::platform::locale_env();
    match crate::platform::dirs().and_then(|dirs| dirs.config_file()) {
        Ok(native) => classify_config(&native, &links),
        Err(_) => (
            None,
            ConfigStatus::Missing,
            WindowRuleSet::default(),
            default_locale(&links),
            UiStyle::default(),
        ),
    }
}

/// The language the controller would speak without a readable configuration:
/// the defaults, so the environment alone.
fn default_locale(links: &tessera_i18n::LocaleEnv) -> &'static str {
    crate::configured_locale(&AppConfig::default(), links)
}

/// What the controller finds from its native path `native`: the file it
/// selects (`native` itself when none exists), its status, its window rules,
/// the language the controller speaks with it, and its UI style.
pub(super) fn classify_config(
    native: &Path,
    links: &tessera_i18n::LocaleEnv,
) -> (
    Option<PathBuf>,
    ConfigStatus,
    WindowRuleSet,
    &'static str,
    UiStyle,
) {
    let selection = load_native_config(native, &ConfigOverrides::default())
        .map_err(|error| AppError::config_error(&error));
    match selection {
        Ok(ConfigSelection {
            source: Some(source),
            config,
            diagnostics,
        }) => (
            Some(source),
            ConfigStatus::Loaded {
                diagnostics: diagnostics.len(),
            },
            config.rule_set(),
            crate::configured_locale(&config, links),
            crate::platform::configured_ui_style(&config),
        ),
        Ok(ConfigSelection { source: None, .. }) => (
            Some(native.to_path_buf()),
            ConfigStatus::Missing,
            WindowRuleSet::default(),
            default_locale(links),
            UiStyle::default(),
        ),
        Err(error) => {
            let locale = default_locale(links);
            (
                Some(native.to_path_buf()),
                ConfigStatus::Invalid(error.render(&Localizer::with_locale(locale))),
                WindowRuleSet::default(),
                locale,
                UiStyle::default(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_backend::{BackendOperation, UnsupportedReason};
    use tessera_backend_test_support::inspection::FailingInspectionFacet as FailingFacet;

    /// Every failed read is named, in the report's language: an empty
    /// inventory never stands in for a failure.
    #[test]
    fn every_failed_inspection_read_is_named() {
        let read = read_inspection(Ok(&FailingFacet), &WindowRuleSet::default(), true, "en");

        let reads: Vec<&str> = read
            .failures
            .iter()
            .map(|failure| failure.read.key())
            .collect();
        assert_eq!(reads, ["environment", "windows", "apps"], "{reads:?}");
        for failure in &read.failures {
            assert!(!failure.error.is_empty());
            let text = &failure.error;
            assert!(
                !text.contains("error-app-"),
                "the raw id must not reach the dump: {text}"
            );
        }
        // The inventory stays empty, but the report says why.
        assert!(read.windows.is_empty());
        assert_eq!(read.apps, Some(Vec::new()));
        assert_eq!(read.environment, EnvironmentDebugInfo::default());
    }

    /// The failure speaks the report's language, not the backend's English.
    #[test]
    fn a_failed_read_is_worded_in_the_report_language() {
        let english = read_inspection(Ok(&FailingFacet), &WindowRuleSet::default(), true, "en");
        let portuguese =
            read_inspection(Ok(&FailingFacet), &WindowRuleSet::default(), true, "pt-BR");

        assert_ne!(
            english.failures[0].error, portuguese.failures[0].error,
            "the failure must not be English in every locale"
        );
    }

    /// A backend without the inspection facet names that failure too, and the
    /// rest of the dump stays whole.
    #[test]
    fn a_backend_without_the_inspection_facet_names_the_failure() {
        let error = BackendError::UnsupportedOperation {
            operation: BackendOperation::WindowInspect,
            reason: UnsupportedReason::NotImplemented,
        };

        let read = read_inspection(Err(error), &WindowRuleSet::default(), true, "en");

        assert_eq!(read.failures.len(), 1);
        assert_eq!(read.failures[0].read, InspectionRead::Inspection);
        assert!(
            read.failures[0].error.contains("window_inspect"),
            "{}",
            read.failures[0].error
        );
        assert_eq!(read.apps, Some(Vec::new()));
    }

    /// The macOS backend's `--debug-info` read over the fake AX client, on every host.
    #[test]
    fn the_macos_backend_inspects_through_the_mock_ax_client() {
        use std::sync::Arc;
        use tessera_backend::{BackendRegistry, BackendSlug};
        use tessera_backend_macos::MacOsAxFactory;
        use tessera_backend_macos::mock::MockAxClient;

        let factory = Box::leak(Box::new(MacOsAxFactory::new(Arc::new(MockAxClient::new()))));
        let session = BackendRegistry::new()
            .register(factory)
            .select_inspection()
            .expect("inspection session over the mock client");

        let read = read_inspection(session.inspection(), &WindowRuleSet::default(), true, "en");

        assert_eq!(session.id(), BackendSlug::new("macos"));
        assert!(read.failures.is_empty(), "{:?}", read.failures);
        assert!(read.apps.is_some());
    }

    /// A backend that fails to start still reports: the startup failure is named, with
    /// capabilities present and every operation unavailable.
    #[test]
    fn a_failed_backend_startup_keeps_the_debug_info_report_available() {
        let report = collect_debug_info_with_session(
            true,
            tessera_ui::Platform::from_os(std::env::consts::OS),
            SessionEnvironment::default(),
            Err(AppError::backend_start("probe failed")),
        )
        .expect("a backend startup failure must not discard the diagnostic report");

        let text = super::super::render_debug_info(&report, false);
        assert!(text.contains("capabilities:"), "{text}");
        assert!(text.contains("unavailable-operations:"), "{text}");
        assert_eq!(report.inspection_failures.len(), 1);
        assert_eq!(
            report.inspection_failures[0].read,
            InspectionRead::Inspection
        );
        assert!(report.inspection_failures[0].error.contains("probe failed"));
        assert!(!report.capabilities.unavailable().is_empty());
        assert!(report.hidden_controls.is_empty());
    }
    /// `classify_config` reads the file once, so a later edit on disk cannot
    /// split `locale`, `rules`, and `ui_style` across two reads.
    #[test]
    fn classify_config_reads_locale_rules_and_ui_style_in_one_pass() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, "ui-style: gtk\nlanguage: pt-BR\n").unwrap();

        let (_, status, _, locale, ui_style) =
            classify_config(&path, &tessera_i18n::LocaleEnv::default());

        std::fs::write(&path, "ui-style: qt\nlanguage: fr\n").unwrap();

        assert!(matches!(status, ConfigStatus::Loaded { diagnostics: 0 }));
        assert_eq!(locale, "pt-BR");
        assert_eq!(ui_style.as_str(), "gtk");
    }
}
