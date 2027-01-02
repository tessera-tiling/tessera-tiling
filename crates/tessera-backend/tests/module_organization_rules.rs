// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace `src/` module-organization ratchet. Existing debt can only shrink; new debt fails at
//! its source.
//!
//! Rules, one allow-list key each (`key count`):
//! - `mod_rs:<path>`: a `foo/mod.rs` file instead of `foo.rs` with children in `foo/`.
//! - `path_attr:<path>`: a `#[path]` attribute outside test-only code. A `cfg_attr(<cfg>, path = ..)`
//!   choosing a per-target file is the one accepted form.
//! - `oversized:<path>`: production lines (the file minus `#[cfg(test)]` items) above
//!   [`MAX_LINES`]. The count is a ceiling: the file may shrink, never grow past it.
//! - `micro:<path>`: a non-root module of at most [`MICRO_LINES`] production lines.
//! - `layer:tessera-ui:view_model->preferences::pages`: `view_model/` naming `preferences::pages`.
//! - `layer:tessera-ui:preferences->preferences::pages`: a `preferences/` module outside the pages
//!   and the window orchestration ([`PAGE_ORCHESTRATION`]) naming `preferences::pages` or
//!   `super::pages`.
//! - `missing_role:<crate>:<role>`: a canonical root role absent from a UI provider or backend. A
//!   provider whose roles a shared toolkit crate realizes ([`SHARED_TOOLKITS`]) may hold each role
//!   in either crate.
//! - `stale_agents_ref:<crate>:<path>`: a backticked `src/` path in `crates/<crate>/AGENTS.md` that
//!   does not exist.
//! - `layout_read:<crate>`: a UI provider or shared toolkit reading a `LayoutSpec` field (or a
//!   `&self` helper of it) through a `layout.` path instead of the resolved container and child
//!   hints. The count only falls.
//! - `id_pattern:<path>`: a UI provider or shared toolkit matching a string literal against a node
//!   id (a `/` path segment, or a method on `id.to_string()`) to learn what the node is. The node
//!   kind and the hints carry that; the known cases only shrink.
//!
//! Test code is out of scope here: `*_tests.rs` files and every module declared under
//! `#[cfg(test)]` (with its children) belong to `test_architecture_rules`.

mod crate_roles;
#[path = "qt_state_text_source.rs"]
mod qt_state_text_source;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate_roles::{Role, role_of};

const MAX_LINES: usize = 600;
const MICRO_LINES: usize = 20;

/// The `preferences/` modules that orchestrate the pages (the window, its session and its chrome)
/// and so may name `preferences::pages`; every other non-page module reads page-neutral layers.
const PAGE_ORCHESTRATION: [&str; 3] = ["window_controller", "window_session", "window_chrome"];

const UI_PROVIDER_ROLES: [&str; 11] = [
    "lib.rs",
    "provider.rs",
    "runtime.rs",
    "profile.rs",
    "peers.rs",
    "peers/",
    "preferences.rs",
    "preferences/",
    "hud.rs",
    "platform.rs",
    "platform/",
];
/// UI providers whose roles a shared toolkit crate realizes: the plain GTK provider keeps its
/// registry entry and draws through `tessera-ui-gtk-toolkit`, which the libadwaita provider shares.
const SHARED_TOOLKITS: [(&str, &str); 1] = [("tessera-ui-gtk", "tessera-ui-gtk-toolkit")];
const BACKEND_ROLES: [&str; 9] = [
    "lib.rs",
    "adapter.rs",
    "session.rs",
    "session/",
    "client.rs",
    "client/",
    "hotkeys.rs",
    "contracts.rs",
    "error.rs",
];

#[test]
fn each_shared_toolkit_pairs_a_provider_with_a_shared_toolkit_crate() {
    for (provider, toolkit) in SHARED_TOOLKITS {
        assert_eq!(role_of(provider), Some(Role::Provider), "{provider}");
        assert_eq!(role_of(toolkit), Some(Role::SharedToolkit), "{toolkit}");
    }
}

/// The crate directory at run time: Nextest remaps it to the guest checkout, so a
/// relocated replay reads the guest instead of the build host path.
fn manifest_dir() -> PathBuf {
    PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR")
            .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string()),
    )
}

#[test]
fn module_organization_rules_are_on_a_strict_ratchet() {
    let manifest = manifest_dir();
    let workspace = manifest
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let actual = scan(workspace);
    let allowlist =
        fs::read_to_string(manifest_dir().join("tests/module_organization_allowlist.txt"))
            .expect("module organization allow-list");
    let baseline = parse_allowlist(&allowlist);

    let new_or_increased: Vec<_> = actual
        .iter()
        .filter_map(|(key, count)| match baseline.get(key) {
            Some(limit) if count <= limit => None,
            _ => Some(format!(
                "{key} ({count}; baseline {})",
                baseline.get(key).unwrap_or(&0)
            )),
        })
        .collect();
    let decreased: Vec<_> = baseline
        .iter()
        .filter(|(key, count)| match actual.get(*key) {
            None => true,
            Some(_) if key.starts_with("oversized:") => false,
            Some(found) => found < count,
        })
        .map(|(key, count)| format!("{key} ({} -> {count})", actual.get(key).unwrap_or(&0)))
        .collect();

    assert!(
        new_or_increased.is_empty(),
        "new or increased module-organization violations:\n{}",
        new_or_increased.join("\n")
    );
    assert!(
        decreased.is_empty(),
        "ratchet allow-list entries must be reduced or removed:\n{}",
        decreased.join("\n")
    );
}

fn parse_allowlist(text: &str) -> BTreeMap<String, usize> {
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (key, count) = line
                .rsplit_once(' ')
                .unwrap_or_else(|| panic!("bad allow-list entry: {line}"));
            (key.to_owned(), count.parse().expect("numeric allowance"))
        })
        .collect()
}

fn scan(workspace: &Path) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    let crates = workspace.join("crates");
    let layout_names = layout_spec_names(workspace);
    for crate_dir in crate_dirs(&crates) {
        let crate_name = crate_dir
            .file_name()
            .expect("crate directory name")
            .to_string_lossy()
            .into_owned();
        let src = crate_dir.join("src");
        if src.is_dir() {
            let files = rust_files(&src);
            let test_only = test_only_modules(&files);
            for path in files {
                if test_only.iter().any(|module| path.starts_with(module)) {
                    continue;
                }
                let rel = relative(workspace, &path);
                let in_src = path.strip_prefix(&src).expect("file under src");
                scan_file(&path, &rel, in_src, &mut out);
                if matches!(
                    role_of(&crate_name),
                    Some(Role::Provider | Role::SharedToolkit)
                ) {
                    let reads = layout_reads(&path, &layout_names);
                    if reads > 0 {
                        *out.entry(format!("layout_read:{crate_name}")).or_default() += reads;
                    }
                    let patterns = id_patterns(&path);
                    if patterns > 0 {
                        out.insert(format!("id_pattern:{rel}"), patterns);
                    }
                }
            }
        }
        if crate_name == "tessera-ui" {
            let view_model = src.join("view_model");
            if view_model.is_dir() {
                // Test code belongs to `test_architecture_rules`.
                let test_only = test_only_modules(&rust_files(&src));
                for path in rust_files(&view_model) {
                    let test_code = path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().ends_with("_tests.rs"))
                        || test_only.iter().any(|module| path.starts_with(module));
                    if test_code {
                        continue;
                    }
                    let text = fs::read_to_string(&path).expect("UTF-8 Rust file");
                    let count = text.matches("preferences::pages").count();
                    if count > 0 {
                        *out.entry("layer:tessera-ui:view_model->preferences::pages".to_owned())
                            .or_default() += count;
                    }
                }
            }
        }
        if crate_name == "tessera-ui" {
            let preferences = src.join("preferences");
            // Test code belongs to `test_architecture_rules`.
            let test_only = test_only_modules(&rust_files(&src));
            for path in rust_files(&preferences) {
                let in_prefs = path
                    .strip_prefix(&preferences)
                    .expect("file under preferences");
                let first = in_prefs
                    .components()
                    .next()
                    .and_then(|part| part.as_os_str().to_str())
                    .unwrap_or_default();
                let stem = first.trim_end_matches(".rs");
                if stem == "pages" || PAGE_ORCHESTRATION.contains(&stem) {
                    continue;
                }
                let test_code = path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().ends_with("_tests.rs"))
                    || test_only.iter().any(|module| path.starts_with(module));
                if test_code {
                    continue;
                }
                let text = fs::read_to_string(&path).expect("UTF-8 Rust file");
                let count = text.matches("preferences::pages").count()
                    + text.matches("super::pages").count();
                if count > 0 {
                    *out.entry("layer:tessera-ui:preferences->preferences::pages".to_owned())
                        .or_default() += count;
                }
            }
        }
        if role_of(&crate_name) == Some(Role::Provider) {
            let mut sources = vec![src.clone()];
            sources.extend(
                SHARED_TOOLKITS
                    .iter()
                    .filter(|(provider, _)| *provider == crate_name)
                    .map(|(_, toolkit)| crate_dir.with_file_name(toolkit).join("src")),
            );
            missing_roles(&crate_name, &sources, &UI_PROVIDER_ROLES, &mut out);
        }
        if role_of(&crate_name) == Some(Role::Adapter) {
            missing_roles(
                &crate_name,
                std::slice::from_ref(&src),
                &BACKEND_ROLES,
                &mut out,
            );
        }
        let agents = crate_dir.join("AGENTS.md");
        if agents.is_file() {
            stale_agents_refs(workspace, &crate_dir, &crate_name, &agents, &mut out);
        }
    }
    out
}

fn scan_file(path: &Path, rel: &str, in_src: &Path, out: &mut BTreeMap<String, usize>) {
    let name = in_src
        .file_name()
        .expect("file name")
        .to_string_lossy()
        .into_owned();
    if name.ends_with("_tests.rs") {
        return;
    }
    if name == "mod.rs" {
        bump(out, &format!("mod_rs:{rel}"));
    }
    let text = fs::read_to_string(path).expect("UTF-8 Rust file");
    let lines: Vec<_> = text.lines().collect();
    let test_only = test_only_lines(&lines);
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[path") && !test_only[index] {
            bump(out, &format!("path_attr:{rel}"));
        }
    }
    // The licence header is not code: a file must not cross a limit by gaining it.
    let production = lines
        .iter()
        .zip(&test_only)
        .filter(|(line, hidden)| !**hidden && !line.starts_with("// SPDX-License-Identifier:"))
        .count();
    if production > MAX_LINES {
        out.insert(format!("oversized:{rel}"), production);
    }
    let is_root = in_src == Path::new("lib.rs")
        || in_src == Path::new("main.rs")
        || in_src.parent() == Some(Path::new("bin"));
    if !is_root && production <= MICRO_LINES {
        bump(out, &format!("micro:{rel}"));
    }
}

/// The files and directories of every module a `src/` file declares under `#[cfg(test)]`: the
/// `name.rs` file (or the `#[path]` it names) and the `name/` directory of its children.
fn test_only_modules(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut modules = Vec::new();
    for path in files {
        let text = fs::read_to_string(path).expect("UTF-8 Rust file");
        let lines: Vec<_> = text.lines().collect();
        let hidden = test_only_lines(&lines);
        let directory = path.parent().expect("file directory");
        let stem = path.file_stem().expect("file stem").to_string_lossy();
        let children = if matches!(stem.as_ref(), "lib" | "main" | "mod") {
            directory.to_path_buf()
        } else {
            directory.join(stem.as_ref())
        };
        let mut attribute_path = None;
        for (index, line) in lines.iter().enumerate() {
            if !hidden[index] {
                continue;
            }
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("#[path = \"") {
                attribute_path = rest.split('"').next().map(|named| directory.join(named));
                continue;
            }
            let Some(name) = declared_module(trimmed) else {
                continue;
            };
            let file = attribute_path
                .take()
                .unwrap_or_else(|| children.join(format!("{name}.rs")));
            modules.push(children.join(name));
            modules.push(file);
        }
    }
    modules
}

/// The name of a file module declared by `line` (`mod name;`, with any visibility).
fn declared_module(line: &str) -> Option<&str> {
    let rest = line.strip_suffix(';')?;
    let rest = match rest.strip_prefix("pub") {
        Some(visible) => visible
            .split_once(' ')
            .map(|(_, after)| after)?
            .trim_start(),
        None => rest,
    };
    let name = rest.strip_prefix("mod ")?.trim();
    name.chars()
        .all(|c| c.is_alphanumeric() || c == '_')
        .then_some(name)
}

/// Marks every line that belongs to a `#[cfg(test)]` item: its attributes, and the item up to its
/// closing brace or terminating semicolon.
fn test_only_lines(lines: &[&str]) -> Vec<bool> {
    let mut hidden = vec![false; lines.len()];
    let mut index = 0;
    while index < lines.len() {
        let trimmed = lines[index].trim();
        if !(trimmed == "#[cfg(test)]" || trimmed.starts_with("#[cfg(all(test")) {
            index += 1;
            continue;
        }
        let mut braces = 0i32;
        let mut opened = false;
        while index < lines.len() {
            hidden[index] = true;
            let line = lines[index].trim();
            for byte in line.bytes() {
                match byte {
                    b'{' => {
                        braces += 1;
                        opened = true;
                    }
                    b'}' => braces -= 1,
                    _ => {}
                }
            }
            index += 1;
            if (opened && braces == 0)
                || (!opened && !line.starts_with("#[") && line.ends_with(';'))
            {
                break;
            }
        }
    }
    hidden
}

fn missing_roles(
    crate_name: &str,
    sources: &[PathBuf],
    roles: &[&str],
    out: &mut BTreeMap<String, usize>,
) {
    for role in roles {
        let present = sources.iter().any(|src| match role.strip_suffix('/') {
            Some(directory) => src.join(directory).is_dir(),
            None => src.join(role).is_file(),
        });
        if !present {
            bump(out, &format!("missing_role:{crate_name}:{role}"));
        }
    }
}

fn stale_agents_refs(
    workspace: &Path,
    crate_dir: &Path,
    crate_name: &str,
    agents: &Path,
    out: &mut BTreeMap<String, usize>,
) {
    let text = fs::read_to_string(agents).expect("UTF-8 AGENTS.md");
    for (index, token) in text.split('`').enumerate() {
        if index % 2 == 0 {
            continue;
        }
        let Some(target) = referenced_path(workspace, crate_dir, token) else {
            continue;
        };
        if !target.exists() {
            bump(out, &format!("stale_agents_ref:{crate_name}:{token}"));
        }
    }
}

/// Resolves a backticked token that names a `src/` file or directory; patterns, globs and prose
/// are skipped.
fn referenced_path(workspace: &Path, crate_dir: &Path, token: &str) -> Option<PathBuf> {
    if token.is_empty()
        || token
            .chars()
            .any(|c| c.is_whitespace() || "*{}<>|(),:".contains(c))
    {
        return None;
    }
    if !(token.ends_with(".rs") || token.ends_with(".md") || token.ends_with('/')) {
        return None;
    }
    if token.starts_with("src/") {
        return Some(crate_dir.join(token));
    }
    if !token.contains("/src/") {
        return None;
    }
    if token.starts_with("crates/") {
        return Some(workspace.join(token));
    }
    if token.starts_with("tessera-") {
        return Some(workspace.join("crates").join(token));
    }
    None
}

fn crate_dirs(crates: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<_> = fs::read_dir(crates)
        .expect("read crates directory")
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| !crate_roles::in_pro(path, crates.parent().expect("workspace")))
        .filter(|path| path.join("Cargo.toml").is_file())
        .collect();
    dirs.sort();
    dirs
}

fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).expect("read source directory") {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn relative(workspace: &Path, path: &Path) -> String {
    path.strip_prefix(workspace)
        .expect("workspace file")
        .to_string_lossy()
        .replace('\\', "/")
}

fn bump(out: &mut BTreeMap<String, usize>, key: &str) {
    *out.entry(key.to_owned()).or_default() += 1;
}

/// The fields of `LayoutSpec` and the names of its `&self` helpers, read from its definition.
fn layout_spec_names(workspace: &Path) -> Vec<String> {
    let text = fs::read_to_string(workspace.join("crates/tessera-ui/src/toolkit/layout/spec.rs"))
        .expect("LayoutSpec definition");
    let mut names = Vec::new();
    let mut within = None;
    for line in text.lines() {
        match within {
            None if line.starts_with("pub struct LayoutSpec ") => within = Some(true),
            None if line.starts_with("impl LayoutSpec ") => within = Some(false),
            None => {}
            Some(_) if line == "}" => within = None,
            Some(fields) => {
                let trimmed = line.trim_start();
                let name = if fields {
                    trimmed
                        .strip_prefix("pub ")
                        .and_then(|rest| rest.split_once(':'))
                } else {
                    trimmed
                        .strip_prefix("pub const fn ")
                        .or_else(|| trimmed.strip_prefix("pub fn "))
                        .and_then(|rest| rest.split_once("(&self"))
                };
                if let Some((name, _)) = name {
                    names.push(name.to_owned());
                }
            }
        }
    }
    assert!(
        names.contains(&"span".to_owned()),
        "LayoutSpec fields: {names:?}"
    );
    names
}

/// The `layout.<name>` reads of a `LayoutSpec` field or helper on the production lines of `path`.
fn layout_reads(path: &Path, names: &[String]) -> usize {
    let text = fs::read_to_string(path).expect("UTF-8 Rust file");
    let lines: Vec<_> = text.lines().collect();
    let test_only = test_only_lines(&lines);
    lines
        .iter()
        .zip(test_only)
        .filter(|(_, hidden)| !hidden)
        .map(|(line, _)| {
            line.match_indices("layout.")
                .filter(|(at, _)| !line[..*at].ends_with(|c: char| c.is_alphanumeric() || c == '_'))
                .filter(|(at, found)| {
                    let rest = &line[at + found.len()..];
                    let end = rest
                        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .unwrap_or(rest.len());
                    names.iter().any(|name| *name == rest[..end])
                })
                .count()
        })
        .sum()
}

/// The production lines of `path` that match a string literal against a node id.
fn id_patterns(path: &Path) -> usize {
    const MATCHERS: [&str; 9] = [
        ".ends_with(\"",
        ".starts_with(\"",
        ".contains(\"",
        ".split(\"",
        ".split_once(\"",
        ".rsplit_once(\"",
        ".strip_prefix(\"",
        ".strip_suffix(\"",
        ".find(\"",
    ];
    let text = fs::read_to_string(path).expect("UTF-8 Rust file");
    let lines: Vec<_> = text.lines().collect();
    let test_only = test_only_lines(&lines);
    lines
        .iter()
        .zip(test_only)
        .filter(|(line, hidden)| {
            !hidden
                && MATCHERS.iter().any(|matcher| {
                    line.match_indices(matcher).any(|(at, found)| {
                        line[at + found.len()..].starts_with('/')
                            || line[..at].contains("id.to_string()")
                    })
                })
        })
        .count()
}

#[path = "module_organization_rules/page_trees.rs"]
mod page_trees;
