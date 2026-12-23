// SPDX-License-Identifier: Elastic-2.0
//! User-only Unix socket substrate for the daemon's MCP listener.
//!
//! Security model: the parent directory is `0700` and owned by the daemon's
//! uid, so the socket is unreachable by other users even in the instant
//! between `bind` and the `chmod 0600` (no process-global `umask` games in a
//! threaded daemon). Every accepted peer is checked with `SO_PEERCRED`.

#[cfg(unix)]
use std::fs::{self, DirBuilder};
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

#[cfg(unix)]
use rustix::process::geteuid;
#[cfg(unix)]
use tessera_control::peer::PeerError;

#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    #[error("no runtime directory available")]
    NoRuntimeDir,
    #[error("socket directory has unsafe permissions: {0:o}")]
    UnsafeDirectory(u32),
    #[error("another daemon already listens on {0}")]
    AlreadyRunning(PathBuf),
    #[cfg(unix)]
    #[error(transparent)]
    Peer(#[from] PeerError),
    #[error("socket is not a socket owned by uid {owner} (found uid {found})")]
    ForeignSocket { found: u32, owner: u32 },
    #[error(transparent)]
    Io(#[from] io::Error),
}

static RUNTIME_DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();

/// Installs the per-user runtime directory the composition root read, returning false
/// on subsequent calls.
pub fn install_runtime_dir(dir: Option<PathBuf>) -> bool {
    RUNTIME_DIR.set(dir).is_ok()
}

/// The installed runtime directory, or `None` before installation.
pub fn default_runtime_dir() -> Option<PathBuf> {
    RUNTIME_DIR.get().cloned().flatten()
}

/// `<runtime_dir>/tessera/mcp.sock`; the runtime directory must be absolute
/// (`XDG_RUNTIME_DIR` semantics).
pub fn socket_path(runtime_dir: Option<&Path>) -> Result<PathBuf, IpcError> {
    match runtime_dir {
        Some(dir) if dir.is_absolute() => Ok(dir.join("tessera").join("mcp.sock")),
        _ => Err(IpcError::NoRuntimeDir),
    }
}

/// Binds a user-only listener, replacing a stale socket but never a live one.
#[cfg(unix)]
pub fn bind(path: &Path) -> Result<UnixListener, IpcError> {
    let dir = path.parent().ok_or(IpcError::NoRuntimeDir)?;
    ensure_private_directory(dir)?;
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_socket() => match UnixStream::connect(path) {
            Ok(_) => return Err(IpcError::AlreadyRunning(path.to_path_buf())),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
                ) =>
            {
                fs::remove_file(path)?;
            }
            Err(e) => return Err(e.into()),
        },
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "path exists and is not a socket",
            )
            .into());
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

#[cfg(unix)]
fn ensure_private_directory(dir: &Path) -> Result<(), IpcError> {
    match fs::symlink_metadata(dir) {
        Ok(meta) => check_private_directory(&meta, geteuid().as_raw()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
            // `recursive` applies the mode to every created level; tighten the leaf regardless of umask.
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

/// A real directory (not a symlink) owned by `owner` with no group or other access.
#[cfg(unix)]
fn check_private_directory(meta: &fs::Metadata, owner: u32) -> Result<(), IpcError> {
    let mode = meta.mode() & 0o777;
    if !meta.is_dir() || meta.uid() != owner || mode & 0o077 != 0 {
        return Err(IpcError::UnsafeDirectory(mode));
    }
    Ok(())
}

/// The client's view of the daemon's endpoint, before it connects: the parent
/// directory is private and owned by this process's euid (as `bind` leaves it)
/// and the path is a socket owned by it. It never creates anything.
#[cfg(unix)]
pub fn verify_endpoint(socket: &Path) -> Result<(), IpcError> {
    verify_endpoint_as(socket, geteuid().as_raw())
}

/// [`verify_endpoint`] against an explicit uid.
#[cfg(unix)]
pub fn verify_endpoint_as(socket: &Path, owner: u32) -> Result<(), IpcError> {
    let dir = socket.parent().ok_or(IpcError::NoRuntimeDir)?;
    check_private_directory(&fs::symlink_metadata(dir)?, owner)?;
    verify_socket_as(socket, owner)
}

/// The file rule of [`verify_endpoint_as`] alone: `socket` is a socket (not a
/// symlink or a regular file) owned by `owner`.
#[cfg(unix)]
pub fn verify_socket_as(socket: &Path, owner: u32) -> Result<(), IpcError> {
    let meta = fs::symlink_metadata(socket)?;
    if !meta.file_type().is_socket() || meta.uid() != owner {
        return Err(IpcError::ForeignSocket {
            found: meta.uid(),
            owner,
        });
    }
    Ok(())
}

#[cfg(any(test, windows))]
pub(crate) mod pipe_policy;

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;
#[cfg(windows)]
pub use windows::{Listener, Stream, endpoint, verify_peer};
#[cfg(windows)]
pub(crate) use windows::{current_user, pipe_owner, verify_server_session};

#[cfg(unix)]
pub use tessera_control::peer::verify_peer;
#[cfg(unix)]
pub type Stream = UnixStream;
#[cfg(unix)]
pub type PeerFailure = PeerError;
#[cfg(windows)]
pub type PeerFailure = io::Error;

#[cfg(unix)]
pub fn endpoint() -> Result<PathBuf, IpcError> {
    socket_path(default_runtime_dir().as_deref())
}

#[cfg(unix)]
pub struct Listener(tokio::net::UnixListener);

#[cfg(unix)]
impl Listener {
    pub fn bind(path: &Path) -> Result<Self, IpcError> {
        let listener = bind(path)?;
        listener.set_nonblocking(true)?;
        Ok(Self(tokio::net::UnixListener::from_std(listener)?))
    }
    pub async fn accept(&mut self) -> io::Result<Stream> {
        self.0.accept().await?.0.into_std()
    }
}
