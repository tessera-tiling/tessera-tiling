// SPDX-License-Identifier: GPL-3.0-or-later
//! The text of the configuration file, read while other programs may replace it.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// The largest configuration file Tessera reads: 1 MiB.
///
/// A real file is a few kilobytes (the reference sample is under 10 KiB);
/// the ceiling leaves two orders of magnitude of headroom while keeping a
/// hostile or runaway file from being loaded whole into the daemon.
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// How often a read is tried while the file looks refused or absent, and the pause between tries.
const READ_ATTEMPTS: u32 = 5;
const READ_PAUSE: std::time::Duration = std::time::Duration::from_millis(2);

/// Reads the configuration file at `path`, refusing one past
/// `MAX_CONFIG_BYTES` (1 MiB) with [`ErrorKind::InvalidData`] after reading at most
/// one byte beyond the ceiling.
///
/// While another program renames a new file over this one, Windows can refuse the read or
/// show no file. Such an answer is asked again for a few milliseconds; one that stays is returned.
pub fn read_config_text(path: &Path) -> std::io::Result<String> {
    read_settled(|| read_once(path))
}

fn read_settled(mut read: impl FnMut() -> std::io::Result<String>) -> std::io::Result<String> {
    for _ in 1..READ_ATTEMPTS {
        match read() {
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::PermissionDenied | ErrorKind::NotFound
                ) =>
            {
                std::thread::sleep(READ_PAUSE);
            }
            settled => return settled,
        }
    }
    read()
}

fn read_once(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err(std::io::Error::new(
            ErrorKind::InvalidData,
            format!("file exceeds the {MAX_CONFIG_BYTES}-byte configuration limit"),
        ));
    }
    String::from_utf8(bytes).map_err(|error| std::io::Error::new(ErrorKind::InvalidData, error))
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;

    /// Reads through [`super::read_settled`] a file that answers `error` for `refusals` tries.
    fn read_after(refusals: u32, error: ErrorKind) -> (std::io::Result<String>, u32) {
        let mut tries = 0;
        let read = super::read_settled(|| {
            tries += 1;
            if tries <= refusals {
                Err(error.into())
            } else {
                Ok("layouts: []\n".to_owned())
            }
        });
        (read, tries)
    }

    #[test]
    fn a_read_refused_during_a_replace_returns_the_file() {
        for error in [ErrorKind::PermissionDenied, ErrorKind::NotFound] {
            assert_eq!(read_after(2, error).0.unwrap(), "layouts: []\n");
        }
    }

    #[test]
    fn a_refusal_that_stays_is_returned_after_a_bounded_number_of_tries() {
        for error in [ErrorKind::PermissionDenied, ErrorKind::NotFound] {
            let (read, tries) = read_after(u32::MAX, error);
            assert_eq!(read.unwrap_err().kind(), error);
            assert_eq!(tries, super::READ_ATTEMPTS);
        }
    }

    #[test]
    fn another_read_error_is_returned_at_once() {
        let (read, tries) = read_after(u32::MAX, ErrorKind::InvalidData);
        assert_eq!(read.unwrap_err().kind(), ErrorKind::InvalidData);
        assert_eq!(tries, 1);
    }
}
