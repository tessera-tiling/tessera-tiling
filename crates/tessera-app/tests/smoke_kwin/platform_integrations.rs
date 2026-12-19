// SPDX-License-Identifier: GPL-3.0-or-later
//! The integration endpoints the daemon serves in production: the KWin script
//! reaches the controller over the session bus the platform seam claimed.

use common::log_capture;
use log_capture::LogCapture;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use tessera_app::platform::{SessionFacts, backend_registry_for, serve_integrations_for};
use tessera_backend_kwin::integrity::installed_main_js;
use tessera_backend_kwin::protocol::{
    BUS_NAME, CommandKind, HelloRequest, INTERFACE, KWinReply, OBJECT_PATH, PROTOCOL_VERSION,
    REGISTER_HOTKEYS, SCRIPT_PLUGIN_ID, UNREGISTER_HOTKEYS,
};
use tessera_backend_kwin::service::PEER_UNVERIFIED;

#[allow(unused_imports)]
use crate::common;
use common::test_env;

fn kde_wayland() -> SessionFacts<'static> {
    SessionFacts::default()
        .with_desktop(Some("KDE"))
        .with_session_type(Some("wayland"))
        .with_display(Some(":1"))
}

/// Every test claims `BUS_NAME` on the same bus, so they take turns.
static BUS: Mutex<()> = Mutex::new(());

/// The path of a drifted `main.js` under a `$XDG_DATA_HOME` that is a temp dir.
///
/// The production KWin adapter reads `$XDG_DATA_HOME` once per process, so the test runs again
/// as a child process that is given that data home through its environment; this process never
/// changes its own. Returns `Some` in the child, with the drifted script installed; in the
/// parent it runs the child, asserts it passed, and returns `None`: the caller returns. A drifted
/// install never reaches a session, because the origin gate refuses first: the tests prove the
/// refusals and the registry state are the same with it, and that the file is left alone.
/// `test` is the full name of the test (`module::name`): `--exact` matches the whole name.
fn drifted_script(test: &str) -> Option<PathBuf> {
    if !test_env::is_rerun() {
        let home = tempfile::tempdir().expect("tempdir");
        let args = [test, "--exact", "--nocapture", "--test-threads=1"];
        let envs = [("XDG_DATA_HOME", home.path().as_os_str())];
        let status = test_env::rerun_with_env(&args, &envs, &[]);
        assert!(status.success(), "the child run of {test} failed: {status}");
        return None;
    }
    // The child: the data home is the one its parent put in its environment.
    let data_home = std::env::var_os("XDG_DATA_HOME").expect("the parent sets it");
    let script = installed_main_js(std::path::Path::new(&data_home));
    std::fs::create_dir_all(script.parent().expect("parent dir")).expect("dirs");
    std::fs::write(&script, DRIFTED).expect("write drifted");
    Some(script)
}

const DRIFTED: &[u8] = b"// an edited or older script";

/// `true` under a profile whose private session bus these tests may claim a name
/// on; elsewhere the test prints `UNRUN` and returns.
fn on_bus() -> bool {
    test_env::require_profile("platform_integrations", &["all", "dbus"])
}

/// A `Hello` the script sends, as one blocking call: what `callDBus` does.
fn hello(script: &zbus::Connection) -> KWinReply {
    let request = HelloRequest {
        protocol_version: PROTOCOL_VERSION,
        script_plugin_id: SCRIPT_PLUGIN_ID.to_owned(),
        supported_operations: CommandKind::ALL
            .into_iter()
            .map(CommandKind::wire_name)
            .chain([REGISTER_HOTKEYS, UNREGISTER_HOTKEYS])
            .map(str::to_owned)
            .collect(),
    };
    let frame = serde_json::to_string(&request).expect("a request serializes");
    let reply = futures_lite::future::block_on(script.call_method(
        Some(BUS_NAME),
        OBJECT_PATH,
        Some(INTERFACE),
        "Hello",
        &frame,
    ))
    .expect("the daemon answers");
    let body: String = reply.body().deserialize().expect("a reply is one string");
    serde_json::from_str(&body).expect("a reply is one frame")
}

/// The daemon serves `app.tesseratiling.Tessera.KWin` in production, so the
/// script's `Hello` reaches it and the registered backend opens a session.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_kwin_script_endpoint_is_served_for_the_registered_backend() {
    let _turn = BUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !on_bus() {
        return;
    }
    let Some(script_path) = drifted_script(
        "platform_integrations::the_kwin_script_endpoint_is_served_for_the_registered_backend",
    ) else {
        return;
    };

    serve_integrations_for(kde_wayland(), &tessera_app::ProcessLanguage::default())
        .expect("the endpoint is served");
    // 1. A stranger (caller without `org.kde.KWin` ownership) is refused with the typed reason
    // and does not touch the backend status (only the compositor-name owner failing the check is
    // recorded), so the backend stays unavailable with `IntegrationAbsent` — never success.
    let stranger = futures_lite::future::block_on(
        zbus::connection::Builder::session()
            .method_timeout(Duration::from_secs(10))
            .build(),
    )
    .expect("the stranger reaches the bus");

    match hello(&stranger) {
        KWinReply::Refused { reason } => {
            assert!(
                reason.starts_with(PEER_UNVERIFIED),
                "expected unverified peer refusal, got {reason}"
            );
        }
        other => panic!("expected stranger to be refused, got {other:?}"),
    }

    // Only the owner of the compositor name failing the check is "the compositor unproven": any
    // other bus peer is refused without touching the status, so the
    // backend still reports the script absent, never success.
    let registry = backend_registry_for(kde_wayland()).expect("a registry");
    match registry.select(None) {
        Err(tessera_backend::BackendError::UnavailableBackend {
            reason:
                tessera_backend::UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::CompositorScript,
                },
            ..
        }) => {}
        other => panic!(
            "expected UnavailableBackend(IntegrationAbsent of the compositor script), got {other:?}"
        ),
    }

    // 2. The production gate is `OwnerProcessOrigin`: the owner of `org.kde.KWin` is admitted
    // only when its process is `/usr/bin/kwin_wayland`. This test process owns the name and is
    // not that binary, so it is refused with the executable named and the backend stays
    // unavailable. Admitting a real `kwin_wayland` is covered by the kwin-wayland profile.
    let compositor = futures_lite::future::block_on(
        zbus::connection::Builder::session()
            .method_timeout(Duration::from_secs(10))
            .name("org.kde.KWin")
            .build(),
    )
    .expect("the compositor reaches the bus and claims org.kde.KWin");

    match hello(&compositor) {
        KWinReply::Refused { reason } => {
            assert!(
                reason.contains(", not KWin"),
                "expected the not-kwin_wayland refusal, got {reason}"
            );
        }
        other => panic!("expected the impostor owner to be refused, got {other:?}"),
    }

    let registry = backend_registry_for(kde_wayland()).expect("a registry");
    match registry.select(None) {
        Err(tessera_backend::BackendError::UnavailableBackend {
            reason:
                tessera_backend::UnavailableReason::PeerUnverified {
                    kind: tessera_backend::IntegrationKind::CompositorScript,
                    detail,
                },
            ..
        }) => {
            assert!(detail.contains(", not KWin"), "{detail}");
        }
        other => panic!("expected UnavailableBackend(PeerUnverified), got {other:?}"),
    }

    // Read-only invariant: the drifted file on disk was never rewritten or cleaned up.
    assert_eq!(std::fs::read(&script_path).expect("read"), DRIFTED);
}

/// The refusal of a stranger's `Hello` reaches the daemon's log as the catalog's sentence in
/// the user's language (`log-warning-kwin-hello-unverified`), with the peer and the typed cause as
/// arguments, not as fixed English text of the KWin crate.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_stranger_hello_is_logged_in_the_users_language() {
    let _turn = BUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !on_bus() {
        return;
    }
    if drifted_script(
        "platform_integrations::a_refused_stranger_hello_is_logged_in_the_users_language",
    )
    .is_none()
    {
        return;
    }
    let log = LogCapture::default();
    let writer = log.clone();
    tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::new("warn"))
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish(),
    )
    .expect("no other test of this binary installs a global subscriber");

    serve_integrations_for(kde_wayland(), &tessera_app::ProcessLanguage::default())
        .expect("the endpoint is served");
    let stranger = futures_lite::future::block_on(
        zbus::connection::Builder::session()
            .method_timeout(Duration::from_secs(10))
            .build(),
    )
    .expect("the stranger reaches the bus");
    let peer = stranger
        .unique_name()
        .expect("a bus connection has a unique name")
        .to_string();
    let KWinReply::Refused { reason } = hello(&stranger) else {
        panic!("the stranger's Hello must be refused");
    };
    let detail = reason
        .strip_prefix(&format!("{PEER_UNVERIFIED}: "))
        .unwrap_or_else(|| panic!("unexpected refusal: {reason}"));

    let expected = tessera_app::resolve_locale_from_env()
        .localizer()
        .text_with_pairs(
            "log-warning-kwin-hello-unverified",
            &[("peer", peer), ("detail", detail.to_owned())],
        );
    assert!(
        !expected.starts_with("log-warning-"),
        "the catalog must carry the sentence, got the id back: {expected}"
    );
    let written = log.text();
    assert!(
        written.contains(&expected),
        "the log must carry the catalog sentence {expected:?}, got {written:?}"
    );
}
