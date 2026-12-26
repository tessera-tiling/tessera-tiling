// SPDX-License-Identifier: GPL-3.0-or-later
//! The last step of an atomic save: the finished temporary file takes the place of the old one.

use std::io;
use std::path::Path;
use std::time::Duration;

use tempfile::NamedTempFile;

/// Windows refuses to replace a file that another program has open, such as a virus scanner or a
/// backup. Half a second in all: a quit saves up to three files, and Windows ends a program five
/// seconds after it asked it to quit.
const TRIES: u32 = 10;
const PAUSE: Duration = Duration::from_millis(50);

/// Replaces `path` with `temp`, and waits a short time for a program that has `path` open.
///
/// # Errors
/// The error of the last try. `path` is then as before and `temp` is gone.
pub fn replace_file(temp: NamedTempFile, path: &Path) -> io::Result<()> {
    replace_checked(temp, path, &|| Ok(()), |source| source)
}

/// [`replace_file`] that runs `check` before each try, as the file can change while it waits.
///
/// # Errors
/// Returns the first refusal from `check` or the final replacement error mapped by `failed`.
pub fn replace_checked<E>(
    mut temp: NamedTempFile,
    path: &Path,
    check: &dyn Fn() -> Result<(), E>,
    failed: impl Fn(io::Error) -> E,
) -> Result<(), E> {
    let mut left = TRIES;
    loop {
        check()?;
        match temp.persist(path) {
            Ok(_) => return Ok(()),
            Err(refused) if left > 0 && is_open_elsewhere(&refused.error) => {
                left -= 1;
                temp = refused.file;
                std::thread::sleep(PAUSE);
            }
            Err(refused) => return Err(failed(refused.error)),
        }
    }
}

/// `ERROR_ACCESS_DENIED` and `ERROR_SHARING_VIOLATION`. Other systems replace an open file.
fn is_open_elsewhere(error: &io::Error) -> bool {
    cfg!(windows) && matches!(error.raw_os_error(), Some(5 | 32))
}
