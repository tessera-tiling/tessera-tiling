// SPDX-License-Identifier: GPL-3.0-or-later
//! Linux: xfwm4/X11 backend, GTK/libadwaita UI (from the run-time plugin), XDG autostart and
//! the GNOME panel indicator the UI provider is offered besides its own tray.

use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_backend::integration::{IntegrationInstaller, IntegrationState};
use tessera_backend::registry::BackendFactory;
use tessera_backend::{BackendRegistry, SessionFacts};
use tessera_backend_gnome::connector::{ConnectorState, GnomeConnector, Redialer, socket_path};
use tessera_backend_gnome::transport::DefaultPeerVerifier;
use tessera_backend_gnome::{GnomeExtension, GnomeWaylandAdapter};
use tessera_backend_kwin::install::KwinScript;
use tessera_backend_kwin::{
    HelloRefusal, HelloRefusalNotice, KWinWaylandAdapter, OwnerProcessOrigin, PeerOrigin,
    UnverifiableOrigin,
};
use tessera_ui::autostart::AutostartProvider;
use tessera_ui::tray::TrayProvider;
use tessera_ui::{Platform, UiRegistry};

use super::{NativePlatform, PlatformDirs};
use crate::cli::service_cli;
use crate::{AppError, ServiceCommand};

/// How long a background start waits for the script's `Hello` before selection proceeds.
const HELLO_GRACE: Duration = Duration::from_secs(10);

/// `$XDG_DATA_HOME`, where KWin keeps the installed script; `None` (no HOME) skips the check.
fn data_home() -> Option<PathBuf> {
    super::dirs().ok().map(|dirs| dirs.data_home.clone())
}

/// The GNOME Shell extension of `data_home`, managed through the Shell's own tools.
pub(crate) fn gnome_extension(
    data_home: PathBuf,
    home: PathBuf,
) -> Box<dyn IntegrationInstaller + Send + Sync> {
    Box::new(GnomeExtension::with_system_tools(data_home, home))
}

/// The KWin script of `data_home`.
pub(crate) fn kwin_script(data_home: PathBuf) -> Box<dyn IntegrationInstaller + Send + Sync> {
    Box::new(KwinScript::new(data_home))
}

/// Fluent key of the warning logged when the own uid cannot be read.
const LOG_KWIN_ORIGIN_UID_UNREADABLE: &str = "log-warning-kwin-origin-uid-unreadable";

/// Fluent key of the warning logged when a `Hello` is refused because its caller is not proven to
/// be KWin.
const LOG_KWIN_HELLO_UNVERIFIED: &str = "log-warning-kwin-hello-unverified";

/// Fluent key of the warning logged when a `Hello` is refused because its peer is incompatible.
const LOG_KWIN_HELLO_INCOMPATIBLE: &str = "log-warning-kwin-hello-incompatible";

/// The sentence of one refused `Hello`: the peer and the typed cause are arguments of the
/// catalog message, so the log speaks the language of `localizer`.
fn hello_refusal_text(localizer: &tessera_i18n::Localizer, notice: &HelloRefusalNotice) -> String {
    let (id, detail) = match &notice.refusal {
        HelloRefusal::Unverified(detail) => (LOG_KWIN_HELLO_UNVERIFIED, detail),
        HelloRefusal::Incompatible(detail) => (LOG_KWIN_HELLO_INCOMPATIBLE, detail),
    };
    localizer.text_with_pairs(
        id,
        &[("peer", notice.peer.clone()), ("detail", detail.clone())],
    )
}

/// The language handle of the process, set when the KWin endpoint is served: the adapter is
/// built once with the platform state, before any configuration is read, so its sink finds the
/// language here when a `Hello` is refused.
static HELLO_LANGUAGE: OnceLock<crate::ProcessLanguage> = OnceLock::new();

/// The localizer of a refusal: the language the process runs in once known, else the
/// environment's.
fn refusal_localizer(language: Option<&crate::ProcessLanguage>) -> tessera_i18n::Localizer {
    language.map_or_else(
        || crate::resolve_locale_from_env().localizer(),
        crate::ProcessLanguage::localizer,
    )
}

/// Logs a refused `Hello`. The KWin crate has no localization, so it hands the typed notice to
/// this sink.
fn log_hello_refusal(notice: &HelloRefusalNotice) {
    let text = hello_refusal_text(&refusal_localizer(HELLO_LANGUAGE.get()), notice);
    tracing::warn!("{text}");
}

/// The KWin adapter of this process. Its peer gate is [`OwnerProcessOrigin`]: a `Hello` is
/// admitted only from the owner of `org.kde.KWin` whose process is a root-owned
/// `/usr/bin/kwin_wayland` of the same user. That is best-effort (the pid is read from the bus
/// before `/proc`, so it can be reused in between: TOCTOU) and the trust boundary stays the same
/// user. When the executable link is unreadable (`kwin_wayland` is non-dumpable under its
/// `CAP_SYS_NICE` file capability) the gate falls back to the weaker capability proof documented
/// on [`OwnerProcessOrigin`]. When the own uid cannot be read the gate stays
/// [`UnverifiableOrigin`], refuses all (fail-closed) and logs why. `with_data_home` lets its probe
/// compare the installed script with the shipped one; `None` skips the check.
fn build_kwin() -> KWinWaylandAdapter {
    let origin: Arc<dyn PeerOrigin> = match OwnerProcessOrigin::for_session_bus() {
        Ok(origin) => Arc::new(origin),
        Err(error) => {
            let text = crate::resolve_locale_from_env()
                .localizer()
                .text(LOG_KWIN_ORIGIN_UID_UNREADABLE);
            tracing::warn!(%error, "{text}");
            Arc::new(UnverifiableOrigin)
        }
    };
    let adapter = KWinWaylandAdapter::with_origin(origin)
        .with_hello_refusal_sink(Arc::new(log_hello_refusal));
    match data_home() {
        Some(home) => adapter.with_data_home(home),
        None => adapter,
    }
}

/// The GNOME adapter of this process: verified, and inert until
/// [`serve_integrations_for`] dials the extension. Its probe compares the installed
/// `extension.js` under `$XDG_DATA_HOME` with the shipped one; with no HOME it skips the check.
fn build_gnome() -> GnomeWaylandAdapter {
    let mut adapter = GnomeWaylandAdapter::new();
    // A Shell restart or a re-enabled extension is found again by the running session.
    if let Some(connector) = gnome_connector() {
        adapter = adapter.with_redial(Redialer::new(connector, DefaultPeerVerifier));
    }
    match data_home() {
        Some(home) => adapter.with_data_home(&home),
        None => adapter,
    }
}

/// Adapters and once-only flags of this process.
struct Integrations {
    kwin: KWinWaylandAdapter,
    /// Kept until the controller quits: dropping the connection would release
    /// `app.tesseratiling.Tessera.KWin` and the script's next `Hello` would find no daemon.
    served_kwin: Mutex<Option<zbus::Connection>>,
    gnome: GnomeWaylandAdapter,
    /// Whether this process already dialed the GNOME extension (the outcome lives in the adapter).
    dialed_gnome: AtomicBool,
}

// Process-global: the free `platform` entry points and the registry builder share these
// adapters, and the KWin bus name and the extension dial are once-per-process by nature.
static PROCESS: LazyLock<Integrations> = LazyLock::new(|| Integrations {
    kwin: build_kwin(),
    served_kwin: Mutex::new(None),
    gnome: build_gnome(),
    dialed_gnome: AtomicBool::new(false),
});

/// The extension socket of this user's session; `None` with no `XDG_RUNTIME_DIR`.
fn gnome_connector() -> Option<GnomeConnector> {
    let runtime_dir = super::dirs().ok()?.runtime_dir().ok()?;
    Some(GnomeConnector::new(
        socket_path(runtime_dir),
        rustix::process::getuid().as_raw(),
    ))
}

/// Dials the GNOME extension once, before selection. The result is only read through the
/// adapter's probe: `GnomeExtensionAbsent` (or the typed refusal) unless a handshake and a
/// snapshot succeeded. A session GNOME does not serve is left alone.
fn connect_gnome(facts: &SessionFacts<'_>) -> Result<(), AppError> {
    if !PROCESS.gnome.serves(facts) || PROCESS.dialed_gnome.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let Some(connector) = gnome_connector() else {
        return Ok(());
    };
    let client = PROCESS.gnome.client();
    let mut client = client
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // The outcome is read through the adapter's probe (typed unavailable reason), not here.
    let state = connector.connect(&mut client, &DefaultPeerVerifier);
    tracing::debug!(connected = matches!(state, ConnectorState::Connected { .. }));
    Ok(())
}

/// One pre-selection step of an adapter; it returns at once when its adapter does not serve
/// the session.
type Integration = fn(&SessionFacts<'_>, &crate::ProcessLanguage) -> Result<(), AppError>;

/// What each adapter needs done before selection, so adding a backend adds an entry, not a branch.
const INTEGRATIONS: [Integration; 2] = [serve_kwin, |facts, _| connect_gnome(facts)];

/// The connection that serves the KWin script, if one does.
fn served_kwin() -> std::sync::MutexGuard<'static, Option<zbus::Connection>> {
    PROCESS
        .served_kwin
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The KWin script endpoint, served on the session bus for a Plasma Wayland session.
fn serve_kwin(facts: &SessionFacts<'_>, language: &crate::ProcessLanguage) -> Result<(), AppError> {
    if !PROCESS.kwin.serves(facts) || served_kwin().is_some() {
        return Ok(());
    }
    // The adapter is built before the configuration is read; its refusal sink reads this.
    let _ = HELLO_LANGUAGE.set(language.clone());
    let connection = PROCESS
        .kwin
        .serve(zbus::connection::Builder::session())
        .map_err(|error| match error {
            tessera_backend_kwin::KWinIpcError::NameTaken => {
                AppError::new(crate::message_ids::KWIN_SERVICE_NAME_TAKEN)
            }
            other => AppError::backend_start(other),
        })?;
    PROCESS.kwin.follow_layout(connection.clone());
    *served_kwin() = Some(connection);
    if data_home().is_some_and(|home| kwin_script(home).state() != IntegrationState::Absent) {
        begin_wait(true);
    }
    Ok(())
}

/// Wakes the script beside the start, so a compositor that does not answer never holds it. A second
/// Tessera has no endpoint: it ended when the first one held the name.
pub(super) fn wake_script(chord: tessera_backend::facets::KeyChord) {
    let Some(bus) = served_kwin().clone() else {
        return;
    };
    std::thread::spawn(move || {
        if let Err(error) = PROCESS.kwin.wake_script(&bus, &chord) {
            tracing::debug!(%error, "the KWin script was not woken");
        }
    });
}

static HELLO_START: std::sync::Mutex<Option<(Instant, bool)>> = std::sync::Mutex::new(None);
pub(super) fn begin_wait(script: bool) {
    *HELLO_START
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((Instant::now(), script));
}
fn awaiting_hello(start: Instant, now: Instant, connected: bool, refused: bool) -> bool {
    now.duration_since(start) < HELLO_GRACE && !connected && !refused
}
pub(super) fn waiting() -> bool {
    integration_deadline().is_some()
}

pub(super) fn integration_deadline() -> Option<Instant> {
    let (start, script) = (*HELLO_START
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner))?;
    awaiting_hello(
        start,
        Instant::now(),
        false,
        script && PROCESS.kwin.hello_refused(),
    )
    .then_some(start + HELLO_GRACE)
}

pub(super) fn reset_refusal() {
    PROCESS.kwin.reset_refusal();
}
pub(crate) fn wait_for_integrations() {
    if served_kwin().is_some() {
        wait_for_hello(&PROCESS.kwin);
    }
}
fn wait_for_hello(adapter: &KWinWaylandAdapter) {
    let Some(home) = data_home() else {
        return;
    };
    if kwin_script(home).state() == IntegrationState::Absent {
        return;
    }
    let start = Instant::now();
    let deadline = start + HELLO_GRACE;
    while awaiting_hello(
        start,
        Instant::now(),
        adapter.probe().is_available(),
        adapter.hello_refused(),
    ) {
        let Some(wake_fd) = adapter.wake_fd() else {
            return;
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let Ok(timeout) = Timespec::try_from(remaining) else {
            break;
        };
        let mut fds = [PollFd::new(&wake_fd, PollFlags::IN)];
        let _ = poll(&mut fds, Some(&timeout));
        adapter.drain_wake();
    }
}

fn desktop_integration(
    facts: SessionFacts<'_>,
    sandbox: bool,
    dirs: Option<&PlatformDirs>,
) -> Option<Arc<dyn tessera_ui::IntegrationProvider>> {
    if sandbox {
        return None;
    }
    if PROCESS.kwin.serves(&facts) {
        return Some(Arc::new(crate::platform::gnome::DesktopIntegration::new(
            kwin_script(dirs?.data_home.clone()),
            Box::new(|| PROCESS.kwin.probe().is_available()),
        )));
    }
    if !PROCESS.gnome.serves(&facts) {
        return None;
    }
    let dirs = dirs?;
    Some(Arc::new(crate::platform::gnome::DesktopIntegration::new(
        gnome_extension(dirs.data_home.clone(), dirs.home.clone()),
        Box::new(|| PROCESS.gnome.probe().is_available()),
    )))
}

/// The Linux session adapters.
pub(super) struct Native;

impl NativePlatform for Native {
    fn compiled_backends() -> BackendRegistry {
        // Every adapter is inert until `probe`/`open`; the session's `serves` picks one. Every
        // adapter is `SupportTier::Verified`; KWin and GNOME serve only while the user-installed
        // script or extension is connected.
        tessera_backend_x11::registry()
            .register(&PROCESS.kwin)
            .register(&PROCESS.gnome)
    }

    /// Serves the integration endpoints this session needs, before the backend is selected:
    /// the KWin script finds `app.tesseratiling.Tessera.KWin` claimed and says `Hello` to it, and the
    /// GNOME extension is dialed.
    fn serve_integrations_for(
        facts: SessionFacts<'_>,
        language: &crate::ProcessLanguage,
    ) -> Result<(), AppError> {
        INTEGRATIONS
            .iter()
            .try_for_each(|integration| integration(&facts, language))
    }

    /// The KWin script is told at once, so it looks for the next controller without delay. The
    /// GNOME extension sees its socket close.
    fn leave_integrations() {
        let connection = served_kwin().take();
        if let Some(connection) = connection {
            PROCESS.kwin.leave(connection);
        }
    }

    /// What a read-only command (`--debug-info`) needs of the integrations: only those that dial a
    /// peer already there. Serving an endpoint would claim a bus name the running controller holds.
    fn connect_integrations_for(facts: SessionFacts<'_>) -> Result<(), AppError> {
        connect_gnome(&facts)
    }

    fn integration(facts: SessionFacts<'_>) -> Option<Arc<dyn tessera_ui::IntegrationProvider>> {
        desktop_integration(facts, super::in_flatpak_sandbox(), super::dirs().ok())
    }

    /// What the UI plugins provide: GTK and libadwaita from `libtessera_ui_plugin_gtk.so`, Qt from
    /// `libtessera_ui_plugin_qt.so`. The binary compiles no provider; a plugin that cannot be loaded
    /// registers a stand-in that says why, so the selection reports it instead of hiding it.
    fn register_ui(registry: UiRegistry) -> UiRegistry {
        #[cfg(feature = "ui-plugins")]
        let registry =
            super::ui_plugin::register_plugins(registry, &super::ui_plugin::plugin_dir());
        registry
    }

    fn claim_single_instance() -> Result<bool, AppError> {
        use tessera_ui::{InstanceClaim, SingleInstanceGuard, SingleInstancePort};
        thread_local! {
            static HELD: std::cell::OnceCell<Box<dyn SingleInstanceGuard>> = const { std::cell::OnceCell::new() };
        }
        let failed = |error: &dyn std::fmt::Display| {
            AppError::with_detail(crate::message_ids::LIFECYCLE, error.to_string())
        };
        let runtime = super::dirs()?
            .runtime_dir()
            .map_err(|error| failed(&error))?;
        super::control::prepare_runtime(runtime).map_err(|error| failed(&error))?;
        let path = runtime.join("tessera-controller.lock");
        match tessera_ui_platform_freedesktop::contracts::LinuxSingleInstancePort(&path)
            .acquire()
            .map_err(|error| failed(&error))?
        {
            InstanceClaim::Primary(guard) => Ok(HELD.with(|held| held.set(guard).is_ok())),
            InstanceClaim::AlreadyRunning => Ok(false),
        }
    }

    fn autostart(
        platform: Option<Platform>,
        locale: &'static str,
    ) -> Option<Result<Box<dyn AutostartProvider>, AppError>> {
        let live = move || -> Result<Box<dyn AutostartProvider>, AppError> {
            Ok(Box::new(service_cli::live_autostart(locale)?))
        };
        matches!(platform, Some(Platform::Linux)).then(live)
    }

    /// The panel indicator of the connected GNOME extension, offered to the UI provider. It
    /// spawns while the extension announces the indicator (decided at each spawn) and declines
    /// with `Unsupported` otherwise, so the provider's own StatusNotifierItem tray shows: only
    /// one of the two ever shows an icon.
    fn tray_backend(platform: Option<Platform>) -> Option<Rc<dyn TrayProvider>> {
        matches!(platform, Some(Platform::Linux)).then(|| {
            tessera_ui_platform_freedesktop::gnome_indicator_tray(Arc::new(
                super::gnome::GnomeShellIndicator::new(PROCESS.gnome.client()),
            ))
        })
    }

    /// systemd user units and XDG autostart exist only on Linux.
    fn service(
        command: ServiceCommand,
        json: bool,
        out: &mut dyn Write,
    ) -> Option<Result<(), AppError>> {
        Some(service_cli::live_paths().and_then(|paths| {
            service_cli::run(
                command,
                json,
                &paths,
                &tessera_ui_platform_freedesktop::autostart::Systemctl,
                &crate::resolve_locale_from_env().localizer(),
                out,
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value of a `Key=value` line of the shipped unit.
    fn unit_value(key: &str) -> u64 {
        include_str!("../../data/tessera.service")
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or_else(|| panic!("the unit sets {key}"))
    }

    #[test]
    fn hello_retry_fits_inside_the_startup_grace_and_unit_timeout() {
        assert!(
            Duration::from_millis(tessera_backend_kwin::protocol::HELLO_BACKOFF_MIN_MS.into())
                < HELLO_GRACE
        );
        assert!(HELLO_GRACE < Duration::from_secs(unit_value("TimeoutStartSec")));
        assert!(HELLO_GRACE < crate::platform::control::START_WAIT);
    }

    #[test]
    fn the_watchdog_outlasts_the_start_and_stop_timeouts_it_shares_a_unit_with() {
        let watchdog = unit_value("WatchdogSec");
        assert!(watchdog >= unit_value("RestartSec"));
        assert!(watchdog >= unit_value("TimeoutStopSec"));
    }
    #[test]
    fn restart_limit_window_allows_configured_restart_burst() {
        let restart_window = unit_value("StartLimitBurst") * unit_value("RestartSec");
        assert!(unit_value("StartLimitIntervalSec") > restart_window);
    }

    fn notice(refusal: HelloRefusal) -> HelloRefusalNotice {
        HelloRefusalNotice {
            peer: ":1.42".to_owned(),
            refusal,
        }
    }

    /// The refusal of a `Hello` is the catalog's sentence of the user's language, with the
    /// peer and the cause as arguments, for the cause that applies.
    #[test]
    fn a_refused_hello_is_worded_by_the_catalog_of_the_chosen_language() {
        let portuguese = tessera_i18n::Localizer::with_locale("pt-BR");
        let unverified = hello_refusal_text(
            &portuguese,
            &notice(HelloRefusal::Unverified("sem prova".to_owned())),
        );
        assert!(unverified.contains("recusado"), "{unverified}");
        assert!(unverified.contains(":1.42"), "{unverified}");
        assert!(unverified.contains("sem prova"), "{unverified}");
        assert!(unverified.contains("comprovado como KWin"), "{unverified}");

        let incompatible = hello_refusal_text(
            &portuguese,
            &notice(HelloRefusal::Incompatible("protocolo 9".to_owned())),
        );
        assert!(incompatible.contains("par incompatível"), "{incompatible}");
        assert!(incompatible.contains("protocolo 9"), "{incompatible}");

        let english = tessera_i18n::Localizer::with_locale("en");
        let text = hello_refusal_text(
            &english,
            &notice(HelloRefusal::Unverified("no proof".to_owned())),
        );
        assert_ne!(text, LOG_KWIN_HELLO_UNVERIFIED, "the id must be localized");
        assert!(text.contains("no proof"), "{text}");
    }

    /// A handle that followed a switch to Portuguese words the refusal in Portuguese, whatever
    /// the environment says; with no handle the environment's language stays.
    #[test]
    fn a_refused_hello_speaks_the_language_the_process_switched_to() {
        let language = crate::ProcessLanguage::default();
        language.follow_switches();
        crate::switch_language("pt-BR");

        let localizer = refusal_localizer(Some(&language));
        let text = hello_refusal_text(
            &localizer,
            &notice(HelloRefusal::Unverified("sem prova".to_owned())),
        );
        assert!(text.contains("recusado"), "{text}");
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn integration_wait_ends_on_either_hello_or_at_ten_seconds() {
        let start = Instant::now();
        let deadline = start + Duration::from_secs(10);
        let before = deadline - Duration::from_nanos(1);
        assert!(awaiting_hello(start, before, false, false));
        assert!(!awaiting_hello(start, deadline, false, false));
        assert!(!awaiting_hello(start, before, true, false));
        assert!(!awaiting_hello(start, before, false, true));
    }

    #[test]
    fn integration_provider_selects_the_desktop_and_excludes_flatpak() {
        use tessera_i18n::ids as m;
        let home = tempfile::tempdir().expect("a home of its own");
        let base = crate::platform::BaseDirs {
            home: home.path().to_path_buf(),
            config: home.path().join("config"),
            data: home.path().join("data"),
            state: None,
            runtime: None,
        };
        let dirs = PlatformDirs::from_base(Some(Platform::Linux), base, |_| None);
        for (desktop, protocol, expected) in [
            ("GNOME", "wayland", Some(m::UI_INTEGRATION_GNOME_TITLE)),
            ("KDE", "wayland", Some(m::UI_INTEGRATION_SCRIPT_TITLE)),
            ("XFCE", "x11", None),
            ("KDE", "x11", None),
        ] {
            let facts = || {
                SessionFacts::default()
                    .with_desktop(Some(desktop))
                    .with_session_type(Some(protocol))
            };
            assert_eq!(
                desktop_integration(facts(), false, Some(&dirs))
                    .map(|p| p.status().kind.title_id()),
                expected
            );
            assert!(desktop_integration(facts(), true, Some(&dirs)).is_none());
        }
    }
}
