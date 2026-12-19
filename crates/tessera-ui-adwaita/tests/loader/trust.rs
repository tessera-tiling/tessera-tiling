// SPDX-License-Identifier: GPL-3.0-or-later
//! Security hardening tests for libadwaita loading.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use tempfile::TempDir;

use crate::support::test_env;

use tessera_ui::LocationFault;
use tessera_ui_adwaita::platform::DEFAULT_LIBRARY;
use tessera_ui_adwaita::platform::loader::{
    Adw, FileFacts, FileKind, LoadError, ProcessTrust, TrustError, judge, verify,
};
use tessera_ui_adwaita::provider::session_library_from;

/// An unprivileged process; its user only matters to the file checks, which use [`me`].
const PLAIN: ProcessTrust<'static> = ProcessTrust {
    elevated: false,
    user: 1000,
    home: None,
};

fn mode(path: &Path, bits: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).expect("chmod");
}

fn trusted_dir() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    mode(dir.path(), 0o755);
    dir
}

#[test]
fn the_library_override_is_honoured_when_unprivileged() {
    assert_eq!(
        session_library_from(Some("/opt/custom/libadwaita-1.so.0"), &PLAIN),
        "/opt/custom/libadwaita-1.so.0"
    );
    assert_eq!(session_library_from(None, &PLAIN), DEFAULT_LIBRARY);
    assert_eq!(session_library_from(Some(""), &PLAIN), DEFAULT_LIBRARY);
}

/// Which ids make a process elevated is the root's rule (`tessera-app` `platform::trust`);
/// the plugin only honours the verdict it is given.
#[test]
fn the_library_override_is_ignored_when_elevated() {
    let elevated = ProcessTrust {
        elevated: true,
        ..PLAIN
    };
    assert_eq!(
        session_library_from(Some("/opt/custom/libadwaita-1.so.0"), &elevated),
        DEFAULT_LIBRARY,
        "elevated context must ignore override"
    );
}

#[test]
fn relative_library_override_is_ignored() {
    assert_eq!(
        session_library_from(Some("relative/libadwaita.so"), &PLAIN),
        DEFAULT_LIBRARY
    );
    assert_eq!(
        session_library_from(Some("./libadwaita.so"), &PLAIN),
        DEFAULT_LIBRARY
    );
}

#[test]
fn judge_evaluates_file_facts_correctly() {
    let user = 1000;

    // Trusted: root owned (0) or user owned (1000), not writable by others (0o755 or 0o644)
    let ok_root = FileFacts {
        kind: FileKind::Regular,
        mode: 0o755,
        owner: 0,
    };
    let ok_user = FileFacts {
        kind: FileKind::Regular,
        mode: 0o644,
        owner: user,
    };
    assert!(judge(&ok_root, FileKind::Regular, user).is_ok());
    assert!(judge(&ok_user, FileKind::Regular, user).is_ok());

    // Writable by group (0o020) or others (0o002)
    let world_writable = FileFacts {
        kind: FileKind::Regular,
        mode: 0o777,
        owner: user,
    };
    assert_eq!(
        judge(&world_writable, FileKind::Regular, user),
        Err(LocationFault::WritableByOthers)
    );

    let group_writable = FileFacts {
        kind: FileKind::Regular,
        mode: 0o775,
        owner: user,
    };
    assert_eq!(
        judge(&group_writable, FileKind::Regular, user),
        Err(LocationFault::WritableByOthers)
    );

    // Foreign owner (not root and not user)
    let foreign_owner = FileFacts {
        kind: FileKind::Regular,
        mode: 0o755,
        owner: 2000,
    };
    assert_eq!(
        judge(&foreign_owner, FileKind::Regular, user),
        Err(LocationFault::ForeignOwner)
    );

    // Wrong kind
    let dir = FileFacts {
        kind: FileKind::Directory,
        mode: 0o755,
        owner: user,
    };
    assert_eq!(
        judge(&dir, FileKind::Regular, user),
        Err(LocationFault::WrongKind)
    );
}

/// The user the checks run as: the owner of a file this process creates, so the tests do
/// not depend on the uid of the machine that runs them.
fn me() -> u32 {
    trusted_dir().path().metadata().expect("metadata").uid()
}

/// [`PLAIN`] judged as [`me`].
fn as_me() -> ProcessTrust<'static> {
    ProcessTrust {
        user: me(),
        ..PLAIN
    }
}

/// Runs `work` on its own thread and fails the test if it does not return: a FIFO that
/// parked the opener would otherwise hang the whole suite.
fn within_five_seconds<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the check blocked instead of refusing")
}

fn make_fifo(path: &Path) {
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).expect("path");
    // SAFETY: `c_path` is a valid NUL-terminated string that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o755) }, 0, "mkfifo");
}

/// The refusal of `verify` for `path` as `user`; a trusted file fails the test.
fn refused(path: &Path, user: u32) -> TrustError {
    match verify(path, user, None) {
        Err(error) => error,
        Ok(_) => panic!("{} was trusted", path.display()),
    }
}

#[test]
fn verify_refuses_world_writable_library_file() {
    let dir = trusted_dir();
    let lib_path = dir.path().join("libfake.so");
    std::fs::write(&lib_path, b"dummy").expect("write");
    mode(&lib_path, 0o777);

    match refused(&lib_path, me()) {
        TrustError::Unsafe {
            path,
            fault: LocationFault::WritableByOthers,
        } => assert!(
            path.ends_with("libfake.so"),
            "the file, not its directory, must be refused as writable by others: {path}"
        ),
        other => panic!("expected WritableByOthers on the file, got {other:?}"),
    }
}

#[test]
fn verify_refuses_world_writable_directory() {
    let dir = tempfile::tempdir().expect("tempdir");
    mode(dir.path(), 0o777); // world writable dir
    let lib_path = dir.path().join("libfake.so");
    std::fs::write(&lib_path, b"dummy").expect("write");
    mode(&lib_path, 0o755);

    match refused(&lib_path, me()) {
        TrustError::Unsafe {
            path,
            fault: LocationFault::WritableByOthers,
        } => assert!(
            !path.contains("libfake.so"),
            "the directory must be the refused object: {path}"
        ),
        other => panic!("expected WritableByOthers on the directory, got {other:?}"),
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn verify_refuses_a_directory_of_another_owner() {
    if me() == 0 {
        test_env::skip(
            "verify_refuses_a_directory_of_another_owner",
            "root owns everything the check accepts, so no owner is foreign",
        );
        return;
    }
    let dir = trusted_dir();
    let lib_path = dir.path().join("libfake.so");
    std::fs::write(&lib_path, b"dummy").expect("write");
    mode(&lib_path, 0o755);

    // The check is told the user is somebody else: the directory is judged before the file.
    match refused(&lib_path, me() + 1) {
        TrustError::Unsafe {
            path,
            fault: LocationFault::ForeignOwner,
        } => assert!(
            !path.contains("libfake.so"),
            "the directory, not the file, must be refused as foreign: {path}"
        ),
        other => panic!("expected ForeignOwner on the directory, got {other:?}"),
    }
}

#[test]
fn a_fifo_in_place_of_the_library_is_refused_without_blocking() {
    let dir = trusted_dir();
    let lib_path = dir.path().join("libfake.so");
    make_fifo(&lib_path);

    let user = me();
    match within_five_seconds(move || verify(&lib_path, user, None).map(|_| ())) {
        Err(TrustError::Unsafe {
            path,
            fault: LocationFault::WrongKind,
        }) => assert!(path.ends_with("libfake.so"), "{path}"),
        other => panic!("a FIFO must be refused as the wrong kind, got {other:?}"),
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_verified_descriptor_keeps_the_inode_that_was_checked_after_the_path_is_swapped() {
    use std::io::Read;

    let dir = trusted_dir();
    let lib_path = dir.path().join("libfake.so");
    std::fs::write(&lib_path, b"checked").expect("write");
    mode(&lib_path, 0o755);
    let mut verified = verify(&lib_path, me(), None).expect("trusted file");

    // An attacker with write access replaces the path after the check.
    let planted = dir.path().join("planted");
    std::fs::write(&planted, b"planted").expect("write");
    mode(&planted, 0o755);
    std::fs::rename(&planted, &lib_path).expect("swap");
    assert_eq!(std::fs::read(&lib_path).expect("read path"), b"planted");

    // What the loader opens as /proc/self/fd/<n> is still the file that was judged.
    let mut through_descriptor = String::new();
    std::fs::File::open(format!(
        "/proc/self/fd/{}",
        std::os::fd::AsRawFd::as_raw_fd(&verified.file)
    ))
    .expect("open descriptor path")
    .read_to_string(&mut through_descriptor)
    .expect("read");
    assert_eq!(through_descriptor, "checked");
    let mut direct = String::new();
    verified.file.read_to_string(&mut direct).expect("read");
    assert_eq!(direct, "checked");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn open_refuses_an_unsafe_path_end_to_end() {
    let dir = trusted_dir();
    let lib_path = dir.path().join("libfake.so");
    std::fs::write(&lib_path, b"dummy").expect("write");
    mode(&lib_path, 0o777);
    let path = lib_path.to_str().expect("utf-8 path").to_owned();
    match Adw::open(&path, &as_me()) {
        Err(LoadError::Trust(TrustError::Unsafe {
            path,
            fault: LocationFault::WritableByOthers,
        })) => assert!(path.ends_with("libfake.so"), "{path}"),
        Err(other) => panic!("a world-writable file must be refused as such, got {other:?}"),
        Ok(_) => panic!("a world-writable file must not be opened"),
    }

    let fifo = dir.path().join("libfifo.so");
    make_fifo(&fifo);
    let fifo = fifo.to_str().expect("utf-8 path").to_owned();
    let trust = as_me();
    match within_five_seconds(move || Adw::open(&fifo, &trust).map(|_| ())) {
        Err(LoadError::Trust(TrustError::Unsafe {
            path,
            fault: LocationFault::WrongKind,
        })) => assert!(path.ends_with("libfifo.so"), "{path}"),
        other => panic!("a FIFO must not be opened, got {other:?}"),
    }
}
