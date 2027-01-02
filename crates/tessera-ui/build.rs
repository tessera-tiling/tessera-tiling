// SPDX-License-Identifier: GPL-3.0-or-later
//! Records what this crate is built from, for the UI plugin ABI check (`src/plugin.rs`): a
//! plugin and the binary that loads it must come from the same `rustc`, the same target and
//! the same sources, because the factories cross the boundary as Rust trait objects.
//!
//! - `TESSERA_RUSTC_VERSION`: `release (commit-hash) target`.
//! - `TESSERA_UI_FINGERPRINT`: 16 hex digits of a hash of the sources whose types cross the
//!   boundary. The crate version is `0.1.0` on every commit, so it cannot tell two revisions
//!   apart; the fingerprint can.
//!
//! The fingerprint covers `Cargo.lock`, and for `tessera-ui` and every workspace crate it
//! depends on (found from the `[dependencies]` tables, dev and build dependencies excluded):
//! `Cargo.toml`, `build.rs` and every `src/**/*.rs`. It is a function of file contents alone
//! (paths relative to the workspace, sorted), so the plugin built by a separate
//! `cargo build -p` from the same tree gets the same value, and neither git state nor a dirty
//! tree matters: the same bytes are the same build. The features of this crate, the build
//! profile (`PROFILE`) and the encoded `RUSTFLAGS` are mixed in; the features of third-party
//! crates and the plugin crate's own code are not.
//!
//! Fallback: outside a workspace checkout (no `Cargo.lock` two levels up, as in a source
//! package of this crate alone) the fingerprint covers this crate's own `Cargo.toml`,
//! `build.rs` and `src/` only.
//!
//! The hash is FNV-1a (64 bit): it detects accidents (another commit, a stale library), not
//! an adversary; a plugin is trusted code by design.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

struct Fnv(u64);

impl Fnv {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(PRIME);
        }
    }

    /// A length-prefixed field, so `ab`+`c` and `a`+`bc` differ.
    fn field(&mut self, bytes: &[u8]) {
        self.write(&(bytes.len() as u64).to_le_bytes());
        self.write(bytes);
    }
}

fn main() {
    artwork_index();
    println!("cargo:rustc-env=TESSERA_RUSTC_VERSION={}", rustc_version());
    println!("cargo:rustc-env=TESSERA_UI_FINGERPRINT={}", fingerprint());
    println!("cargo:rerun-if-env-changed=RUSTC");
    println!("cargo:rerun-if-env-changed=TARGET");
    println!("cargo:rerun-if-changed=build.rs");
}

fn artwork_index() {
    fn visit(dir: &Path, entries: &mut BTreeSet<String>) {
        for entry in fs::read_dir(dir).expect("read artwork directory") {
            let path = entry.expect("read artwork entry").path();
            if path.is_dir() {
                visit(&path, entries);
            } else if path.extension().is_some_and(|ext| ext == "svg") {
                let key = path
                    .strip_prefix("assets/artwork")
                    .unwrap()
                    .with_extension("");
                entries.insert(key.to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    println!("cargo:rerun-if-changed=assets/artwork");
    let mut keys = BTreeSet::new();
    visit(Path::new("assets/artwork"), &mut keys);
    let mut index = String::from("&[\n");
    for key in &keys {
        index.push_str(&format!(r#"("{key}",include_str!(concat!(env!("CARGO_MANIFEST_DIR"),"/assets/artwork/{key}.svg"))),"#));
    }
    index.push(']');
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("artwork.rs"), index).expect("write artwork index");
    let mut bytes = Vec::new();
    let mut records = String::from("[\n");
    for key in keys
        .iter()
        .filter_map(|k| k.strip_prefix("light/"))
        .filter(|key| *key != "brand/shadow")
    {
        let read = |theme| fs::read_to_string(format!("assets/artwork/{theme}/{key}.svg")).unwrap();
        let light = read("light");
        let dark = read("dark");
        let from = bytes.len();
        bytes.extend_from_slice(light.as_bytes());
        let end = bytes.len();
        let mut colors = BTreeSet::new();
        assert_eq!(light.len(), dark.len(), "{key}");
        for (i, _) in light.match_indices('#') {
            if light
                .get(i..i + 7)
                .is_some_and(|s| s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit))
                && light.get(i..i + 7) != dark.get(i..i + 7)
            {
                colors.insert((&light[i..i + 7], &dark[i..i + 7]));
            }
        }
        let mut check = light.clone();
        for (a, b) in &colors {
            check = check.replace(a, b);
        }
        assert_eq!(check, dark, "unmapped dark artwork {key}");
        let colors = colors.into_iter().collect::<Vec<_>>();
        records.push_str(&format!("Plate::new({key:?},{from}..{end},&{colors:?}),\n"));
    }
    records.push(']');
    fs::write(out.join("plates.rs"), records).unwrap();
    fs::write(
        out.join("plates.deflate"),
        miniz_oxide::deflate::compress_to_vec(&bytes, 9),
    )
    .unwrap();
}

fn rustc_version() -> String {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(&rustc)
        .arg("-vV")
        .output()
        .unwrap_or_else(|error| panic!("cannot run {rustc:?} -vV: {error}"));
    assert!(output.status.success(), "{rustc:?} -vV failed");
    let report = String::from_utf8(output.stdout).expect("rustc -vV prints UTF-8");

    let field = |name: &str| {
        report
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .map(str::trim)
            .unwrap_or_else(|| panic!("rustc -vV has no `{name}` line"))
    };
    let target = std::env::var("TARGET").expect("cargo sets TARGET for build scripts");
    format!("{} ({}) {target}", field("release:"), field("commit-hash:"))
}

fn fingerprint() -> String {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let crates_dir = manifest.parent().expect("crates directory");
    let root = crates_dir.parent().expect("workspace root");
    let lock = root.join("Cargo.lock");
    let in_workspace = lock.is_file();

    let mut hash = Fnv(OFFSET);
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if in_workspace {
        println!("cargo:rerun-if-changed={}", lock.display());
        files.push(("Cargo.lock".into(), lock));
        for name in workspace_dependencies(crates_dir, "tessera-ui") {
            collect_crate(
                &crates_dir.join(&name),
                &format!("crates/{name}"),
                &mut files,
            );
        }
    } else {
        collect_crate(&manifest, "tessera-ui", &mut files);
    }
    files.sort();
    for (name, path) in files {
        hash.field(name.as_bytes());
        hash.field(&fs::read(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}")));
    }
    // Enabled features may gate layouts, so they are part of the fingerprint.
    let mut features: Vec<String> = std::env::vars()
        .filter_map(|(key, _)| key.strip_prefix("CARGO_FEATURE_").map(str::to_owned))
        .collect();
    features.sort();
    hash.field(features.join(",").as_bytes());
    // The profile and the compiler flags (`panic`, layout randomization, target CPU, …)
    // change the code that crosses the boundary just as sources do.
    hash.field(std::env::var("PROFILE").unwrap_or_default().as_bytes());
    hash.field(
        std::env::var("CARGO_ENCODED_RUSTFLAGS")
            .unwrap_or_default()
            .as_bytes(),
    );

    format!("{:016x}", hash.0)
}

/// `root` and the workspace crates it depends on, transitively, by directory name.
fn workspace_dependencies(crates_dir: &Path, root: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec![root.to_owned()];
    while let Some(name) = pending.pop() {
        if !found.insert(name.clone()) {
            continue;
        }
        let manifest = crates_dir.join(&name).join("Cargo.toml");
        let text = fs::read_to_string(&manifest)
            .unwrap_or_else(|error| panic!("read {manifest:?}: {error}"));
        pending.extend(
            normal_dependency_names(&text)
                .into_iter()
                .filter(|dependency| crates_dir.join(dependency).join("Cargo.toml").is_file()),
        );
    }
    found
}

/// The `tessera-*` keys of the `[dependencies]` and `[target.*.dependencies]` tables.
fn normal_dependency_names(manifest: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut normal = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            normal = line.trim_end_matches(']').ends_with("dependencies")
                && !line.contains("dev-dependencies")
                && !line.contains("build-dependencies");
        } else if normal
            && line.starts_with("tessera-")
            && let Some((key, _)) = line.split_once('=')
        {
            // `tessera-core = ...` and `tessera-core.workspace = true`.
            names.push(key.trim().split('.').next().unwrap_or_default().to_owned());
        }
    }
    names
}

/// `Cargo.toml`, `build.rs` and `src/**/*.rs` of the crate in `dir`, named `prefix/...`.
fn collect_crate(dir: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) {
    for name in ["Cargo.toml", "build.rs"] {
        if dir.join(name).is_file() {
            files.push((format!("{prefix}/{name}"), dir.join(name)));
        }
    }
    if dir.join("build.rs").is_file() {
        println!("cargo:rerun-if-changed={}", dir.join("build.rs").display());
    }
    println!(
        "cargo:rerun-if-changed={}",
        dir.join("Cargo.toml").display()
    );
    println!("cargo:rerun-if-changed={}", dir.join("src").display());
    collect_sources(&dir.join("src"), &format!("{prefix}/src"), files);
}

fn collect_sources(dir: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|error| panic!("read {dir:?}: {error}"));
    for entry in entries {
        let path = entry.expect("directory entry").path();
        let name = format!(
            "{prefix}/{}",
            path.file_name().expect("name").to_string_lossy()
        );
        if path.is_dir() {
            collect_sources(&path, &name, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push((name, path));
        }
    }
}
