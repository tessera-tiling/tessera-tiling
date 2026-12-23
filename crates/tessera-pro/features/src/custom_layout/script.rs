// SPDX-License-Identifier: Elastic-2.0
//! Custom-layout scripts: the files the user ships and the one owning an output.

use std::io::Read;
use std::path::{Path, PathBuf};

use tessera_config::discover_custom_layouts;
use tessera_worker::MAX_SOURCE_BYTES;

use tessera_app::ActiveCustomLayout;

/// A user script found in the custom-layout directory, not yet read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomLayoutScript {
    /// Layout key: the file stem, as written in the configuration.
    pub key: String,
    pub path: PathBuf,
}

impl CustomLayoutScript {
    /// Reads the script and builds the layout the session activates.
    ///
    /// At most `MAX_SOURCE_BYTES + 1` bytes are read, so an oversized file is
    /// refused without being loaded into the daemon.
    pub fn load(&self) -> Result<ActiveCustomLayout, ScriptLoadError> {
        let mut bytes = Vec::new();
        tessera_app::platform::open_regular_file(&self.path)?
            .take(MAX_SOURCE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > MAX_SOURCE_BYTES {
            return Err(ScriptLoadError::TooLarge {
                limit: MAX_SOURCE_BYTES,
            });
        }
        let source = String::from_utf8(bytes)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        Ok(ActiveCustomLayout::new(self.key.clone(), source))
    }
}

/// Why a custom-layout script could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum ScriptLoadError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("script exceeds the {limit}-byte source limit")]
    TooLarge { limit: usize },
}

/// Lists the `.js` layouts in `directory`.
///
/// An absent directory is the normal case (no custom layouts) and yields an
/// empty list; any other I/O failure is returned for the caller to report.
/// Discovery never reads or executes the scripts.
pub fn discover_layout_scripts(directory: &Path) -> std::io::Result<Vec<CustomLayoutScript>> {
    match discover_custom_layouts(directory) {
        Ok(paths) => Ok(paths
            .into_iter()
            .filter_map(|path| {
                let key = path.file_stem()?.to_str()?.to_owned();
                Some(CustomLayoutScript { key, path })
            })
            .collect()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    #[test]
    fn load_accepts_source_up_to_limit() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("exact.js");
        let mut file = File::create(&path).unwrap();
        let payload = vec![b'x'; MAX_SOURCE_BYTES];
        file.write_all(&payload).unwrap();

        let script = CustomLayoutScript {
            key: "exact".into(),
            path,
        };
        let loaded = script.load().expect("source up to limit must load");
        assert_eq!(loaded.source.len(), MAX_SOURCE_BYTES);
    }

    #[test]
    fn load_rejects_source_exceeding_limit_without_reading_further() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("overflow.js");
        let mut file = File::create(&path).unwrap();
        let payload = vec![b'x'; MAX_SOURCE_BYTES + 1];
        file.write_all(&payload).unwrap();

        let script = CustomLayoutScript {
            key: "overflow".into(),
            path,
        };
        match script.load() {
            Err(ScriptLoadError::TooLarge { limit }) => {
                assert_eq!(limit, MAX_SOURCE_BYTES);
            }
            other => panic!("expected TooLarge error, got {other:?}"),
        }
    }

    /// The script is re-opened by path after discovery, so the path can have
    /// been swapped for a FIFO (the open would park the GLib thread) or a
    /// symlink (discovery excludes those) in between.
    #[cfg(unix)]
    #[test]
    fn load_refuses_a_fifo_without_blocking() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("pipe.js");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let script = CustomLayoutScript {
            key: "pipe".into(),
            path,
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || sender.send(script.load().is_err()));
        assert_eq!(
            receiver.recv_timeout(std::time::Duration::from_secs(5)),
            Ok(true),
            "a FIFO must be refused, not waited on"
        );
    }

    #[cfg(unix)]
    #[test]
    fn load_refuses_a_symlink() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("real.js");
        std::fs::write(&target, "// ok").unwrap();
        let path = directory.path().join("link.js");
        std::os::unix::fs::symlink(&target, &path).unwrap();

        let script = CustomLayoutScript {
            key: "link".into(),
            path,
        };
        assert!(matches!(script.load(), Err(ScriptLoadError::Io(_))));
    }
}
