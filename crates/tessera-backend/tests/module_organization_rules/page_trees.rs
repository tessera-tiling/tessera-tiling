// SPDX-License-Identifier: GPL-3.0-or-later
//! A surface must survive a refused tree. Checks may still handle the error.

use super::*;

fn stops_on_refusal(source: &str) -> bool {
    let lines: Vec<_> = source
        .lines()
        .map(|line| {
            if line.trim() == "#[test]" {
                "#[cfg(test)]"
            } else {
                line
            }
        })
        .collect();
    let hidden = test_only_lines(&lines);
    let code: String = lines
        .iter()
        .zip(hidden)
        .filter(|(_, hidden)| !hidden)
        .flat_map(|(line, _)| {
            line.split("//")
                .next()
                .unwrap_or_default()
                .split_whitespace()
        })
        .collect();
    code.match_indices("Tree::new(").any(|(start, call)| {
        let mut depth = 1;
        let rest = &code[start + call.len()..];
        for (i, c) in rest.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => continue,
            }
            if depth == 0 {
                let suffix = &rest[i + 1..];
                return suffix.starts_with(".expect(") || suffix.starts_with(".unwrap(");
            }
        }
        false
    })
}

#[test]
fn catches_inline_and_wrapped_calls_but_allows_checks() {
    assert!(stops_on_refusal("Tree::new(root).unwrap()"));
    assert!(stops_on_refusal(
        "Tree::new(\n    build(page),\n).expect(\"valid\")"
    ));
    assert!(!stops_on_refusal("Tree::new(root).ok()?; other.unwrap()"));
    assert!(!stops_on_refusal(
        "#[test]\nfn checks() { Tree::new(root).unwrap(); }"
    ));
}

#[test]
fn production_never_expects_a_page_tree() {
    let manifest = manifest_dir();
    let workspace = manifest.parent().unwrap().parent().unwrap();
    let crates = workspace.join("crates");
    let mut packages = crate_dirs(&crates);
    let pro = crates.join("tessera-pro");
    if pro.is_dir() {
        packages.extend(fs::read_dir(pro).unwrap().map(|e| e.unwrap().path()));
    }
    let mut violations = Vec::new();
    for package in packages {
        let src = package.join("src");
        if !src.is_dir()
            || matches!(
                package
                    .file_name()
                    .and_then(|name| name.to_str())
                    .and_then(role_of),
                Some(Role::TestSupport)
            )
        {
            continue;
        }
        let files = rust_files(&src);
        let tests = test_only_modules(&files);
        for path in files {
            if tests.iter().any(|module| path.starts_with(module)) {
                continue;
            }
            let source = fs::read_to_string(&path).unwrap();
            if source.contains("Tree") && stops_on_refusal(&source) {
                violations.push(relative(workspace, &path));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "fallible tree forced in {violations:?}"
    );
}
