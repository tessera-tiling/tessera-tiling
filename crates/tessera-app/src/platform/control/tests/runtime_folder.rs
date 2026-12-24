// SPDX-License-Identifier: GPL-3.0-or-later
//! The folder of the control port on Linux and macOS: which one it refuses, and that the commands
//! reach the program through the one the system names.

use std::cell::RefCell;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixListener;
use std::path::Path;

use tessera_app_test_support::harness::capture_logs;
use tessera_app_test_support::test_env::{is_rerun, rerun_with_env};
use tessera_control::{LocalRequest, ReadRequest, Request};

use super::super::transport::folder_of;
use super::super::{ControlPort, PendingOps, WireCommand, send_control_request, send_wire_command};

const SOCKET: &str = "tessera-control.sock";

/// The port does not start in `dir`, says so once in the log, and a command names `reason`.
fn assert_refused(dir: &Path, reason: &str) {
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let (port, log) = capture_logs("warn", || ControlPort::start_in(dir, waker));
    assert!(port.thread.is_none(), "the port started in {dir:?}");
    assert_eq!(
        log.matches("failed to start local control port").count(),
        1,
        "{log}"
    );

    let error = send_wire_command(dir, WireCommand::ReadSync).unwrap_err();
    assert!(
        error.detail().is_some_and(|detail| detail.contains(reason)),
        "{error:?}"
    );
}

#[test]
fn a_folder_behind_a_link_is_refused_on_both_ends() {
    let dir = tempfile::tempdir().expect("a folder");
    let (real, link) = (dir.path().join("real"), dir.path().join("link"));
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();

    assert_refused(&link, "not a folder of this user");

    assert_eq!(std::fs::read_dir(&real).unwrap().count(), 0);
}

#[test]
fn a_file_in_the_place_of_the_folder_is_refused_on_both_ends() {
    let dir = tempfile::tempdir().expect("a folder");
    let file = dir.path().join("file");
    std::fs::write(&file, "").unwrap();

    assert_refused(&file, "not a folder of this user");
}

#[test]
fn the_folder_of_another_user_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let own = rustix::process::geteuid().as_raw();

    assert!(folder_of(dir.path(), own).is_ok());
    let refused = folder_of(dir.path(), own + 1).unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::PermissionDenied);
}

/// The first length that no client can reach is refused at the start, not only by the client.
#[test]
fn a_path_that_is_too_long_for_a_socket_is_refused_on_both_ends() {
    let most = if cfg!(target_os = "macos") { 104 } else { 108 };
    let dir = tempfile::tempdir().expect("a folder");
    let taken = dir.path().join("x").join(SOCKET).as_os_str().len() - 1;
    let long = dir.path().join("x".repeat(most - taken));
    assert_eq!(long.join(SOCKET).as_os_str().as_bytes().len(), most);

    assert_refused(&long, "SUN_LEN");
}

/// The port starts as the program starts it, in the folder that the system names for a private
/// home, over the socket of a Tessera that crashed. Every command that asks the running program
/// has its answer from it.
#[test]
fn every_command_reaches_the_program_through_the_folder_of_the_system() {
    if !is_rerun() {
        // Not the temporary folder of the user: its path can be too long for a socket.
        let home = tempfile::tempdir_in("/tmp").expect("a private home");
        let status = rerun_with_env(
            &[
                "--exact",
                "platform::control::tests::runtime_folder::every_command_reaches_the_program_through_the_folder_of_the_system",
            ],
            &[
                ("HOME", home.path().as_os_str()),
                ("XDG_RUNTIME_DIR", home.path().join("run").as_os_str()),
            ],
            &[],
        );
        return assert!(status.success(), "{status}");
    }
    let home = std::path::PathBuf::from(std::env::var_os("HOME").expect("the private home"));
    let folder = crate::platform::dirs().unwrap().runtime_dir().unwrap();
    assert!(folder.starts_with(&home), "{folder:?} is not private");
    std::fs::create_dir_all(folder).unwrap();
    drop(UnixListener::bind(folder.join(SOCKET)).expect("the socket of a crash"));

    let config = home.join("tessera.yml");
    std::fs::write(&config, "layouts: [tall]\n").unwrap();
    let factory: &'static _ = Box::leak(Box::new(tessera_app_test_support::harness::Factory(
        std::sync::Arc::default(),
    )));
    let (session, _) = crate::wiring::App::load_with_registry_and_env(
        config,
        "en",
        &tessera_backend::BackendRegistry::new().register(factory),
        Box::new(crate::wiring::SystemClock),
        crate::wiring::StartupEnv::hermetic(),
    )
    .expect("the configuration loads");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start(Ok(waker));
    assert!(port.thread.is_some(), "the port did not start");

    let commands = std::thread::spawn(|| {
        [
            LocalRequest::Reload,
            LocalRequest::RunAction("cycle-layout".to_owned()),
            LocalRequest::ReadLayoutSuggestions,
            LocalRequest::ReadProfiles,
            LocalRequest::ReadSessions,
            LocalRequest::ReadSync,
            LocalRequest::ReloadAccess,
        ]
        .map(Request::Local)
        .into_iter()
        .chain([Request::Read(ReadRequest::ReadReconciliation)])
        .map(|request| (format!("{request:?}"), send_control_request(request)))
        .collect::<Vec<_>>()
    });
    let (session, pending) = (RefCell::new(session), RefCell::new(PendingOps::default()));
    while !commands.is_finished() {
        port.run_jobs(&session, &pending);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    for (request, reply) in commands.join().expect("the commands") {
        let reply = reply.unwrap_or_else(|error| panic!("{request}: {error:?}"));
        // Without the paid part these are refused, by the program and in its words.
        let core = ["Reload)", "RunAction", "ReadLayoutSuggestions"];
        if core.iter().any(|name| request.contains(name)) {
            assert!(reply.ok, "{request}: {reply:?}");
        }
    }
}
