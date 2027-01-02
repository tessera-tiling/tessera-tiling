// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform seams: the window-manager backend, the UI provider, and the
//! desktop services.
//!
//! [`backend_registry`] is the single place the window-manager backend is
//! chosen, from the facts of the running session; a session no compiled-in
//! backend serves gets an explicit unsupported error.
//!
//! [`ui_registry`] registers the UI providers (AppKit and Win32 compiled in; on Linux only
//! the ones the plugin libraries bring at run time), and
//! [`select_ui`] picks the one of this process from the session facts, the
//! `TESSERA_UI` override (the only environment variable it reads) and the
//! `ui-style` preference, which `TESSERA_UI` outranks. Unlike the
//! backend, a provider that cannot serve hands over to the next one: the
//! toolkit changes how Tessera looks, not what it tiles.
//!
//! Starting with the session is a desktop service, not a window-manager one: the XDG
//! autostart entry plus a systemd user unit serve every Linux desktop, while another
//! platform needs its own implementation. The controller reaches it only through
//! [`AutostartProvider`](tessera_ui::autostart::AutostartProvider);
//! [`autostart_provider`] is the single place a provider is chosen. A platform without one
//! gets an `AutostartError::Unsupported`, never a silent no-op. It is chosen by operating
//! system only, not by the session gate: it works on any Linux desktop, and `tessera service`
//! must still manage the unit from a terminal with no graphical session; the controller
//! itself never reaches it on an unsupported session because [`backend_registry`] fails
//! first. The tray and the system notification belong to the UI provider
//! (`tessera_ui::ApplicationHandle::create_tray`); [`tray_backend`] only offers it the
//! one tray the root alone can reach.

// The one place the environment is read; every other module receives the value.
#![allow(clippy::disallowed_methods)]

pub use tessera_backend::SessionFacts;

pub(crate) use control::ControlPort;
#[cfg(any(target_os = "linux", windows))]
pub(crate) use control::request_open_preferences;
pub use control::{ControlReply, send_control_request, send_control_request_in};
pub use desktop::{autostart_provider, tray_backend};
pub use files::{directory_identity, flush_directory, is_listed, open_regular_file};
pub use relaunch::{relaunch, relaunch_marked, relaunch_target, restarted_after_loss};
pub use service_manager::{notify_service_manager, service_watchdog_interval, supervised};
pub use signals::SignalSource;
pub(crate) use sync_folder::{computer_name, sync_system};
pub use sync_folder::{file_names, machine_id_bits, validate_sync_folder};
pub(crate) use wake::{DescriptorWatch, watch_readable};
pub use wake::{LoopWaker, WakeFd, WakeReceiver, wake_channel};

/// The Notification Center backend, opening its settings pane through the desktop opener.
#[cfg(target_os = "macos")]
fn notification_backend() -> tessera_ui_platform_macos::notification::UserNotificationCenterBackend
{
    tessera_ui_platform_macos::notification::UserNotificationCenterBackend::new(
        std::sync::Arc::new(opener::SystemOpener),
    )
}

pub(crate) fn request_notification_access() {
    #[cfg(target_os = "macos")]
    {
        use tessera_ui::NativeNotificationBackend as _;
        notification_backend().request_access();
    }
}

/// What the user allowed for system notifications; only macOS asks.
#[cfg(target_os = "macos")]
pub fn notification_access() -> tessera_ui::NotificationAccess {
    use tessera_ui::NativeNotificationBackend as _;
    notification_backend().access()
}

/// What the user allowed for system notifications; only macOS asks.
#[cfg(not(target_os = "macos"))]
pub fn notification_access() -> tessera_ui::NotificationAccess {
    tessera_ui::NotificationAccess::NotApplicable
}

/// Whether `backend` runs without a permission it needs, read live from its factory.
pub fn permission_missing(backend: tessera_backend::BackendSlug) -> bool {
    let status = native::Native::compiled_backends().permission_status_for(backend);
    permission_missing_status(status)
}

fn permission_missing_status(status: tessera_backend::PermissionStatus) -> bool {
    status == tessera_backend::PermissionStatus::Missing
}

/// Whether the process runs in a Flatpak sandbox; only Linux has them.
#[cfg(target_os = "linux")]
pub fn in_flatpak_sandbox() -> bool {
    tessera_ui_platform_freedesktop::running_in_flatpak_sandbox()
}

/// Whether the process runs in a Flatpak sandbox; only Linux has them.
#[cfg(not(target_os = "linux"))]
pub fn in_flatpak_sandbox() -> bool {
    false
}

/// Native operating-system session facts from the registered backend.
pub fn native_session_facts() -> Option<tessera_backend::NativeSessionFacts> {
    backend_registry().ok()?.native_session_facts()
}

/// The Settings pane that holds the window-control grant on the running macOS.
pub fn permission_pane() -> tessera_ui::preferences::pages::permission::PermissionPane {
    match native_session_facts() {
        Some(tessera_backend::NativeSessionFacts::MacosAqua { major, minor, .. }) => {
            tessera_ui::preferences::pages::permission::PermissionPane::for_macos(major, minor)
        }
        _ => tessera_ui::preferences::pages::permission::PermissionPane::default(),
    }
}

/// The native session when XDG variables do not name it.
pub fn native_session_kind() -> tessera_ui::preferences::SessionKind {
    match native_session_facts() {
        Some(tessera_backend::NativeSessionFacts::MacosAqua { major, .. }) => {
            tessera_ui::preferences::SessionKind::MacosAqua { major }
        }
        Some(tessera_backend::NativeSessionFacts::Windows { major }) => {
            tessera_ui::preferences::SessionKind::Windows { major }
        }
        None => tessera_ui::preferences::SessionKind::Unreported,
    }
}

/// What opens folders and web addresses in the desktop's default handlers, handed to the UI
/// providers so their links go through the port.
pub(crate) fn opener() -> std::rc::Rc<dyn tessera_ui::Opener> {
    std::rc::Rc::new(opener::SystemOpener)
}

// The platform-specific adapter is selected here, not by the caller.
mod opener;

/// The native fatal-start dialog, consulting `handle.fatal_alert()` first and
/// falling back to [`fatal_alert`] when the provider supplies none.
pub(crate) fn fatal_alert_for<'a>(
    handle: Option<&'a tessera_ui::ApplicationHandle>,
) -> Option<Box<dyn tessera_ui::FatalAlert + 'a>> {
    if let Some(alert) = handle.and_then(tessera_ui::ApplicationHandle::fatal_alert) {
        return Some(Box::new(BorrowedFatalAlert(alert)));
    }
    fatal_alert().map(|alert| alert as Box<dyn tessera_ui::FatalAlert + 'a>)
}

struct BorrowedFatalAlert<'a>(&'a dyn tessera_ui::FatalAlert);

impl tessera_ui::FatalAlert for BorrowedFatalAlert<'_> {
    fn show_fatal_alert(
        &self,
        title: &str,
        message: &str,
    ) -> Result<(), tessera_ui::FatalAlertError> {
        self.0.show_fatal_alert(title, message)
    }
}

/// The native fatal-start dialog, when this platform has one.
fn fatal_alert() -> Option<Box<dyn tessera_ui::FatalAlert>> {
    #[cfg(target_os = "macos")]
    {
        Some(Box::new(NativeFatalAlert))
    }
    #[cfg(windows)]
    {
        Some(Box::new(NativeFatalAlert))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        None
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn fatal_alert_title_id() -> &'static str {
    "ui-macos-fatal-title"
}
#[cfg(windows)]
pub(crate) fn fatal_alert_title_id() -> &'static str {
    "ui-windows-fatal-title"
}
#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) fn fatal_alert_title_id() -> &'static str {
    "ui-macos-fatal-title"
}

#[cfg(target_os = "macos")]
struct NativeFatalAlert;

#[cfg(windows)]
struct NativeFatalAlert;
#[cfg(target_os = "macos")]
impl tessera_ui::FatalAlert for NativeFatalAlert {
    fn show_fatal_alert(
        &self,
        title: &str,
        message: &str,
    ) -> Result<(), tessera_ui::FatalAlertError> {
        tessera_ui_platform_macos::app_menu::show_fatal_alert(title, message)
    }
}
#[cfg(windows)]
impl tessera_ui::FatalAlert for NativeFatalAlert {
    fn show_fatal_alert(
        &self,
        title: &str,
        message: &str,
    ) -> Result<(), tessera_ui::FatalAlertError> {
        tessera_ui_platform_windows::show_fatal_alert(title, message)
    }
}

/// Opens the system's notification settings; only macOS has the pane.
#[cfg(target_os = "macos")]
pub fn open_notification_settings() -> Result<(), tessera_ui::NotificationError> {
    use tessera_ui::NativeNotificationBackend as _;
    notification_backend().open_settings()
}

/// Opens the system's notification settings; only macOS has the pane.
#[cfg(not(target_os = "macos"))]
pub fn open_notification_settings() -> Result<(), tessera_ui::NotificationError> {
    Err(tessera_ui::NotificationError::UnsupportedPlatform)
}
pub use dirs::{
    BaseDirs, ConfigMigration, PlatformDirError, PlatformDirs, dirs, layout_kept_in_both,
    migrate_config_dir, use_session_folders,
};
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) use entry::service_io_failure;
pub use entry::{
    HostFact, backend_registry, backend_registry_for, claim_single_instance,
    connect_integrations_for, host_facts, integration_for, leave_integrations, run_gnome_extension,
    run_kwin_script, run_service, serve_integrations, serve_integrations_for,
};
pub(crate) use entry::{loaded_ui_plugins, toolkit_claims_first};
pub(crate) use env::RUNNING_OS;
#[cfg(unix)]
pub use env::privilege;
use env::running_platform;
#[cfg(test)]
use env::test_env;
pub use env::{
    align_toolkit_language, apple_language, bundled_data_dir_override, home_for_reports,
    host_platform, locale_env, operation_trace_request, relaunched, runtime_dir, runtime_dir_from,
    user_arguments,
};
pub use former_config::{
    duplicate_config_notice, move_former_config, notice_transient_location, present_fatal,
};
pub use ui::{
    HEADLESS_UI, HeadlessRuntime, SessionEnvironment, UiEnvironment, configured_accent,
    configured_ui_style, look_to_provider, marked, or_headless, preview_ui, publish_accent,
    select_ui, ui_override_from, ui_registry, with_configuration,
};

pub(crate) mod control;
mod desktop;
mod dirs;
mod entry;
mod env;
mod files;
mod former_config;
#[cfg(target_os = "linux")]
pub mod gnome;
pub(crate) mod preferences_session;
pub(crate) mod releases;
mod sync_folder;
// The one place the operating system is chosen. Each platform module implements
// `NativePlatform` on its own `Native`; adding a platform is a new file plus one line here.
#[cfg_attr(target_os = "linux", path = "platform/linux.rs")]
#[cfg_attr(target_os = "macos", path = "platform/macos.rs")]
#[cfg_attr(windows, path = "platform/windows.rs")]
#[cfg_attr(
    not(any(target_os = "linux", target_os = "macos", windows)),
    path = "platform/other.rs"
)]
mod native;
#[cfg(target_os = "macos")]
pub use native::{reload_at, run_launchd_service, run_service_with, service_error};
// The fallback impl is not built on any listed OS; compiling it under test keeps it from drifting.
#[cfg(test)]
#[allow(dead_code)]
#[path = "platform/other.rs"]
mod fallback;
mod relaunch;
mod service_manager;
mod signals;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod single_instance;
#[cfg(unix)]
pub mod trust;
mod ui;
#[cfg(all(feature = "ui-plugins", target_os = "linux"))]
pub mod ui_plugin;
mod wake;

/// What an operating system contributes to the application: its backends, UI provider and
/// desktop services. One impl per OS; the fallback impl is also type-checked on every host
/// under test, so a signature drift is a compile error everywhere.
trait NativePlatform {
    fn compiled_backends() -> tessera_backend::BackendRegistry;
    /// `language` words what the served endpoints report after the configuration is read.
    fn serve_integrations_for(
        facts: tessera_backend::SessionFacts<'_>,
        language: &crate::ProcessLanguage,
    ) -> Result<(), crate::AppError>;
    /// The controller quits: tells the served peers. Only Linux serves one.
    fn leave_integrations() {}
    fn connect_integrations_for(
        facts: tessera_backend::SessionFacts<'_>,
    ) -> Result<(), crate::AppError>;
    fn register_ui(registry: tessera_ui::UiRegistry) -> tessera_ui::UiRegistry;
    fn integration(
        facts: tessera_backend::SessionFacts<'_>,
    ) -> Option<std::sync::Arc<dyn tessera_ui::IntegrationProvider>>;
    fn claim_single_instance() -> Result<bool, crate::AppError>;
    /// The provider words its errors in `locale`, the language in force when it is built.
    fn autostart(
        platform: Option<tessera_ui::Platform>,
        locale: &'static str,
    ) -> Option<Result<Box<dyn tessera_ui::autostart::AutostartProvider>, crate::AppError>>;
    /// The tray only the composition root can reach, offered to the UI provider, which spawns it
    /// before its own tray (the panel indicator of the GNOME Shell extension). No platform but
    /// Linux has one.
    fn tray_backend(
        _platform: Option<tessera_ui::Platform>,
    ) -> Option<std::rc::Rc<dyn tessera_ui::tray::TrayProvider>> {
        None
    }
    fn service(
        command: crate::ServiceCommand,
        json: bool,
        out: &mut dyn std::io::Write,
    ) -> Option<Result<(), crate::AppError>>;
}
/// Tells a compositor script that kept the session of a Tessera that crashed to look for this one,
/// through `chord`, a shortcut that changes no window.
pub(crate) fn wake_integrations(chord: tessera_backend::facets::KeyChord) {
    #[cfg(target_os = "linux")]
    native::wake_script(chord);
    #[cfg(not(target_os = "linux"))]
    drop(chord);
}

/// Allow a background launch to acquire the first inventory before selection.
pub fn wait_for_integrations() {
    #[cfg(target_os = "linux")]
    native::wait_for_integrations();
}

pub(crate) fn integration_deadline() -> Option<std::time::Instant> {
    #[cfg(target_os = "linux")]
    {
        native::integration_deadline()
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

#[cfg(test)]
mod permission_tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{fatal_alert_for, permission_missing_status};
    use tessera_backend::PermissionStatus;
    use tessera_ui::{ApplicationHandle, FatalAlert, FatalAlertError, HeadlessRuntime};

    struct RecordingAlert(Rc<RefCell<Vec<(String, String)>>>);

    impl FatalAlert for RecordingAlert {
        fn show_fatal_alert(&self, title: &str, message: &str) -> Result<(), FatalAlertError> {
            self.0
                .borrow_mut()
                .push((title.to_owned(), message.to_owned()));
            Ok(())
        }
    }

    #[test]
    fn permission_missing_follows_the_factory_status() {
        assert!(!permission_missing_status(PermissionStatus::NotRequired));
        assert!(!permission_missing_status(PermissionStatus::Granted));
        assert!(permission_missing_status(PermissionStatus::Missing));
    }

    #[test]
    fn fatal_alert_for_prefers_handle_alert_when_present() {
        let recorded = Rc::new(RefCell::new(Vec::new()));
        let handle = ApplicationHandle::from_runtime(HeadlessRuntime::new())
            .with_fatal_alert(Rc::new(RecordingAlert(Rc::clone(&recorded))));
        let alert = fatal_alert_for(Some(&handle)).expect("handle supplies alert");
        alert
            .show_fatal_alert("Title", "Body")
            .expect("alert succeeds");
        assert_eq!(
            recorded.borrow().as_slice(),
            &[("Title".to_owned(), "Body".to_owned())]
        );
    }
}
