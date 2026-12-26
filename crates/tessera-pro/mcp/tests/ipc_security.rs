// SPDX-License-Identifier: Elastic-2.0
use std::fs;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use tessera_mcp::ipc::{
    IpcError, bind, socket_path, verify_endpoint, verify_endpoint_as, verify_socket_as,
};

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn bind_creates_directory_0700_and_socket_0600() {
    let runtime = tempfile::tempdir().unwrap();
    let path = socket_path(Some(runtime.path())).unwrap();
    let _listener = bind(&path).unwrap();
    assert_eq!(mode(path.parent().unwrap()), 0o700);
    assert_eq!(mode(&path), 0o600);
    assert!(fs::metadata(&path).unwrap().file_type().is_socket());
}

#[test]
fn bind_refuses_a_directory_with_group_or_other_access() {
    let runtime = tempfile::tempdir().unwrap();
    let path = socket_path(Some(runtime.path())).unwrap();
    let dir = path.parent().unwrap();
    fs::DirBuilder::new().mode(0o755).create(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
    match bind(&path) {
        Err(IpcError::UnsafeDirectory(0o755)) => {}
        other => panic!("expected UnsafeDirectory(0o755), got {other:?}"),
    }
}

#[test]
fn bind_removes_a_stale_socket_but_not_a_live_one() {
    let runtime = tempfile::tempdir().unwrap();
    let path = socket_path(Some(runtime.path())).unwrap();
    drop(bind(&path).unwrap()); // dropping leaves the socket file behind: stale
    assert!(path.exists());
    let live = bind(&path).expect("a stale socket is replaced");
    match bind(&path) {
        Err(IpcError::AlreadyRunning(p)) => assert_eq!(p, path),
        other => panic!("expected AlreadyRunning, got {other:?}"),
    }
    UnixStream::connect(&path).expect("the live socket must survive the second bind");
    drop(live);
}

#[test]
fn bind_never_removes_a_non_socket_file() {
    let runtime = tempfile::tempdir().unwrap();
    let path = socket_path(Some(runtime.path())).unwrap();
    fs::DirBuilder::new()
        .mode(0o700)
        .create(path.parent().unwrap())
        .unwrap();
    fs::write(&path, b"precious").unwrap();
    assert!(matches!(bind(&path), Err(IpcError::Io(_))));
    assert_eq!(fs::read(&path).unwrap(), b"precious");
}

#[test]
fn socket_path_requires_an_absolute_runtime_dir() {
    assert!(matches!(socket_path(None), Err(IpcError::NoRuntimeDir)));
    assert!(matches!(
        socket_path(Some(Path::new("relative/dir"))),
        Err(IpcError::NoRuntimeDir)
    ));
}

fn foreign_uid() -> u32 {
    rustix::process::geteuid().as_raw().wrapping_add(1)
}

#[test]
fn verify_endpoint_accepts_what_bind_made() {
    let runtime = tempfile::tempdir().unwrap();
    let path = socket_path(Some(runtime.path())).unwrap();
    let _listener = bind(&path).unwrap();
    verify_endpoint(&path).expect("a bound socket in its private directory is trusted");
}

#[test]
fn verify_endpoint_refuses_a_socket_and_directory_of_another_uid() {
    let runtime = tempfile::tempdir().unwrap();
    let path = socket_path(Some(runtime.path())).unwrap();
    let _listener = bind(&path).unwrap();
    // The directory is checked first: it is not the injected uid's.
    assert!(matches!(
        verify_endpoint_as(&path, foreign_uid()),
        Err(IpcError::UnsafeDirectory(0o700))
    ));
}

#[test]
fn verify_endpoint_refuses_a_socket_of_another_uid_in_our_own_directory() {
    let runtime = tempfile::tempdir().unwrap();
    let path = socket_path(Some(runtime.path())).unwrap();
    let _listener = bind(&path).unwrap();
    // Same private directory, but the socket's owner is not the expected one:
    // check the file rule alone by trusting the directory's real owner.
    let dir_owner = fs::metadata(path.parent().unwrap()).unwrap().uid();
    verify_endpoint_as(&path, dir_owner).expect("owner matches");
    assert!(matches!(
        verify_socket_as(&path, dir_owner.wrapping_add(1)),
        Err(IpcError::ForeignSocket { .. })
    ));
}

#[test]
fn verify_endpoint_refuses_a_directory_open_to_group_or_other() {
    let runtime = tempfile::tempdir().unwrap();
    let dir = runtime.path().join("tessera");
    fs::DirBuilder::new().mode(0o755).create(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    let path = dir.join("mcp.sock");
    let _listener = UnixListener::bind(&path).unwrap();
    assert!(matches!(
        verify_endpoint(&path),
        Err(IpcError::UnsafeDirectory(0o755))
    ));
}

#[test]
fn verify_endpoint_refuses_a_regular_file_and_a_symlinked_directory() {
    let runtime = tempfile::tempdir().unwrap();
    let dir = runtime.path().join("tessera");
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let file = dir.join("mcp.sock");
    fs::write(&file, b"not a socket").unwrap();
    assert!(matches!(
        verify_endpoint(&file),
        Err(IpcError::ForeignSocket { .. })
    ));

    let real = runtime.path().join("real");
    fs::DirBuilder::new().mode(0o700).create(&real).unwrap();
    let _listener = UnixListener::bind(real.join("mcp.sock")).unwrap();
    let link = runtime.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(matches!(
        verify_endpoint(&link.join("mcp.sock")),
        Err(IpcError::UnsafeDirectory(_))
    ));
}

#[test]
fn verify_endpoint_never_creates_the_directory() {
    let runtime = tempfile::tempdir().unwrap();
    let path = socket_path(Some(runtime.path())).unwrap();
    match verify_endpoint(&path) {
        Err(IpcError::Io(error)) => assert_eq!(error.kind(), std::io::ErrorKind::NotFound),
        other => panic!("expected NotFound, got {other:?}"),
    }
    assert!(!path.parent().unwrap().exists());
}

#[test]
fn verify_endpoint_refuses_a_parent_that_is_not_a_directory() {
    let runtime = tempfile::tempdir().unwrap();
    let parent = runtime.path().join("tessera");
    fs::write(&parent, b"a file where the directory belongs").unwrap();
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(matches!(
        verify_endpoint(&parent.join("mcp.sock")),
        Err(IpcError::UnsafeDirectory(0o600))
    ));
}

/// Group access alone (no `other` bits) is still refused: the mask must cover
/// the group bits, not only `other`.
#[test]
fn bind_and_verify_endpoint_refuse_a_directory_with_group_access_only() {
    for bits in [0o710, 0o750, 0o770] {
        let runtime = tempfile::tempdir().unwrap();
        let dir = runtime.path().join("tessera");
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(bits)).unwrap();
        let path = dir.join("mcp.sock");
        match bind(&path) {
            Err(IpcError::UnsafeDirectory(found)) => assert_eq!(found, bits),
            other => panic!("bind: expected UnsafeDirectory({bits:o}), got {other:?}"),
        }
        let _listener = UnixListener::bind(&path).unwrap();
        match verify_endpoint(&path) {
            Err(IpcError::UnsafeDirectory(found)) => assert_eq!(found, bits),
            other => panic!("verify: expected UnsafeDirectory({bits:o}), got {other:?}"),
        }
    }
}

#[test]
fn socket_path_joins_a_tmpdir_style_directory_with_a_trailing_slash() {
    let path = socket_path(Some(Path::new("/var/folders/ab/cd/T/"))).unwrap();
    assert_eq!(path, Path::new("/var/folders/ab/cd/T/tessera/mcp.sock"));
}

/// The runtime folder on macOS leaves the socket path within `sockaddr_un.sun_path` (104 bytes
/// including the NUL) for a user name of 35 bytes.
#[cfg(unix)]
#[test]
fn socket_path_in_the_macos_runtime_folder_fits_sun_path() {
    let run = format!(
        "/Users/{}/Library/Application Support/Tessera/Run",
        "u".repeat(35)
    );
    let path = socket_path(Some(Path::new(&run))).unwrap();
    assert!(path.as_os_str().len() < 104, "{path:?}");
}
