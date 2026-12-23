// SPDX-License-Identifier: GPL-3.0-or-later
//! The daemon on KDE Plasma Wayland while no KWin script is connected: it starts, reports
//! degraded (no operation, tiling off) and keeps running instead of exiting, then selects the
//! backend again when the script connects.

use crate::common;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tessera_app::wiring::App;
use tessera_backend::{
    BackendError, BackendFactory, BackendOperation, BackendRegistry, BackendSlug, IntegrationKind,
    Probe, SessionDriver, UnavailableReason,
};

/// A KWin-like factory whose script is absent until `present` is set; its inspection session is
/// the dial that connects once the script is there (a failing inventory is "not yet").
struct ScriptLater {
    shared: Arc<common::Shared>,
    present: Arc<AtomicBool>,
    refusal: UnavailableReason,
}

impl BackendFactory for ScriptLater {
    fn id(&self) -> BackendSlug {
        BackendSlug::new("kwin_wayland")
    }

    fn probe(&self) -> Probe {
        if self.present.load(Ordering::SeqCst) {
            Probe::available(common::INTERACTIVE_WINDOW_OPERATIONS)
        } else {
            Probe::unavailable(self.refusal.clone())
        }
    }

    fn open(&self, _: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(common::Driver(Arc::clone(&self.shared))))
    }

    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        self.open(&self.probe())
    }
}

/// The registry over the factory `slot` holds (one slot per test: a registry takes a `'static`
/// factory).
fn registry(
    slot: &'static OnceLock<ScriptLater>,
    shared: &Arc<common::Shared>,
    present: &Arc<AtomicBool>,
    refusal: UnavailableReason,
) -> BackendRegistry {
    BackendRegistry::new().register(slot.get_or_init(|| ScriptLater {
        shared: Arc::clone(shared),
        present: Arc::clone(present),
        refusal,
    }))
}

fn absent() -> UnavailableReason {
    UnavailableReason::IntegrationAbsent {
        kind: IntegrationKind::CompositorScript,
    }
}

fn claims_nothing(session: &App) -> bool {
    BackendOperation::ALL
        .into_iter()
        .all(|operation| !session.backend().capabilities().is_available(operation))
}

#[test]
fn the_daemon_starts_without_the_script_stays_up_and_reconnects_when_it_comes() {
    let shared = Arc::new(common::Shared::default());
    let present = Arc::new(AtomicBool::new(false));
    static FACTORY: OnceLock<ScriptLater> = OnceLock::new();
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _) = App::load_with_registry(
        dir.path().join("config.yml"),
        "en",
        &registry(&FACTORY, &shared, &present, absent()),
    )
    .expect("the daemon does not exit for a script that is not connected");
    assert!(
        claims_nothing(&session),
        "degraded: no operation is claimed"
    );
    assert!(!session.state().policy.tiling_enabled, "tiling stays off");

    // Held without the script: every tick is a plain wait, never a failure or an exit.
    *shared.faults.fail_snapshot.lock().unwrap() = true;
    for _ in 0..50 {
        session.handle(common::Input::Tick).result.unwrap();
    }
    assert!(claims_nothing(&session));
    let refused = session
        .handle(common::Input::Action("enable-tiling".into()))
        .result
        .unwrap_err();
    assert_eq!(
        refused.message_id(),
        tessera_app::message_ids::AWAITING_DESKTOP,
        "a command says that the connection is still to come"
    );
    assert!(shared.take().is_empty(), "no operation reached the backend");

    // The script connects: the observer sees it, the normal selection accepts it.
    present.store(true, Ordering::SeqCst);
    *shared.faults.fail_snapshot.lock().unwrap() = false;
    session.handle(common::Input::Tick).result.unwrap();
    assert!(
        session
            .backend()
            .capabilities()
            .is_available(BackendOperation::WindowMove),
        "after the reconnect the operations are real"
    );
    session
        .handle(common::Input::Action("enable-tiling".into()))
        .result
        .expect("the same command runs once the script is there");
}

#[test]
fn a_script_that_is_incompatible_waits_for_the_daemon() {
    let shared = Arc::new(common::Shared::default());
    let present = Arc::new(AtomicBool::new(false));
    static FACTORY: OnceLock<ScriptLater> = OnceLock::new();
    let dir = tempfile::tempdir().unwrap();
    let refusal = UnavailableReason::IntegrationIncompatible {
        kind: IntegrationKind::CompositorScript,
        detail: "old script".to_owned(),
    };
    assert!(
        App::load_with_registry(
            dir.path().join("config.yml"),
            "en",
            &registry(&FACTORY, &shared, &present, refusal)
        )
        .is_ok(),
        "an incompatible script keeps the daemon waiting"
    );
}

/// Without any desktop the start fails, and the log file says what the terminal says. Only Linux
/// can take the desktop away: on macOS this would start Tessera for the logged-in person, so the
/// parent declares this module for Linux only.
#[test]
fn log_file_and_stderr_share_the_start_error() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    let output = std::process::Command::new("timeout")
        .args(["--kill-after=5", "30", env!("CARGO_BIN_EXE_tessera")])
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env("TESSERA_LANG", "xx-test")
        .env("RUST_LOG", "debug")
        .env("HOME", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("XDG_RUNTIME_DIR", home.path())
        .arg("--autostart")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        !matches!(output.status.code(), Some(124 | 137) | None),
        "the start did not end within 30 seconds"
    );
    let log = home.path().join("tessera/logs/tessera.log");
    assert!(
        log.exists(),
        "missing log, stderr {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(log.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    let text = std::fs::read_to_string(log).unwrap();
    assert!(
        text.lines()
            .any(|line| !line.is_empty() && String::from_utf8_lossy(&output.stderr).contains(line))
    );
}

fn waiting_fixture() -> (common::Fixture, Arc<AtomicBool>) {
    let shared = Arc::new(common::Shared::default());
    *shared.faults.fail_snapshot.lock().unwrap() = true;
    let present = Arc::new(AtomicBool::new(false));
    let factory = Box::leak(Box::new(ScriptLater {
        shared: shared.clone(),
        present: present.clone(),
        refusal: absent(),
    }));
    let fixture = common::load_fixture_in(
        tempfile::tempdir().unwrap(),
        "layouts:\n  - tall\n  - wide\nrestore-layouts-on-launch: true\nindependent-layouts-per-output: true\nper-workspace-layouts: false\ntessera-output-layouts:\n  A: grid\n  B: wide\n",
        None,
        shared,
        factory,
        "en",
    );
    (fixture, present)
}

#[test]
fn waiting_integration_retains_the_observer_wake_and_deadline() {
    let (mut fixture, present) = waiting_fixture();
    let (_server, client) = std::os::unix::net::UnixStream::pair().unwrap();
    client.set_nonblocking(true).unwrap();
    fixture.shared.socket.set(client).unwrap();
    let due = std::time::Instant::now() + std::time::Duration::from_secs(1);
    *fixture.shared.next_deadline.lock().unwrap() = Some(due);
    assert!(fixture.session.wake_fd().is_some());
    assert_eq!(fixture.session.backend().next_deadline(), Some(due));
    present.store(true, Ordering::SeqCst);
    *fixture.shared.faults.fail_snapshot.lock().unwrap() = false;
    fixture.tick();
    assert!(fixture.session.wake_fd().is_some());
}

#[test]
fn integration_reconnect_restores_output_layouts_before_the_first_save() {
    use tessera_core::{Command, layout::LayoutId};
    let (mut fixture, present) = waiting_fixture();
    assert!(claims_nothing(&fixture.session));
    present.store(true, Ordering::SeqCst);
    *fixture.shared.faults.fail_snapshot.lock().unwrap() = false;
    fixture.tick();
    fixture.tick();
    for (name, layout) in [("A", LayoutId::Grid), ("B", LayoutId::Wide)] {
        let output = common::output_id(&fixture.session, name);
        assert_eq!(
            fixture.session.state().effective(Some(output)).layout(),
            layout
        );
    }
    fixture
        .handle(common::Input::Command(Command::SelectLayout(
            LayoutId::Column,
        )))
        .unwrap();
    fixture.write_scheduled_save();
    let (saved, _) = tessera_config::load_config(&fixture.config).unwrap();
    assert_eq!(
        saved.output_layouts().get("port-a"),
        Some(&LayoutId::Column)
    );
    assert_eq!(saved.output_layouts().get("port-b"), Some(&LayoutId::Wide));
}
