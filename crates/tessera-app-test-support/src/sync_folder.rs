// SPDX-License-Identifier: GPL-3.0-or-later
//! An in-memory sync folder: every machine's files in one map, keyed by machine
//! id and relative path.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tessera_core::sync::folder::{
    FileNames, MANIFEST_FILE, SyncFolder, SyncFolderError, check_paths, folder_cap,
};

/// A sync folder in memory, seen by machine `own`.
#[derive(Debug)]
pub struct FakeSyncFolder {
    own: String,
    files: Mutex<BTreeMap<(String, String), Vec<u8>>>,
}

impl FakeSyncFolder {
    /// An empty folder seen by machine `own`.
    pub fn new(own: &str) -> Self {
        Self {
            own: own.to_owned(),
            files: Mutex::new(BTreeMap::new()),
        }
    }

    /// Places file `path` of `machine`, as that machine would publish it.
    pub fn put(&self, machine: &str, path: &str, bytes: &[u8]) {
        self.lock()
            .insert((machine.to_owned(), path.to_owned()), bytes.to_vec());
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<(String, String), Vec<u8>>> {
        self.files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl SyncFolder for FakeSyncFolder {
    fn machines(&self) -> Result<Vec<String>, SyncFolderError> {
        let mut machines: Vec<String> = self.lock().keys().map(|(id, _)| id.clone()).collect();
        machines.dedup();
        Ok(machines)
    }

    fn read(&self, machine: &str, path: &str) -> Result<Option<Vec<u8>>, SyncFolderError> {
        let cap = folder_cap(path, self.file_names())?;
        let files = self.lock();
        let bytes = files.get(&(machine.to_owned(), path.to_owned()));
        if bytes.is_some_and(|bytes| bytes.len() as u64 > cap) {
            return Err(SyncFolderError::TooLarge {
                machine: machine.to_owned(),
                path: path.to_owned(),
                cap,
            });
        }
        Ok(bytes.cloned())
    }

    fn file_names(&self) -> FileNames {
        tessera_app::platform::file_names()
    }

    fn is_one_place(&self, _: &str, _: &str, _: &str) -> Result<bool, SyncFolderError> {
        Ok(false)
    }

    fn publish(
        &self,
        files: &BTreeMap<String, Vec<u8>>,
        manifest: &[u8],
    ) -> Result<(), SyncFolderError> {
        check_paths(files.keys(), self.file_names())?;
        for (path, bytes) in files {
            self.put(&self.own, path, bytes);
        }
        self.put(&self.own, MANIFEST_FILE, manifest);
        Ok(())
    }

    fn clean_stale(&self) -> Result<(), SyncFolderError> {
        Ok(())
    }
}
