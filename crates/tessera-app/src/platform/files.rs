// SPDX-License-Identifier: GPL-3.0-or-later
//! File access that differs by operating system.

use std::fs::File;
use std::path::Path;

/// Opens `path` for reading and refuses anything but a regular file.
///
/// Discovery only lists regular files, but the script is re-opened by path
/// later: on unix `O_NOFOLLOW` refuses a symlink swapped in meanwhile and
/// `O_NONBLOCK` keeps a swapped-in FIFO from parking the caller in `open`.
/// shortcut: Windows opens through links; discovery's regular-file filter is the
/// only guard there, upgrade if a reparse-point check is needed.
pub fn open_regular_file(path: &Path) -> std::io::Result<File> {
    #[cfg(unix)]
    let file = {
        use rustix::fs::{Mode, OFlags};
        File::from(rustix::fs::open(
            path,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )?)
    };
    #[cfg(not(unix))]
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
    }
    Ok(file)
}

/// Whether the directory of `file` lists exactly that name. macOS and Windows also find a file
/// under a name that differs in upper and lower case.
pub fn is_listed(file: &Path) -> std::io::Result<bool> {
    let directory = file.parent().unwrap_or(Path::new("."));
    let entries = match std::fs::read_dir(directory) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        entries => entries?,
    };
    for entry in entries {
        if Some(entry?.file_name().as_os_str()) == file.file_name() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What tells the directory `path` from another one that is put in its place. The device number is
/// not in it: it can change when the disk is mounted again.
/// shortcut: Windows gives only the creation time, and a directory made again within 15 seconds can
/// get the old one; read the file index there if that must be told too.
pub fn directory_identity(path: &Path) -> Option<String> {
    let meta = path.metadata().ok()?;
    #[cfg(unix)]
    let number = std::os::unix::fs::MetadataExt::ino(&meta);
    #[cfg(not(unix))]
    let number = 0;
    let created = meta.created().ok()?;
    let created = created.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!("{number}-{}", created.as_nanos()))
}

/// Flushes the directory holding a file, which holds its rename.
///
/// Only Unix has a directory handle to flush. Windows cannot open a
/// directory as a file without `FILE_FLAG_BACKUP_SEMANTICS`, and
/// `FlushFileBuffers` needs a handle with write access, so the flush
/// there always fails and would report a failure after the replacement
/// already happened. The NTFS journal records the directory change on
/// its own, so nothing is lost by not flushing it.
pub fn flush_directory(directory: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        File::open(directory).and_then(|handle| handle.sync_all())
    }
    #[cfg(not(unix))]
    {
        let _ = directory;
        Ok(())
    }
}
