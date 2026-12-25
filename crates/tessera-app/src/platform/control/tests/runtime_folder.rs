// SPDX-License-Identifier: GPL-3.0-or-later
//! The folder of the control port on Linux and macOS: which one it refuses, and that the commands
//! reach the program through the one the system names.

use std::cell::RefCell;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixListener;
use std::path::Path;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_app_test_support::harness::capture_logs;
use tessera_app_test_support::test_env::{is_rerun, rerun_with_env};
use tessera_control::{LocalRequest, ReadRequest, Request};

use super::super::transport::{connect, folder_of};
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
    assert_refused(&link.join(""), "not a folder of this user");

    assert_eq!(std::fs::read_dir(&real).unwrap().count(), 0);
}

/// A Linux login makes one folder for GNOME, KDE and Xfce alike: mode 0700, with the sockets of
/// other programs in it. A setting can name it with a slash at the end.
#[test]
fn the_folder_of_a_login_is_accepted_and_the_rest_of_it_stays() {
    use std::os::unix::fs::PermissionsExt;
    let login = tempfile::tempdir().expect("a folder");
    let private = std::fs::Permissions::from_mode(0o700);
    std::fs::set_permissions(login.path(), private).unwrap();
    let mode = || login.path().metadata().unwrap().permissions().mode() & 0o777;
    let bus = login.path().join("bus");
    let _bus = UnixListener::bind(&bus).expect("the socket of another program");

    for dir in [login.path().to_path_buf(), login.path().join("")] {
        let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
        let port = ControlPort::start_in(&dir, waker);
        assert!(port.thread.is_some(), "the port did not start in {dir:?}");
        assert!(connect(&dir).is_ok(), "no command reaches {dir:?}");
    }

    assert_eq!(mode(), 0o700);
    assert!(std::os::unix::net::UnixStream::connect(&bus).is_ok());
}

/// The real folder of the desktop session, where there is one.
#[test]
#[cfg(target_os = "linux")]
fn the_folder_of_the_session_on_this_system_is_accepted() {
    let own = rustix::process::geteuid().as_raw();
    let dir = std::path::PathBuf::from(format!("/run/user/{own}"));
    if !dir.exists() {
        return eprintln!("not checked: no session of this user has a folder here");
    }
    folder_of(&dir, own).expect("the folder of the session");
    println!("accepted: {}", dir.display());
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
                "--nocapture",
            ],
            &[
                ("HOME", home.path().as_os_str()),
                ("XDG_RUNTIME_DIR", home.path().join("run").as_os_str()),
            ],
            &[],
        );
        return assert!(status.success(), "{status}");
    }
    crate::platform::use_session_folders();
    let home = std::path::PathBuf::from(std::env::var_os("HOME").expect("the private home"));
    let folder = crate::platform::dirs().unwrap().runtime_dir().unwrap();
    assert!(folder.starts_with(&home), "{folder:?} is not private");
    println!("socket: {}", folder.join(SOCKET).display());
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
    let (waker, wakes) = crate::platform::wake_channel().expect("a wake channel");
    let woken = wakes.reader().unwrap().expect("the end to wait on");
    let port = ControlPort::start(Ok(waker.clone()));
    assert!(port.thread.is_some(), "the port did not start");

    let (replies, answered) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let all = [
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
        .collect::<Vec<_>>();
        let _ = replies.send(all);
        waker.wake();
    });
    let (session, pending) = (RefCell::new(session), RefCell::new(PendingOps::default()));
    let limit = Timespec {
        tv_sec: 10,
        tv_nsec: 0,
    };
    let all = loop {
        port.run_jobs(&session, &pending);
        if let Ok(all) = answered.try_recv() {
            break all;
        }
        let mut ends = [PollFd::new(&woken, PollFlags::IN)];
        let ready = rustix::io::retry_on_intr(|| poll(&mut ends, Some(&limit))).unwrap();
        assert_eq!(ready, 1, "nothing woke the program");
        assert!(wakes.drain(), "the wake channel broke");
    };

    for (request, reply) in all {
        let reply = reply.unwrap_or_else(|error| panic!("{request}: {error:?}"));
        // Without the paid part these are refused, by the program and in its words.
        let core = ["Reload)", "RunAction", "ReadLayoutSuggestions"];
        if core.iter().any(|name| request.contains(name)) {
            assert!(reply.ok, "{request}: {reply:?}");
        }
    }
}
