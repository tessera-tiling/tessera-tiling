// SPDX-License-Identifier: GPL-3.0-or-later
//! Orphan catalog id detection.
//!
//! An id of the English catalog is an orphan when no surface reads it and it
//! is not one of the prototype texts ([`PROTOTYPE_IDS`]) the catalog is meant
//! to keep ready. A surface reads an id either as a string literal
//! (`localizer.text("ui-…")`) or as the generated constant of the same name
//! (`ids::UI_…`, from `build.rs`). This test scans the workspace source under
//! `crates/` for both forms and fails, naming every orphan, so a retired
//! section cannot leave an id behind (the retired floating-windows ids stay
//! absent).

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::PROTOTYPE_IDS;
use tessera_i18n::manifest;

/// The workspace root: the ancestor of this crate whose `Cargo.toml` declares
/// `[workspace]`. The crate directory comes from the runtime environment so
/// archive replay walks the guest checkout.
fn workspace_root() -> PathBuf {
    let manifest_dir = std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf());
    let mut dir = manifest_dir.clone();
    loop {
        if let Ok(text) = fs::read_to_string(dir.join("Cargo.toml"))
            && text.contains("[workspace]")
        {
            return dir;
        }
        if !dir.pop() {
            panic!("no workspace root above {}", manifest_dir.display());
        }
    }
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Whether `needle` occurs in `hay` delimited by non-identifier bytes, so
/// `UI_LAYOUT_COLUMN` matches but not `UI_LAYOUT_COLUMN_DESCRIPTION`.
fn contains_word(hay: &str, needle: &str) -> bool {
    let bytes = hay.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(found) = hay[from..].find(std::str::from_utf8(needle).expect("ascii")) {
        let at = from + found;
        let before_ok = at == 0 || !is_word_byte(bytes[at - 1]);
        let after = at + needle.len();
        let after_ok = after >= bytes.len() || !is_word_byte(bytes[after]);
        if before_ok && after_ok {
            return true;
        }
        from = at + 1;
    }
    false
}

/// The concatenation of every `.rs` file under `crates/`, one pass for every id
/// the test checks.
fn workspace_source() -> String {
    let crates = workspace_root().join("crates");
    let mut text = String::new();
    collect_rs(&crates, &mut text);
    assert!(!text.is_empty(), "crates/ holds no .rs source");
    text
}

fn collect_rs(dir: &Path, text: &mut String) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path != workspace_root().join("crates/tessera-pro") {
                collect_rs(&path, text);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && let Ok(file) = fs::read_to_string(&path)
        {
            text.push_str(&file);
            text.push('\n');
        }
    }
}

fn referenced_by_a_surface(id: &str, source: &str) -> bool {
    source.contains(&format!("\"{id}\""))
        || contains_word(source, &id.replace('-', "_").to_ascii_uppercase())
}

#[test]
fn no_catalog_id_is_orphaned() {
    let en = manifest::catalog_source("en").expect("the English catalog is embedded");
    let en_ids = manifest::message_ids(en);
    let source = workspace_source();

    let prototypes: BTreeSet<&str> = PROTOTYPE_IDS.iter().copied().collect();
    let mut orphans: Vec<&str> = en_ids
        .iter()
        .map(String::as_str)
        .filter(|id| !prototypes.contains(id) && !referenced_by_a_surface(id, &source))
        .collect();
    orphans.sort_unstable();

    assert!(
        orphans.is_empty(),
        "orphan catalog ids (no surface reads them and they are not prototype texts): {orphans:#?}"
    );
}
