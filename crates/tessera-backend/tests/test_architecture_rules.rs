// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace test-architecture ratchet. Existing debt can only shrink; new debt fails at its source.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const TRIPLES: [&str; 3] = [
    "x86_64-unknown-linux-gnu",
    "aarch64-apple-darwin",
    "x86_64-pc-windows-msvc",
];
const FORBIDDEN_FEATURES: [&str; 4] = [
    "test-support",
    "test-hooks",
    "native-test-support",
    "contract",
];
/// Test-authoring crates the workspace rejects: fakes replace `mockall` and removed shared state
/// replaces `serial_test`. An exception is an allow-list entry with a design note.
const FORBIDDEN_DEV_DEPENDENCIES: [&str; 2] = ["serial_test", "mockall"];
/// The macOS calls that send an event to the session or move its pointer, and the program that a
/// script asks to do so. A test that uses one can act on a window of the person at the computer; it
/// sends its events to its own window.
const SESSION_EVENTS: [&str; 5] = [
    "CGEvent::post",
    "CGEventPost",
    "CGWarpMouseCursorPosition",
    "CGDisplayMoveCursorToPoint",
    "System Events",
];
/// The one test that may move the pointer of the session, and the switch that it must ask for.
const SESSION_EVENT_EXCEPTION: (&str, &str) = (
    "crates/tessera-backend-macos/tests/smoke_macos_live/macos_fullscreen_live.rs",
    "std::env::var_os(\"TESSERA_FULLSCREEN_LIVE\").is_none()",
);

/// Where no production code asks for the system: the platform layer of `tessera-app` gives the answer
/// as a value, so that a test on any system can give another one.
const WITHOUT_A_SYSTEM: [&str; 2] = [
    "crates/tessera-core/src/",
    "crates/tessera-app/src/wiring/sync",
];

/// The crate directory at run time: Nextest remaps it to the guest checkout, so a
/// relocated replay reads the guest instead of the build host path.
fn manifest_dir() -> PathBuf {
    PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR")
            .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string()),
    )
}

#[test]
fn test_architecture_rules_are_on_a_strict_ratchet() {
    let manifest = manifest_dir();
    let workspace = manifest
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let mut actual = scan(workspace);
    for triple in TRIPLES {
        metadata_features(workspace, triple, &mut actual);
    }

    let allowlist =
        fs::read_to_string(manifest_dir().join("tests/test_architecture_allowlist.txt"))
            .expect("architecture allow-list");
    let baseline = parse_allowlist(&allowlist);
    let new_or_increased: Vec<_> = actual
        .iter()
        .filter_map(|(key, count)| match baseline.get(key) {
            Some(limit) if count <= limit => None,
            _ => Some(format!(
                "{} ({}; baseline {})",
                key,
                count,
                baseline.get(key).unwrap_or(&0)
            )),
        })
        .collect();
    let decreased: Vec<_> = baseline
        .iter()
        .filter(|(key, count)| actual.get(*key).unwrap_or(&0) < *count)
        .map(|(key, count)| format!("{key} ({} -> {count})", actual.get(key).unwrap_or(&0)))
        .collect();

    assert!(
        new_or_increased.is_empty(),
        "new or increased test-architecture violations:\n{}",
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

fn metadata_features(workspace: &Path, triple: &str, out: &mut BTreeMap<String, usize>) {
    let result = Command::new("cargo")
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--filter-platform",
            triple,
            "--manifest-path",
        ])
        .arg(workspace.join("Cargo.toml"))
        .output()
        .unwrap_or_else(|error| panic!("cargo metadata for {triple}: {error}"));
    assert!(
        result.status.success(),
        "cargo metadata for {triple} failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&result.stdout).expect("metadata JSON");
    for package in metadata["packages"].as_array().expect("packages") {
        let name = package["name"].as_str().expect("package name");
        let manifest = package["manifest_path"].as_str().expect("manifest path");
        let path = Path::new(manifest)
            .strip_prefix(workspace)
            .expect("workspace package")
            .to_string_lossy()
            .replace('\\', "/");
        // The core is also tested alone, without the Pro packages.
        if path.starts_with("crates/tessera-pro/") {
            continue;
        }
        // Cargo lists integration targets (including explicit targets) on every triple.
        // Count each package once. An absent allowance means zero programs.
        if triple == TRIPLES[0] {
            let programs = package["targets"]
                .as_array()
                .expect("package targets")
                .iter()
                .filter(|target| target["kind"][0] == "test")
                .count();
            if programs > 0 {
                out.insert(format!("programs:{name}"), programs);
            }
        }
        if !name.starts_with("tessera-") {
            continue;
        }
        for feature in FORBIDDEN_FEATURES {
            if package["features"].get(feature).is_some() {
                bump(out, &format!("feature:{feature}:{path}"));
            }
        }
        for dependency in package["dependencies"].as_array().expect("dependencies") {
            let dependency_name = dependency["name"].as_str().expect("dependency name");
            if dependency["kind"].as_str() == Some("dev")
                && FORBIDDEN_DEV_DEPENDENCIES.contains(&dependency_name)
            {
                bump(out, &format!("dev-dependency:{dependency_name}:{path}"));
            }
        }
    }
}

fn scan(workspace: &Path) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    let crates = workspace.join("crates");
    for path in rust_files(&crates) {
        let relative = path.strip_prefix(workspace).expect("workspace file");
        let rel = relative.to_string_lossy().replace('\\', "/");
        if rel.ends_with("/test_architecture_rules.rs") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("UTF-8 Rust file");
        let lines: Vec<_> = text.lines().collect();
        if rel.contains("/src/") {
            if rel
                .rsplit('/')
                .next()
                .is_some_and(|name| name.ends_with("_tests.rs"))
            {
                bump(&mut out, &format!("standalone-tests:{rel}"));
            }
            for (index, line) in lines.iter().enumerate() {
                let trimmed = line.trim();
                if !is_support_crate(&rel) && is_ungated_test_module(&lines, index) {
                    bump(&mut out, &format!("ungated-test-module:{rel}"));
                }
                if trimmed.starts_with("#[cfg(any(") && trimmed.contains("test") {
                    bump(&mut out, &format!("cfg-any-test:{rel}"));
                }
            }
            for span in oversized_test_modules(&lines) {
                bump(&mut out, &format!("oversized-unit:{rel}"));
                let _ = span;
            }
        }
        if rel.starts_with("crates/tessera-app/tests/") {
            for attribute in text
                .split("#[")
                .chain(text.split("#!["))
                .filter_map(|part| {
                    part.strip_prefix("cfg(")?
                        .split_once(']')
                        .map(|(cfg, _)| cfg)
                })
            {
                if names_a_system(attribute) {
                    bump(&mut out, &format!("os-gate:{rel}"));
                }
            }
        }
        let test_from = first_test_line(&rel, &lines);
        if WITHOUT_A_SYSTEM.iter().any(|place| rel.starts_with(place)) {
            for _ in 0..platform_conditions(&lines[..test_from]) {
                bump(&mut out, &format!("platform-condition:{rel}"));
            }
        }
        for _ in 0..session_events(&rel, &text, test_from) {
            bump(&mut out, &format!("session-event:{rel}"));
        }
        if rel.contains("/tests/") {
            if rel
                .rsplit('/')
                .next()
                .is_some_and(|name| name.starts_with("part_") && name.ends_with(".rs"))
            {
                bump(&mut out, &format!("part-file:{rel}"));
            }
            for (index, line) in lines.iter().enumerate() {
                if line.contains("#[path") && line.contains("../..") {
                    bump(&mut out, &format!("parent-path:{rel}"));
                }
                if !is_tier4(&rel) {
                    if line.contains("sleep(") || line.contains("sleep ( ") {
                        bump(&mut out, &format!("sleep:{rel}"));
                    }
                    if line.contains("UNRUN:") {
                        bump(&mut out, &format!("unrun:{rel}"));
                    }
                }
                let _ = index;
            }
        }
        // Production retry/poll pacing is not a test sleep. Nested test files were
        // already counted by the `/tests/` scan above.
        if rel.contains("/src/")
            && !rel.contains("/tests/")
            && !is_tier4(&rel)
            && !is_support_crate(&rel)
        {
            for line in &lines[test_from..] {
                if line.contains("sleep(") || line.contains("sleep ( ") {
                    bump(&mut out, &format!("sleep:{rel}"));
                }
            }
            for line in &lines {
                if line.contains("UNRUN:") {
                    bump(&mut out, &format!("unrun:{rel}"));
                }
            }
        }
    }
    out
}

/// Whether a condition of `cfg` names a system.
fn names_a_system(condition: &str) -> bool {
    condition
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|word| matches!(word, "target_os" | "unix" | "windows" | "target_family"))
}

/// How many lines, not comments, decide by the system of the build.
fn platform_conditions(lines: &[&str]) -> usize {
    let decides = |line: &&&str| {
        let condition = ["cfg!(", "cfg(", "cfg_attr("]
            .iter()
            .find_map(|start| line.split_once(start));
        !line.trim_start().starts_with("//")
            && (condition.is_some_and(|(_, condition)| names_a_system(condition))
                || line.contains("consts::OS")
                || line.contains("consts::FAMILY"))
    };
    lines.iter().filter(decides).count()
}

#[test]
fn a_decision_by_the_system_is_found_outside_comments() {
    for line in [
        "    !cfg!(windows) || is_windows_name(path)",
        "const LONGEST: usize = if cfg!(windows) { 150 } else { 255 };",
        "#[cfg(not(unix))]",
        "#[cfg_attr(target_os = \"macos\", allow(dead_code))]",
        "    match std::env::consts::OS {",
    ] {
        assert_eq!(platform_conditions(&[line]), 1, "{line}");
    }
    for line in [
        "// `cfg!(windows)` is asked elsewhere.",
        "#[cfg(test)]",
        "    is_windows_name(path)",
    ] {
        assert_eq!(platform_conditions(&[line]), 0, "{line}");
    }
}

/// Dev-only `*-test-support` crates export the harnesses and the live-session guards that print `UNRUN:`; only production `src/` and the tests are held to the gates.
fn is_support_crate(rel: &str) -> bool {
    rel.split('/')
        .nth(1)
        .is_some_and(|name| name.ends_with("-test-support"))
}

/// The line where the test code of a file starts.
fn first_test_line(rel: &str, lines: &[&str]) -> usize {
    if rel.contains("/tests/")
        || is_support_crate(rel)
        || rel.ends_with("/tests.rs")
        || rel.ends_with("_tests.rs")
    {
        return 0;
    }
    lines
        .iter()
        .position(|line| line.trim() == "#[cfg(test)]")
        .unwrap_or(lines.len())
}

/// How many lines of test code, not comments, act on the session: they use one of
/// [`SESSION_EVENTS`], or they warp the pointer in a file that has the real macOS client.
fn session_events(rel: &str, text: &str, test_from: usize) -> usize {
    let (exception, switch) = SESSION_EVENT_EXCEPTION;
    if rel == exception && text.contains(switch) {
        return 0;
    }
    let real_client = text.contains("SystemAxClient");
    text.lines()
        .skip(test_from)
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| {
            SESSION_EVENTS.iter().any(|call| line.contains(call))
                || (real_client && line.contains(".warp_pointer("))
        })
        .count()
}

#[test]
fn a_call_that_sends_an_event_to_the_session_is_found_outside_comments() {
    let found = |rel: &str, text: &str| {
        let lines: Vec<_> = text.lines().collect();
        session_events(rel, text, first_test_line(rel, &lines))
    };
    let test = "crates/a/tests/a.rs";
    assert_eq!(found(test, "    CGEvent::post(tap, Some(&event));"), 1);
    assert_eq!(found(test, "unsafe { CGWarpMouseCursorPosition(at) };"), 1);
    assert_eq!(found(test, "tell application \\\"System Events\\\""), 1);
    assert_eq!(
        found(test, "//! `CGEventPost`, which would need a grant"),
        0
    );
    assert_eq!(found(test, "window.sendEvent(&event);"), 0);
    // The fake client moves no pointer.
    let warp = "client.warp_pointer(1, 2);";
    let real = format!("let client = SystemAxClient::new();\n{warp}");
    assert_eq!(found(test, warp), 0);
    assert_eq!(found(test, &real), 1);
    // In a file of the product only the test code counts.
    let source = "CGEvent::post(a);\n#[cfg(test)]\nmod tests { CGEvent::post(b); }";
    assert_eq!(found("crates/a/src/a.rs", source), 1);
    let (exception, switch) = SESSION_EVENT_EXCEPTION;
    assert_eq!(found(exception, &real), 1);
    assert_eq!(found(exception, &format!("{switch}\n{real}")), 0);
}

/// A `conformance`, `test_support` or `contract*` module declared without a `#[cfg(..)]` gate.
/// `contracts` is the canonical backend role (the neutral trait impls), production code.
fn is_ungated_test_module(lines: &[&str], index: usize) -> bool {
    let Some((_, after)) = lines[index].trim().split_once("mod ") else {
        return false;
    };
    let name: String = after
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if !(name.starts_with("conformance")
        || name.starts_with("test_support")
        || (name.starts_with("contract") && name != "contracts"))
    {
        return false;
    }
    !lines[index.saturating_sub(5)..index]
        .iter()
        .any(|previous| previous.trim().starts_with("#[cfg("))
}

fn oversized_test_modules(lines: &[&str]) -> Vec<usize> {
    let mut result = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if lines[index].trim() != "#[cfg(test)]" {
            index += 1;
            continue;
        }
        let start = index;
        let mut braces = 0i32;
        let mut opened = false;
        while index < lines.len() {
            for byte in lines[index].bytes() {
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
            if opened && braces == 0 {
                break;
            }
        }
        if index - start - 1 > 150 {
            result.push(start);
        }
    }
    result
}

fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).expect("read workspace crate directory") {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                if path != root.join("tessera-pro")
                    && path != root.join("tessera-ui-platform-windows/vendor")
                    && path.file_name().is_some_and(|name| name != "target")
                {
                    pending.push(path);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn is_tier4(path: &str) -> bool {
    path.split('/').any(|part| part.starts_with("smoke_"))
}

fn bump(out: &mut BTreeMap<String, usize>, key: &str) {
    *out.entry(key.to_owned()).or_default() += 1;
}
