// SPDX-License-Identifier: GPL-3.0-or-later
//! The GNOME wiring of the real adapter registry, hermetically: `XDG_RUNTIME_DIR` points at a
//! private directory holding a fake extension socket (the one `tessera-backend-gnome`'s tests
//! use), so no GNOME Shell is needed.
//!
//! One test, because the GNOME adapter and its dial are process statics: a session GNOME does not
//! serve must not dial; a GNOME Wayland one must dial and make the probe available; and once the
//! extension is lost the very session selected from that registry suspends, then redials by itself.

#[allow(unused_imports)]
use crate::common;
use crate::gnome_live;
use tessera_backend_gnome::doubles::fake_shell;
#[path = "rerun.rs"]
mod rerun;
use common::test_env;

use fake_shell::{Dir, FakeShell};
use gnome_live::wait_for;

use tessera_app::platform::{SessionFacts, backend_registry_for, connect_integrations_for};
use tessera_backend::registry::{BackendTick, ObservationStage};
use tessera_backend::{BackendOperation, BackendSession, BackendSlug};

fn facts<'a>(desktop: &'a str, session_type: &'a str) -> SessionFacts<'a> {
    SessionFacts::default()
        .with_desktop(Some(desktop))
        .with_session_type(Some(session_type))
}

fn tick_until(
    session: &BackendSession,
    what: &str,
    done: impl Fn(&BackendTick) -> bool,
) -> Vec<BackendTick> {
    let mut ticks = Vec::new();
    wait_for(what, || {
        let tick = session.tick().expect("the session ticks");
        let finished = done(&tick);
        ticks.push(tick);
        finished.then_some(())
    });
    ticks
}

#[test]
fn a_gnome_wayland_session_dials_the_extension_and_redials_it_once_lost() {
    if !test_env::is_rerun() {
        // The adapters read the process environment once, so the test runs in a child given it.
        rerun::rerun_in_gnome_session(
            "gnome_wiring::a_gnome_wayland_session_dials_the_extension_and_redials_it_once_lost",
            "app-wiring",
            &[],
            &[],
        );
        return;
    }
    let runtime = Dir::adopt(std::env::var_os("XDG_RUNTIME_DIR").unwrap().into());
    let listener = fake_shell::bind(&runtime, 0o600);
    listener.set_nonblocking(true).unwrap();

    // The dial is synchronous. No server thread consumes the accept queue, so any dial
    // attempted by one of these calls is still queued when it returns.
    for (desktop, session_type) in [("XFCE", "x11"), ("KDE", "wayland"), ("GNOME", "x11")] {
        connect_integrations_for(facts(desktop, session_type)).unwrap();
        assert!(
            matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock),
            "{desktop}/{session_type} must not dial the extension"
        );
    }
    drop(listener);
    let shell = FakeShell::start(&runtime, 10);

    // A GNOME Wayland session dials it, and the registry then selects a connected adapter.
    let gnome = facts("GNOME", "wayland");
    tessera_app::platform::serve_integrations_for(
        facts("GNOME", "wayland"),
        &tessera_app::ProcessLanguage::default(),
    )
    .unwrap();
    let session = backend_registry_for(gnome)
        .unwrap()
        .select_diagnostic()
        .expect("the dialed extension is available");
    assert_eq!(session.id(), BackendSlug::new("gnome_wayland"));
    assert!(
        session
            .capabilities()
            .is_available(BackendOperation::WindowMove)
    );
    let tick = session.tick().unwrap();
    assert_eq!(tick.snapshot.expect("a snapshot").windows.len(), 1);

    // The extension is lost: the same session suspends, then finds the new one on its own.
    shell.crash();
    let down = tick_until(&session, "the session to suspend", |tick| {
        tick.failures
            .iter()
            .any(|failure| failure.stage == ObservationStage::Integration)
    });
    assert!(down.iter().all(|tick| tick.snapshot.is_none()));
    let second = FakeShell::start(&runtime, 20);
    let resumed = tick_until(&session, "the session to resume", |tick| {
        tick.snapshot.is_some()
    });
    let windows: Vec<u64> = resumed
        .last()
        .unwrap()
        .snapshot
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .map(|info| info.window.raw())
        .collect();
    assert_eq!(windows, [20], "the new session's windows only");
    session.tick().unwrap();
    second.crash();
}
