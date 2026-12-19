// SPDX-License-Identifier: GPL-3.0-or-later
//! The trust check of a library file. The privilege it is judged with comes from the
//! composition root, in the session facts.

use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use tessera_ui::trust::{TrustError, Verified};

/// Resolves `path` (symlinks followed), opens the file once and refuses it, or a directory
/// it is reached through, that `user` cannot trust ([`tessera_ui::trust::judge`]); the rule is
/// [`tessera_ui::trust::verify`], this supplies the descriptor open and the mode and owner
/// of a [`Metadata`](std::fs::Metadata). Nothing is mapped: the caller hands
/// [`Verified::file`] to the loader as `/proc/self/fd/<n>` and keeps it open for the life of
/// the mapping.
///
/// # Errors
///
/// [`TrustError::Missing`] when nothing is there (a dangling link included),
/// [`TrustError::Unsafe`] naming the offending object,
/// [`TrustError::CannotOpen`] when the file system refuses to open it.
pub fn verify(path: &Path, user: u32, home: Option<&Path>) -> Result<Verified, TrustError> {
    tessera_ui::trust::verify(
        path,
        user,
        home,
        |resolved| {
            // `NOFOLLOW`: the path is already resolved, so a link here was planted meanwhile;
            // `NONBLOCK`: a FIFO swapped in must not park the caller in `open`.
            std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
                .open(resolved)
        },
        |metadata| (metadata.mode(), metadata.uid()),
    )
}
