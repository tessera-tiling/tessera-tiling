// SPDX-License-Identifier: GPL-3.0-or-later
//! The text of the configuration file, read while other programs may replace it.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

/// The largest configuration file Tessera reads: 1 MiB.
///
/// A real file is a few kilobytes (the reference sample is under 10 KiB);
/// the ceiling leaves two orders of magnitude of headroom while keeping a
/// hostile or runaway file from being loaded whole into the daemon.
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// How often a read is tried while the file looks refused or absent, and the pause between tries.
const READ_ATTEMPTS: u32 = 5;
const READ_PAUSE: Duration = Duration::from_millis(2);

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

/// How often a file that was there is asked for before it counts as removed, and the pause
/// between: one second together.
const REMOVED_ATTEMPTS: u32 = 50;
const REMOVED_PAUSE: Duration = Duration::from_millis(20);
/// How long ago the file of a replace was written at most.
const REPLACE_AGE: Duration = Duration::from_secs(10);

/// The text of the configuration file, `None` when there is none.
///
/// A file that is away while `known` (the session read it before), or while its folder holds the
/// file of a replace, is asked for again for one second, with `pause` between: only then did
/// somebody remove it. The session waits so once for a removed file, then it is not known any more.
pub fn read_present_config_text(
    path: &Path,
    known: bool,
    pause: &dyn Fn(Duration),
) -> std::io::Result<Option<String>> {
    for attempt in 0.. {
        match read_config_text(path) {
            Ok(text) => return Ok(Some(text)),
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            Err(_) => {}
        }
        if attempt == REMOVED_ATTEMPTS || !(known || replace_in_progress(path)) {
            break;
        }
        pause(REMOVED_PAUSE);
    }
    Ok(None)
}

/// Whether the folder of `path` holds a file that a program writes before it renames it to
/// `path`: a temporary one, or one named after it, as `tessera.yml.new` or `.tessera.yml.swp`.
/// Such a file was just written; an older one, as a `tessera.yml.bak`, is a copy that stays.
fn replace_in_progress(path: &Path) -> bool {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    let name = name.to_string_lossy();
    fs::read_dir(folder).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let file = entry.file_name();
            let file = file.to_string_lossy();
            file != name
                && (file.starts_with(".tmp") || file.contains(&*name))
                && entry
                    .metadata()
                    .and_then(|data| data.modified())
                    .is_ok_and(|at| at.elapsed().is_ok_and(|age| age < REPLACE_AGE))
        })
    })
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

    /// Reads a file that is away, and that `pause` number `back` puts in place, in a folder that
    /// holds `sibling`: the text and the number of pauses.
    fn read_away(known: bool, sibling: &str, back: u32) -> (Option<String>, u32) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tessera.yml");
        std::fs::write(folder.path().join(sibling), "layouts: []\n").unwrap();
        let pauses = std::cell::Cell::new(0);
        let text = super::read_present_config_text(&path, known, &|_| {
            pauses.set(pauses.get() + 1);
            if pauses.get() == back {
                std::fs::rename(folder.path().join(sibling), &path).unwrap();
            }
        });
        (text.unwrap(), pauses.get())
    }

    #[test]
    fn a_known_file_is_waited_for_until_it_counts_as_removed() {
        let text = Some("layouts: []\n".to_owned());
        assert_eq!(read_away(true, "other", 10), (text, 10));
        assert_eq!(
            read_away(true, "other", u32::MAX),
            (None, super::REMOVED_ATTEMPTS)
        );
    }

    #[test]
    fn a_start_waits_only_while_the_folder_holds_a_replace() {
        let text = Some("layouts: []\n".to_owned());
        assert_eq!(read_away(false, "other", 10), (None, 0));
        for sibling in ["tessera.yml.new", ".tessera.yml.swp", ".tmpAb12"] {
            assert_eq!(read_away(false, sibling, 10), (text.clone(), 10));
        }
    }

    #[test]
    fn a_start_does_not_wait_for_an_old_copy_beside_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let copy = std::fs::File::create(folder.path().join("tessera.yml.bak")).unwrap();
        let written = std::time::SystemTime::now() - 2 * super::REPLACE_AGE;
        copy.set_modified(written).unwrap();
        let path = folder.path().join("tessera.yml");
        let text = super::read_present_config_text(&path, false, &|_| panic!("it waits"));
        assert_eq!(text.unwrap(), None);
    }
}
