// SPDX-License-Identifier: Elastic-2.0
//! Folder sync of Tessera 1.0.0-alpha.2, which reads and writes format 1: the merge against the
//! last common snapshot, the import and the export of that version, on the files of a computer.
use super::*;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tessera_config::RawValue;
use tessera_config::persistence::{load_config, save_config};
use tessera_config::sync::{apply_shared, decode_shared, encode_shared, shared_keys};
use tessera_core::sync::folder::{MANIFEST_FILE, SyncFolder};
use tessera_core::sync::snapshot::{SHARED_FILE, next_generation};
use tessera_pro::sync_folder::FolderSync;

type Files = BTreeMap<String, String>;
type Keys = BTreeMap<String, RawValue>;

/// The keys that version did not share.
const UNKNOWN: [&str; 4] = [
    "profiles",
    "layout-suggestions",
    "adaptive-column-min-width-mm",
    "centered-max-width-percent",
];

/// Its record: it reads one with more fields and writes only these.
#[derive(Default, Deserialize, Serialize)]
struct Base {
    seen: BTreeMap<String, u64>,
    files: Files,
}

/// Its manifest has no system and no edits.
#[derive(Deserialize, Serialize)]
struct Manifest1 {
    format: u32,
    machine: String,
    label: String,
    generation: u64,
    base: BTreeMap<String, u64>,
    written_at_unix: u64,
    files: BTreeMap<String, FileDigest>,
}

/// What to take from the other side, and the two values of each conflict.
type Merged<V> = (
    BTreeMap<String, Option<V>>,
    Vec<(String, Option<V>, Option<V>)>,
);

fn merge<V: Clone + PartialEq>(
    base: &BTreeMap<String, V>,
    local: &BTreeMap<String, V>,
    remote: &BTreeMap<String, V>,
) -> Merged<V> {
    let names: std::collections::BTreeSet<&String> = base
        .keys()
        .chain(local.keys())
        .chain(remote.keys())
        .collect();
    let (mut apply, mut conflicts) = (BTreeMap::new(), Vec::new());
    for name in names {
        let (was, mine, theirs) = (base.get(name), local.get(name), remote.get(name));
        if mine == theirs || theirs == was {
            continue;
        }
        if mine == was {
            apply.insert(name.clone(), theirs.cloned());
        } else {
            conflicts.push((name.clone(), mine.cloned(), theirs.cloned()));
        }
    }
    (apply, conflicts)
}

/// One computer while it runs that version. Nothing stays in memory between two polls.
pub(super) struct Former<'a> {
    machine: &'a Machine,
    id: String,
    folder: FolderSync,
}

impl<'a> Former<'a> {
    pub(super) fn new(machine: &'a Machine, folder: &Path) -> Self {
        let id = id(machine);
        Self {
            machine,
            folder: FolderSync::new(folder, &id),
            id,
        }
    }

    fn base(&self) -> Base {
        std::fs::read(base_file(self.machine))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save_base(&self, base: &Base) {
        let file = base_file(self.machine);
        std::fs::write(file, serde_json::to_vec_pretty(base).unwrap()).unwrap();
    }

    fn keys(&self) -> Keys {
        let path = &self.machine.config_file;
        let mut keys = shared_keys(path, &load_config(path).unwrap().0).unwrap();
        keys.retain(|key, _| !UNKNOWN.contains(&key.as_str()));
        keys
    }

    fn local(&self) -> Files {
        let mut files = Files::from([(SHARED_FILE.into(), encode_shared(&self.keys()).unwrap())]);
        let entries = std::fs::read_dir(self.machine.file("layouts"));
        for entry in entries.into_iter().flatten().flatten() {
            let name = format!("layouts/{}", entry.file_name().to_string_lossy());
            if let Ok(text) = std::fs::read_to_string(entry.path()) {
                files.insert(name, text);
            }
        }
        files
    }

    /// Imports the newest snapshot it did not see, then exports.
    pub(super) fn poll(&self) {
        let base = self.base();
        let mut best: Option<(Manifest1, Files)> = None;
        for machine in self.folder.machines().unwrap() {
            let Some(manifest) = self
                .folder
                .read(&machine, MANIFEST_FILE)
                .unwrap()
                .and_then(|bytes| serde_json::from_slice::<Manifest1>(&bytes).ok())
                .filter(|manifest| manifest.format == 1 && machine != self.id)
                .filter(|manifest| base.seen.get(&machine) < Some(&manifest.generation))
            else {
                continue;
            };
            let files: Option<Files> = manifest
                .files
                .iter()
                .map(|(path, digest)| {
                    let bytes = self.folder.read(&machine, path).ok()??;
                    (FileDigest::of(&bytes) == *digest)
                        .then(|| (path.clone(), String::from_utf8(bytes).unwrap()))
                })
                .collect();
            let newer = best.as_ref().is_none_or(|(best, _)| {
                (manifest.generation, &manifest.machine) > (best.generation, &best.machine)
            });
            if let (Some(files), true) = (files, newer) {
                best = Some((manifest, files));
            }
        }
        if let Some((manifest, files)) = best {
            self.import(base, &manifest, files);
        }
        self.export();
    }

    fn import(&self, mut base: Base, manifest: &Manifest1, files: Files) {
        let path = &self.machine.config_file;
        let keys = |files: &Files| -> Keys {
            let mut keys = files
                .get(SHARED_FILE)
                .map(|text| decode_shared(text, path).unwrap())
                .unwrap_or_default();
            keys.retain(|key, _| !UNKNOWN.contains(&key.as_str()));
            keys
        };
        let layouts = |files: &Files| -> Files {
            let layouts = files
                .iter()
                .filter(|(name, _)| name.starts_with("layouts/"));
            layouts
                .map(|(name, text)| (name.clone(), text.clone()))
                .collect()
        };
        let (apply, conflicts) = merge(&keys(&base.files), &self.keys(), &keys(&files));
        if !apply.is_empty() {
            let config = load_config(path).unwrap().0;
            save_config(path, &apply_shared(path, &config, &apply).unwrap()).unwrap();
        }
        for (key, local, remote) in conflicts {
            self.conflict(manifest, &key, &serde_json::json!([local, remote]));
        }
        let (apply, conflicts) = merge(
            &layouts(&base.files),
            &layouts(&self.local()),
            &layouts(&files),
        );
        for (name, text) in apply {
            match text {
                Some(text) => self.machine.write(&name, &text),
                None => drop(std::fs::remove_file(self.machine.file(&name))),
            }
        }
        for (key, local, remote) in conflicts {
            self.conflict(manifest, &key, &serde_json::json!([local, remote]));
        }
        for (machine, generation) in manifest
            .base
            .iter()
            .chain([(&manifest.machine, &manifest.generation)])
        {
            let seen = base.seen.entry(machine.clone()).or_default();
            *seen = (*seen).max(*generation);
        }
        base.files = files;
        self.save_base(&base);
    }

    fn conflict(&self, manifest: &Manifest1, key: &str, values: &serde_json::Value) {
        let record = serde_json::json!({
            "key": key, "local": values[0], "remote": values[1], "machine": manifest.machine,
            "label": manifest.label, "generation": manifest.generation,
        });
        let name = format!("{}.json", key.replace('/', "%2F"));
        let file = sync_dir(self.machine.state.path())
            .join("conflicts")
            .join(name);
        std::fs::write(file, record.to_string()).unwrap();
    }

    fn export(&self) {
        let (mut base, files) = (self.base(), self.local());
        if base.files == files {
            return;
        }
        let generation = next_generation(base.seen.values().copied());
        let mut merged_from = base.seen.clone();
        merged_from.remove(&self.id);
        let manifest = Manifest1 {
            format: 1,
            machine: self.id.clone(),
            label: "former".to_owned(),
            generation,
            base: merged_from,
            written_at_unix: 0,
            files: files
                .iter()
                .map(|(path, text)| (path.clone(), FileDigest::of(text.as_bytes())))
                .collect(),
        };
        let bytes = files
            .iter()
            .map(|(path, text)| (path.clone(), text.clone().into_bytes()))
            .collect();
        self.folder
            .publish(&bytes, &serde_json::to_vec(&manifest).unwrap())
            .unwrap();
        base.seen.insert(self.id.clone(), generation);
        base.files = files;
        self.save_base(&base);
    }
}
