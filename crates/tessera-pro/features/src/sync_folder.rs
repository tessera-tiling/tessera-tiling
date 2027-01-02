// SPDX-License-Identifier: Elastic-2.0
//! The sync folder on disk: `<folder>/Tessera/machines/<machine-id>/`. Each file
//! is written under a temporary dot name readers ignore, flushed and renamed into
//! place; the manifest goes last. A symlink inside `Tessera/` is refused, never
//! followed.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use tessera_app::platform::{file_names, flush_directory, is_listed, open_regular_file};
use tessera_core::sync::folder::{
    FileNames, MANIFEST_FILE, SyncFolder, SyncFolderError, check_paths, file_in, folder_cap,
    is_machine_id,
};

/// The suffix of a file a publish has not renamed into place yet.
const TEMPORARY_SUFFIX: &str = ".tessera-tmp";

fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> SyncFolderError + '_ {
    |error| SyncFolderError::Io {
        path: path.to_path_buf(),
        kind: error.kind(),
    }
}

/// The folder `folder` as machine `machine` publishes to it, for
/// [`tessera_app::Extensions::with_sync_folder`].
pub fn open(folder: &Path, machine: &str) -> Option<Box<dyn SyncFolder>> {
    Some(Box::new(FolderSync::new(folder, machine)))
}

/// The sync folder under `<folder>/Tessera/`, seen by one machine.
#[derive(Clone, Debug)]
pub struct FolderSync {
    root: PathBuf,
    machine: String,
}

impl FolderSync {
    /// The folder `folder`, published to by machine `machine`.
    pub fn new(folder: &Path, machine: &str) -> Self {
        Self {
            root: folder.join("Tessera"),
            machine: machine.to_owned(),
        }
    }

    /// `relative` under the root, or `None` when a part is missing. With `create`,
    /// a missing part is made a directory instead.
    fn resolve(&self, relative: &Path, create: bool) -> Result<Option<PathBuf>, SyncFolderError> {
        let mut path = self.root.clone();
        let parts = std::iter::once(None).chain(relative.components().map(Some));
        for part in parts {
            if let Some(part) = part {
                path.push(part);
            }
            match path.symlink_metadata() {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err(SyncFolderError::Symlink(path));
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    if !create {
                        return Ok(None);
                    }
                    std::fs::create_dir(&path).map_err(io_error(&path))?;
                }
                Err(error) => return Err(io_error(&path)(error)),
            }
        }
        Ok(Some(path))
    }

    /// File `path` of `machine`, right inside the folder that the path names.
    fn file(&self, machine: &str, path: &str) -> Result<PathBuf, SyncFolderError> {
        let refused = || SyncFolderError::UnsafePath(path.to_owned());
        let names = self.file_names();
        folder_cap(path, names)?;
        let (sub, name) = path.rsplit_once('/').unwrap_or(("", path));
        let dir = self.root.join("machines").join(machine).join(sub);
        let file = file_in(&dir, name, names).filter(|_| is_machine_id(machine));
        file.ok_or_else(refused)
    }

    fn own_dir(&self) -> PathBuf {
        Path::new("machines").join(&self.machine)
    }

    /// Whether `relative` already stands in this machine's directory under that
    /// exact name with `bytes`.
    fn is_unchanged(
        &self,
        relative: &str,
        final_path: &Path,
        bytes: &[u8],
    ) -> Result<bool, SyncFolderError> {
        let existing = match self.read(&self.machine, relative) {
            Ok(Some(existing)) => existing,
            Ok(None) | Err(SyncFolderError::TooLarge { .. }) => return Ok(false),
            Err(error) => return Err(error),
        };
        if existing != bytes {
            return Ok(false);
        }
        is_listed(final_path).map_err(io_error(final_path))
    }

    /// Writes `bytes` to `relative` under this machine's directory, through a
    /// temporary name, a flush and a rename, and returns the directory to flush.
    fn write(&self, relative: &str, bytes: &[u8]) -> Result<PathBuf, SyncFolderError> {
        let final_path = self.file(&self.machine, relative)?;
        let target = self.own_dir().join(relative);
        let parent = target.parent().unwrap_or(Path::new(""));
        let dir = self.root.join(parent);
        self.resolve(parent, true)?;
        // Refuses a symlink where the file goes; the rename would replace it.
        self.resolve(&target, false)?;
        let name = target.file_name().unwrap_or_default().to_string_lossy();
        let mut file = tempfile::Builder::new()
            .prefix(&format!(".{name}."))
            .suffix(TEMPORARY_SUFFIX)
            .tempfile_in(&dir)
            .map_err(io_error(&dir))?;
        file.write_all(bytes).map_err(io_error(&dir))?;
        file.as_file().sync_all().map_err(io_error(&dir))?;
        // A rename keeps the upper and lower case of a name that is there; the other computers
        // look for the new one.
        if final_path.exists() && !is_listed(&final_path).map_err(io_error(&final_path))? {
            std::fs::remove_file(&final_path).map_err(io_error(&final_path))?;
        }
        tessera_config::replace_file(file, &final_path).map_err(io_error(&final_path))?;
        Ok(dir)
    }
}

impl SyncFolder for FolderSync {
    fn machines(&self) -> Result<Vec<String>, SyncFolderError> {
        let Some(dir) = self.resolve(Path::new("machines"), false)? else {
            return Ok(Vec::new());
        };
        let mut machines = Vec::new();
        for entry in std::fs::read_dir(&dir).map_err(io_error(&dir))? {
            let entry = entry.map_err(io_error(&dir))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let real_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if real_dir && is_machine_id(&name) {
                machines.push(name);
            }
        }
        machines.sort();
        Ok(machines)
    }

    fn read(&self, machine: &str, path: &str) -> Result<Option<Vec<u8>>, SyncFolderError> {
        let cap = folder_cap(path, self.file_names())?;
        let file = self.file(machine, path)?;
        let relative = Path::new("machines").join(machine).join(path);
        if self.resolve(&relative, false)?.is_none() {
            return Ok(None);
        }
        let content = open_regular_file(&file).map_err(io_error(&file))?;
        let mut size = content.metadata().map_err(io_error(&file))?.len();
        let mut bytes = Vec::new();
        if size <= cap {
            // The file can grow after its size was read.
            let read = content.take(cap + 1).read_to_end(&mut bytes);
            size = read.map_err(io_error(&file))? as u64;
        }
        if size > cap {
            return Err(SyncFolderError::TooLarge {
                machine: machine.to_owned(),
                path: path.to_owned(),
                cap,
            });
        }
        Ok(Some(bytes))
    }

    fn file_names(&self) -> FileNames {
        file_names()
    }

    fn is_one_place(
        &self,
        machine: &str,
        path: &str,
        other: &str,
    ) -> Result<bool, SyncFolderError> {
        let listed = |path: &str| {
            let file = self.file(machine, path)?;
            is_listed(&file).map_err(io_error(&file))
        };
        Ok(!(listed(path)? && listed(other)?))
    }

    fn publish(
        &self,
        files: &BTreeMap<String, Vec<u8>>,
        manifest: &[u8],
    ) -> Result<(), SyncFolderError> {
        check_paths(files.keys(), self.file_names())?;
        let mut dirs = BTreeSet::new();
        for (path, bytes) in files {
            let final_path = self.file(&self.machine, path)?;
            if !self.is_unchanged(path, &final_path, bytes)? {
                self.write(path, bytes)?;
            }
            if let Some(parent) = final_path.parent() {
                dirs.insert(parent.to_path_buf());
            }
        }
        if !files.is_empty() {
            dirs.insert(self.root.join(self.own_dir()));
        }
        for dir in dirs {
            flush_directory(&dir).map_err(io_error(&dir))?;
        }
        let manifest_dir = self.write(MANIFEST_FILE, manifest)?;
        flush_directory(&manifest_dir).map_err(io_error(&manifest_dir))
    }

    fn clean_stale(&self) -> Result<(), SyncFolderError> {
        let own = self.own_dir();
        for relative in [own.clone(), own.join("layouts"), own.join("sessions")] {
            let Some(dir) = self.resolve(&relative, false)? else {
                continue;
            };
            let entries = std::fs::read_dir(&dir).map_err(io_error(&dir))?;
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
                if is_file && name.starts_with('.') && name.ends_with(TEMPORARY_SUFFIX) {
                    std::fs::remove_file(entry.path()).map_err(io_error(&entry.path()))?;
                }
            }
        }
        Ok(())
    }
}
