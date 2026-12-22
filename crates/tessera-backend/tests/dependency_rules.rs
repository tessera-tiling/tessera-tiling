// SPDX-License-Identifier: GPL-3.0-or-later
//! The crate topology rules of the workspace, run against `cargo metadata`.
//!
//! Every crate has one role read from its name ([`crate_roles::role_of`]), and the role decides
//! what the crate may be:
//! - R1, split: a crate exists only with two or more workspace consumers, or with a role whose
//!   boundary this test enforces, or as one leaf of a family.
//! - R2, role: a crate no role claims is refused.
//! - R3, edges: each role depends only on the roles its row of [`refuses`] lets it name. Crate
//!   edges are `cfg`-gated, so every edge is judged for each target triple and a violation names
//!   the triple it appears on. Dev- and build-dependencies count.
//! - R4, linkage: only plugin libraries are `cdylib`, and only a plugin library links a provider.
//! - R5, test shape: every provider owns a `provider_core_values` test target, every adapter and
//!   the shared driver a `contract` test target.
//!
//! A finding is fixed at its root, never listed here: the only way past a rule is an entry of
//! [`ACCEPTED_DEVIATIONS`], which carries its rule, the date it was granted and its reason, and
//! which fails the test as soon as the finding it excuses is gone.

mod crate_roles;

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;
use std::sync::LazyLock;

use crate_roles::{BOUNDED, Role, role_of};

const TRIPLES: [Triple; 3] = [
    Triple {
        name: "x86_64-unknown-linux-gnu",
        os: "linux",
        family: "unix",
    },
    Triple {
        name: "aarch64-apple-darwin",
        os: "macos",
        family: "unix",
    },
    Triple {
        name: "x86_64-pc-windows-msvc",
        os: "windows",
        family: "windows",
    },
];

#[derive(Clone, Copy)]
struct Triple {
    name: &'static str,
    os: &'static str,
    family: &'static str,
}

/// The coherence rule a finding breaks.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Rule {
    Split,
    Role,
    Edge,
    Linkage,
    TestShape,
}

impl Rule {
    fn tag(self) -> &'static str {
        match self {
            Rule::Split => "R1 split",
            Rule::Role => "R2 role",
            Rule::Edge => "R3 edge",
            Rule::Linkage => "R4 linkage",
            Rule::TestShape => "R5 test shape",
        }
    }
}

/// One break of a rule: the crate or edge (`from -> to`) it names, and what was seen.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Finding {
    rule: Rule,
    subject: String,
    detail: String,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.rule.tag(), self.detail)
    }
}

/// A finding the workspace keeps on purpose, with the date it was granted and why.
struct Deviation {
    id: &'static str,
    rule: Rule,
    subject: &'static str,
    since: &'static str,
    reason: &'static str,
}

const ACCEPTED_DEVIATIONS: &[Deviation] = &[
    Deviation {
        id: "AD1",
        rule: Rule::Edge,
        subject: "tessera-ui-macos -> tessera-backend-test-support",
        since: "2026-12-12",
        reason: "the macOS Accessibility live-run harness (signed smoke bundle, lock, private \
                 home) has one source shared by the backend and the provider",
    },
    Deviation {
        id: "AD2",
        rule: Rule::Linkage,
        subject: "tessera-app -> tessera-ui-macos",
        since: "2026-12-12",
        reason: "macOS ships one native toolkit that is always present, so its provider is linked \
                 into the binary; Linux providers load as plugin libraries",
    },
    Deviation {
        id: "AD2",
        rule: Rule::Linkage,
        subject: "tessera-app -> tessera-ui-windows",
        since: "2026-12-12",
        reason: "Windows ships one native toolkit that is always present, so its provider is \
                 linked into the binary; Linux providers load as plugin libraries",
    },
    Deviation {
        id: "AD2",
        rule: Rule::Linkage,
        subject: "tessera-app -> tessera-ui-iced",
        since: "2026-12-12",
        reason: "on macOS and Windows the opt-in iced provider is linked next to the native one; \
                 on Linux it loads as a plugin library",
    },
    Deviation {
        id: "AD6",
        rule: Rule::Linkage,
        subject: "tessera-ui-linux-test-support -> tessera-ui-adwaita",
        since: "2026-12-12",
        reason: "the Linux test support drives the Adwaita widget suite, so its optional `adwaita` \
                 feature links the provider; the crate is a dev-dependency only, so no release \
                 build links it",
    },
];

/// How a dependency is declared.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Kind {
    Normal,
    Dev,
    Build,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Edge {
    from: String,
    to: String,
    kind: Kind,
    triple: &'static str,
}

impl std::fmt::Display for Edge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self.kind {
            Kind::Normal => "",
            Kind::Dev => " (dev-dependency)",
            Kind::Build => " (build-dependency)",
        };
        write!(f, "{} -> {}{kind} on {}", self.from, self.to, self.triple)
    }
}

/// One workspace crate as the rules see it.
#[derive(Clone, Debug)]
struct Package {
    name: String,
    /// The crate types of its library target; empty for a binary-only crate.
    crate_types: Vec<String>,
    /// The names of its test targets.
    tests: BTreeSet<String>,
}

struct Workspace {
    packages: Vec<Package>,
    edges: Vec<Edge>,
}

/// The adapters that may name the shared driver.
const BRIDGE_USERS: [&str; 2] = ["tessera-backend-gnome", "tessera-backend-kwin"];
/// The neutral crates a crate of the backend family may name.
const BACKEND_NEUTRALS: [&str; 2] = ["tessera-core", "tessera-frame"];
/// The neutral crates a crate of the UI family may name.
const UI_NEUTRALS: [&str; 4] = [
    "tessera-core",
    "tessera-i18n",
    "tessera-settings",
    "winappsdk-notifications",
];

/// The family a crate belongs to: the contract it serves, or the application.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Family {
    Backend,
    Ui,
    App,
    Neutral,
}

fn family_of(name: &str) -> Family {
    if name.starts_with("tessera-backend") {
        Family::Backend
    } else if name.starts_with("tessera-ui") {
        Family::Ui
    } else if name.starts_with("tessera-app") {
        Family::App
    } else {
        Family::Neutral
    }
}

fn bounded(name: &str) -> Option<&'static [&'static str]> {
    BOUNDED
        .iter()
        .find(|(bounded, _)| *bounded == name)
        .map(|(_, allowed)| *allowed)
}

/// Whether the role table refuses the edge `from -> to` of `kind`. Crates without a role are
/// judged by R2, not here.
fn refuses(from: &str, to: &str, kind: Kind) -> bool {
    let (Some(source), Some(target)) = (role_of(from), role_of(to)) else {
        return false;
    };
    if from == to {
        return false;
    }
    match target {
        // Test support is a dev-dependency of its own family; support crates build on each other.
        Role::TestSupport => {
            return !(source == Role::TestSupport
                || source == Role::CompositionRoot
                || (kind == Kind::Dev
                    && (family_of(from) == family_of(to) || family_of(to) == Family::App)));
        }
        Role::BuildSupport => return kind == Kind::Normal,
        _ => {}
    }
    let ui = |extra: &[Role]| {
        !(to == "tessera-ui" || UI_NEUTRALS.contains(&to) || extra.contains(&target))
    };
    match source {
        Role::CompositionRoot => false,
        // Adapter doubles live in the adapter behind `test-doubles`; test support names none.
        // The app harness drives the real adapters of the session it tests (GNOME shell control, the macOS accessibility client).
        Role::TestSupport
            if from != "tessera-app-test-support"
                && matches!(target, Role::Adapter | Role::SharedDriver) =>
        {
            true
        }
        Role::TestSupport => {
            !(family_of(from) == family_of(to)
                || family_of(from) == Family::App
                || target == Role::Neutral)
        }
        Role::BuildSupport => target != Role::Neutral,
        // The UI contract's tests read the value tables that implement its names.
        Role::Contract if kind == Kind::Dev && target == Role::ValueTables => false,
        Role::Contract | Role::Neutral => !bounded(from).unwrap_or_default().contains(&to),
        Role::Adapter => {
            !(to == "tessera-backend"
                || BACKEND_NEUTRALS.contains(&to)
                || (target == Role::SharedDriver && BRIDGE_USERS.contains(&from)))
        }
        Role::SharedDriver => !(to == "tessera-backend" || BACKEND_NEUTRALS.contains(&to)),
        Role::Provider => ui(&[
            Role::SharedToolkit,
            Role::PlatformServices,
            Role::ValueTables,
        ]),
        Role::SharedToolkit => ui(&[Role::PlatformServices, Role::ValueTables]),
        Role::PlatformServices => ui(&[Role::ValueTables]),
        Role::ValueTables => to != "tessera-ui",
        Role::PluginLibrary => !(to == "tessera-ui" || target == Role::Provider),
    }
}

/// Every edge of `edges` the role table refuses.
fn violations(edges: &[Edge]) -> Vec<Edge> {
    edges
        .iter()
        .filter(|edge| refuses(&edge.from, &edge.to, edge.kind))
        .cloned()
        .collect()
}

/// Every finding of R1 to R5 in `workspace`.
fn findings(workspace: &Workspace) -> Vec<Finding> {
    let mut found = BTreeSet::new();
    let mut consumers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for edge in &workspace.edges {
        if edge.from != edge.to {
            consumers.entry(&edge.to).or_default().insert(&edge.from);
        }
    }
    for package in &workspace.packages {
        let name = package.name.as_str();
        let Some(role) = role_of(name) else {
            found.insert(Finding {
                rule: Rule::Role,
                subject: name.to_owned(),
                detail: format!("{name} matches no crate role"),
            });
            continue;
        };
        let enforced = matches!(
            role,
            Role::Adapter
                | Role::Provider
                | Role::PluginLibrary
                | Role::TestSupport
                | Role::BuildSupport
                | Role::CompositionRoot
                | Role::Neutral
        );
        let count = consumers.get(name).map_or(0, BTreeSet::len);
        if !enforced && count < 2 {
            found.insert(Finding {
                rule: Rule::Split,
                subject: name.to_owned(),
                detail: format!(
                    "{name} ({role:?}) has {count} workspace consumer(s) and no enforced boundary"
                ),
            });
        }
        let cdylib = package.crate_types.iter().any(|kind| kind == "cdylib");
        if (role == Role::PluginLibrary) != cdylib && !package.crate_types.is_empty() {
            found.insert(Finding {
                rule: Rule::Linkage,
                subject: name.to_owned(),
                detail: format!(
                    "{name} ({role:?}) builds {:?}; only plugin libraries are cdylib",
                    package.crate_types
                ),
            });
        }
        let required = match role {
            Role::Provider => Some("provider_core_values"),
            Role::Adapter | Role::SharedDriver => Some("contract"),
            _ => None,
        };
        if let Some(target) = required
            && !package.tests.contains(target)
        {
            found.insert(Finding {
                rule: Rule::TestShape,
                subject: name.to_owned(),
                detail: format!("{name} ({role:?}) has no `{target}` test target"),
            });
        }
    }
    for edge in violations(&workspace.edges) {
        found.insert(Finding {
            rule: Rule::Edge,
            subject: format!("{} -> {}", edge.from, edge.to),
            detail: edge.to_string(),
        });
    }
    for edge in &workspace.edges {
        let links_provider = edge.kind == Kind::Normal
            && edge.from != edge.to
            && role_of(&edge.to) == Some(Role::Provider)
            && role_of(&edge.from) != Some(Role::PluginLibrary);
        // One finding per edge, whichever triples link it.
        if links_provider {
            let subject = format!("{} -> {}", edge.from, edge.to);
            found.insert(Finding {
                rule: Rule::Linkage,
                detail: format!("{subject} links a provider; only a plugin library does"),
                subject,
            });
        }
    }
    found.into_iter().collect()
}

fn excuses(deviation: &Deviation, finding: &Finding) -> bool {
    deviation.rule == finding.rule && deviation.subject == finding.subject
}

/// The findings no deviation of `deviations` excuses.
fn unexcused(found: &[Finding], deviations: &[Deviation]) -> Vec<Finding> {
    found
        .iter()
        .filter(|finding| !deviations.iter().any(|d| excuses(d, finding)))
        .cloned()
        .collect()
}

/// The deviations that excuse no finding any more.
fn expired<'a>(found: &[Finding], deviations: &'a [Deviation]) -> Vec<&'a Deviation> {
    deviations
        .iter()
        .filter(|deviation| !found.iter().any(|finding| excuses(deviation, finding)))
        .collect()
}

/// `cfg(...)` expression of a `[target.'cfg(..)'.dependencies]` table, for `triple`.
fn cfg_holds(expression: &str, triple: Triple) -> bool {
    let mut tokens = tokenize(expression);
    tokens.reverse();
    let value = eval(&mut tokens, triple);
    assert!(tokens.is_empty(), "trailing tokens in cfg `{expression}`");
    value
}

fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        match ch {
            '(' | ')' | ',' | '=' => {
                if !current.trim().is_empty() {
                    tokens.push(current.trim().to_owned());
                }
                current.clear();
                tokens.push(ch.to_string());
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        tokens.push(current.trim().to_owned());
    }
    tokens
}

/// Pops one predicate off the reversed token stack.
fn eval(tokens: &mut Vec<String>, triple: Triple) -> bool {
    let word = tokens.pop().expect("a cfg predicate");
    match (word.as_str(), tokens.last().map(String::as_str)) {
        ("all" | "any" | "not", Some("(")) => {
            tokens.pop();
            let mut results = Vec::new();
            while tokens.last().map(String::as_str) != Some(")") {
                results.push(eval(tokens, triple));
                if tokens.last().map(String::as_str) == Some(",") {
                    tokens.pop();
                }
            }
            tokens.pop();
            match word.as_str() {
                "all" => results.iter().all(|&r| r),
                "any" => results.iter().any(|&r| r),
                _ => !results[0],
            }
        }
        (key, Some("=")) => {
            tokens.pop();
            let value = tokens.pop().expect("a cfg value");
            let value = value.trim_matches('"');
            match key {
                "target_os" => triple.os == value,
                "target_family" => triple.family == value,
                other => panic!("cfg key `{other}` is not modelled by dependency_rules"),
            }
        }
        ("unix", _) => triple.family == "unix",
        ("windows", _) => triple.family == "windows",
        (other, _) => panic!("cfg predicate `{other}` is not modelled by dependency_rules"),
    }
}

/// The workspace edges of one metadata document, for every triple.
fn edges_of(metadata: &serde_json::Value) -> Vec<Edge> {
    let packages = metadata["packages"].as_array().expect("packages");
    let members: BTreeSet<&str> = packages
        .iter()
        .map(|package| package["name"].as_str().expect("package name"))
        .collect();
    let mut edges = BTreeSet::new();
    for package in packages {
        let from = package["name"].as_str().expect("package name");
        for dependency in package["dependencies"].as_array().expect("dependencies") {
            let to = dependency["name"].as_str().expect("dependency name");
            if !members.contains(to) || to == from {
                continue;
            }
            let kind = match dependency["kind"].as_str() {
                Some("dev") => Kind::Dev,
                Some("build") => Kind::Build,
                _ => Kind::Normal,
            };
            for triple in TRIPLES {
                let applies = match dependency["target"].as_str() {
                    None => true,
                    Some(target) if target.starts_with("cfg(") => {
                        cfg_holds(&target["cfg(".len()..target.len() - 1], triple)
                    }
                    Some(target) => target == triple.name,
                };
                if applies {
                    edges.insert(Edge {
                        from: from.to_owned(),
                        to: to.to_owned(),
                        kind,
                        triple: triple.name,
                    });
                }
            }
        }
    }
    edges.into_iter().collect()
}

/// The crates of one metadata document, with their library crate types and test targets.
fn workspace_of(metadata: &serde_json::Value) -> Workspace {
    let packages = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .map(|package| {
            let targets = package["targets"].as_array().cloned().unwrap_or_default();
            let has_kind = |target: &serde_json::Value, wanted: &[&str]| {
                target["kind"].as_array().is_some_and(|kinds| {
                    kinds
                        .iter()
                        .any(|k| wanted.contains(&k.as_str().unwrap_or_default()))
                })
            };
            let crate_types = targets
                .iter()
                .filter(|target| has_kind(target, &["lib", "rlib", "cdylib", "dylib", "staticlib"]))
                .flat_map(|target| {
                    target["crate_types"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                })
                .map(|kind| kind.as_str().expect("crate type").to_owned())
                .collect();
            let tests = targets
                .iter()
                .filter(|target| has_kind(target, &["test"]))
                .map(|target| target["name"].as_str().expect("target name").to_owned())
                .collect();
            Package {
                name: package["name"].as_str().expect("package name").to_owned(),
                crate_types,
                tests,
            }
        })
        .collect();
    Workspace {
        packages,
        edges: edges_of(metadata),
    }
}

/// Read once per process: `cargo metadata` is the slow part.
static METADATA: LazyLock<serde_json::Value> = LazyLock::new(|| {
    // Read at run time, with the build-time values as the fallback: a test binary built on one host
    // and run on a VM must not carry the build host's cargo or checkout path.
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| env!("CARGO").into());
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string());
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(format!("{manifest_dir}/../../Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("metadata is JSON");
    let root =
        std::path::PathBuf::from(metadata["workspace_root"].as_str().expect("workspace root"));
    let packages = metadata["packages"].as_array_mut().expect("packages");
    let wrong_licence: Vec<_> = packages
        .iter()
        .filter(|package| {
            let manifest = package["manifest_path"].as_str().expect("manifest");
            // Exactly the Pro folder is Elastic-2.0; `license.workspace` would make it GPL.
            crate_roles::in_pro(std::path::Path::new(manifest), &root)
                != (package["license"] == "Elastic-2.0")
        })
        .map(|package| format!("{} has {}", package["name"], package["license"]))
        .collect();
    assert!(
        wrong_licence.is_empty(),
        "Elastic-2.0 is the licence of crates/tessera-pro/ and of nothing else:\n{}",
        wrong_licence.join("\n")
    );
    packages.retain(|package| {
        !crate_roles::in_pro(
            std::path::Path::new(package["manifest_path"].as_str().expect("manifest")),
            &root,
        )
    });
    for package in packages {
        for dependency in package["dependencies"].as_array().expect("dependencies") {
            if let Some(path) = dependency["path"].as_str() {
                assert!(
                    !crate_roles::in_pro(std::path::Path::new(path), &root),
                    "core dependency on Pro: {} -> {}",
                    package["name"],
                    dependency["name"]
                );
            }
        }
    }
    metadata
});

static WORKSPACE: LazyLock<Workspace> = LazyLock::new(|| workspace_of(&METADATA));

/// The feature that compiles an adapter's test doubles.
const TEST_DOUBLES: &str = "test-doubles";

/// Every place a shipped build would compile test doubles: a crate whose default features include
/// [`TEST_DOUBLES`], a normal or build dependency of a shipped crate that enables it, or a normal or
/// build dependency of a shipped crate on a test-support crate. Test-support crates may enable
/// doubles because no shipped crate reaches them outside its dev-dependencies.
fn test_double_leaks(metadata: &serde_json::Value) -> Vec<String> {
    let test_support = |name: &str| role_of(name) == Some(Role::TestSupport);
    let names = |value: &serde_json::Value| -> Vec<String> {
        value
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut found = Vec::new();
    for package in metadata["packages"].as_array().expect("packages") {
        let from = package["name"].as_str().expect("package name");
        if names(&package["features"]["default"])
            .iter()
            .any(|f| f == TEST_DOUBLES)
        {
            found.push(format!("{from} enables {TEST_DOUBLES} by default"));
        }
        if test_support(from) {
            continue;
        }
        for dependency in package["dependencies"].as_array().expect("dependencies") {
            if dependency["kind"].as_str() == Some("dev") {
                continue;
            }
            let to = dependency["name"].as_str().expect("dependency name");
            if names(&dependency["features"])
                .iter()
                .any(|f| f == TEST_DOUBLES)
            {
                found.push(format!(
                    "{from} enables {to}/{TEST_DOUBLES} outside its dev-dependencies"
                ));
            }
            if test_support(to) {
                found.push(format!(
                    "{from} depends on test-support {to} outside its dev-dependencies"
                ));
            }
        }
    }
    found
}

/// Every dependency of a member on a crate that is neither a member nor from a registry: the public
/// workspace builds from its own checkout, so a path or git dependency, for example into `pro/`,
/// is refused.
fn foreign_dependencies(metadata: &serde_json::Value) -> Vec<String> {
    let packages = metadata["packages"].as_array().expect("packages");
    let members: BTreeSet<&str> = packages
        .iter()
        .map(|package| package["name"].as_str().expect("package name"))
        .collect();
    let mut found = Vec::new();
    for package in packages {
        let from = package["name"].as_str().expect("package name");
        for dependency in package["dependencies"].as_array().expect("dependencies") {
            let to = dependency["name"].as_str().expect("dependency name");
            let source = dependency["source"].as_str().unwrap_or_default();
            if !members.contains(to)
                && !source.starts_with("registry+")
                && !source.starts_with("sparse+")
            {
                found.push(format!(
                    "{from} depends on non-member {to} from {dependency}"
                ));
            }
        }
    }
    found
}

fn listed(items: &[impl ToString]) -> String {
    items
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_workspace_follows_every_topology_rule() {
    let found = unexcused(&findings(&WORKSPACE), ACCEPTED_DEVIATIONS);
    assert!(found.is_empty(), "topology findings:\n{}", listed(&found));
}

#[test]
fn every_accepted_deviation_still_excuses_a_finding() {
    let gone: Vec<_> = expired(&findings(&WORKSPACE), ACCEPTED_DEVIATIONS)
        .into_iter()
        .map(|d| {
            format!(
                "{} {} `{}` (granted {}: {}) no longer exists; delete its entry",
                d.id,
                d.rule.tag(),
                d.subject,
                d.since,
                d.reason
            )
        })
        .collect();
    assert!(gone.is_empty(), "{}", gone.join("\n"));
}

#[test]
fn every_accepted_deviation_is_dated_and_reasoned() {
    for deviation in ACCEPTED_DEVIATIONS {
        let date: Vec<_> = deviation.since.split('-').collect();
        assert!(
            date.len() == 3
                && [4, 2, 2]
                    .iter()
                    .zip(&date)
                    .all(|(len, part)| part.len() == *len
                        && part.bytes().all(|b| b.is_ascii_digit())),
            "{} `{}` has no ISO date: {}",
            deviation.id,
            deviation.subject,
            deviation.since
        );
        assert!(
            !deviation.reason.trim().is_empty(),
            "{} has no reason",
            deviation.id
        );
    }
}

fn edge(from: &str, to: &str, triple: &'static str) -> Edge {
    Edge {
        from: from.to_owned(),
        to: to.to_owned(),
        kind: Kind::Normal,
        triple,
    }
}

fn dev_edge(from: &str, to: &str, triple: &'static str) -> Edge {
    Edge {
        kind: Kind::Dev,
        ..edge(from, to, triple)
    }
}

#[test]
fn a_clean_graph_passes() {
    let [linux, macos, windows] = TRIPLES.map(|triple| triple.name);
    let clean = [
        edge("tessera-backend-x11", "tessera-backend", linux),
        edge("tessera-backend-gnome", "tessera-backend-bridge", linux),
        edge("tessera-ui-gtk", "tessera-ui", linux),
        edge("tessera-ui-gtk", "tessera-ui-platform-freedesktop", linux),
        edge("tessera-ui-gtk", "tessera-ui-gtk-toolkit", linux),
        edge("tessera-ui-adwaita", "tessera-ui-gtk-toolkit", linux),
        edge("tessera-ui-plugin-gtk", "tessera-ui-adwaita", linux),
        edge("tessera-ui-macos", "tessera-settings", macos),
        edge("tessera-app", "tessera-backend-windows", windows),
        dev_edge("tessera-ui-macos", "tessera-ui-test-support", macos),
        dev_edge("tessera-backend-x11", "tessera-backend-test-support", linux),
        edge(
            "tessera-ui-test-support",
            "tessera-backend-test-support",
            linux,
        ),
        dev_edge("tessera-ui", "tessera-ui-tables", linux),
        edge(
            "tessera-ui-platform-windows",
            "winappsdk-notifications",
            windows,
        ),
    ];
    assert!(violations(&clean).is_empty(), "{:?}", violations(&clean));
}

#[test]
fn each_family_rule_names_the_edge_it_refuses() {
    let triple = TRIPLES[0].name;
    for (from, to) in [
        ("tessera-backend-x11", "tessera-settings"),
        ("tessera-backend-gnome", "tessera-config"),
        ("tessera-backend-x11", "tessera-backend-bridge"),
        ("tessera-backend-macos", "tessera-backend-x11"),
        ("tessera-backend-kwin", "tessera-ui"),
        ("tessera-ui-gtk", "tessera-backend-gnome"),
        ("tessera-ui-adwaita", "tessera-ui-gtk"),
        ("tessera-ui-iced", "tessera-ui-windows"),
        ("tessera-ui-qt", "tessera-ui-macos"),
        ("tessera-ui", "tessera-backend"),
        ("tessera-ui", "tessera-app"),
        ("tessera-backend-bridge", "tessera-settings"),
        ("tessera-settings", "tessera-backend"),
        ("tessera-config", "tessera-backend-bridge"),
        ("tessera-ui-gtk-toolkit", "tessera-ui-gtk"),
        ("tessera-ui-platform-macos", "tessera-ui-macos"),
        ("tessera-ui-tables", "tessera-settings"),
        ("tessera-ui-plugin-gtk", "tessera-core"),
        ("tessera-ui-gtk", "tessera-config"),
        ("tessera-ui-windows", "tessera-ui-test-support"),
    ] {
        let found = violations(&[edge(from, to, triple)]);
        assert_eq!(found.len(), 1, "{from} -> {to} must be refused");
        assert_eq!(found[0].to_string(), format!("{from} -> {to} on {triple}"));
    }
}

#[test]
fn test_support_is_a_dev_dependency_of_its_own_family_only() {
    let linux = TRIPLES[0].name;
    let found = violations(&[
        dev_edge("tessera-ui-macos", "tessera-backend-test-support", linux),
        dev_edge("tessera-core", "tessera-backend-test-support", linux),
        edge("tessera-backend-x11", "tessera-backend-test-support", linux),
    ]);
    assert_eq!(found.len(), 3, "{found:?}");
}

#[test]
fn test_support_names_no_adapter_or_bridge() {
    let linux = TRIPLES[0].name;
    let found = violations(&[
        edge(
            "tessera-backend-test-support",
            "tessera-backend-gnome",
            linux,
        ),
        edge(
            "tessera-backend-test-support",
            "tessera-backend-bridge",
            linux,
        ),
        dev_edge("tessera-backend-test-support", "tessera-backend-x11", linux),
    ]);
    assert_eq!(found.len(), 3, "{found:?}");
}

#[test]
fn an_edge_that_exists_on_windows_only_fails_for_the_windows_triple() {
    let metadata = serde_json::json!({
        "packages": [
            {"name": "tessera-backend-windows", "dependencies": [
                {"name": "tessera-backend", "kind": null, "target": null},
                {"name": "tessera-settings", "kind": "dev", "target": "cfg(windows)"},
            ]},
            {"name": "tessera-backend", "dependencies": []},
            {"name": "tessera-settings", "dependencies": []},
        ]
    });
    let found = violations(&edges_of(&metadata));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].to_string(),
        "tessera-backend-windows -> tessera-settings (dev-dependency) on x86_64-pc-windows-msvc"
    );
}

#[test]
fn cfg_expressions_are_evaluated_per_triple() {
    let [linux, macos, windows] = TRIPLES;
    assert!(cfg_holds("target_os = \"linux\"", linux));
    assert!(!cfg_holds("target_os = \"linux\"", macos));
    assert!(cfg_holds("windows", windows));
    assert!(cfg_holds("unix", macos));
    assert!(cfg_holds(
        "all(unix, not(any(target_os = \"linux\", target_os = \"android\")))",
        macos
    ));
    assert!(!cfg_holds(
        "all(unix, not(any(target_os = \"linux\", target_os = \"android\")))",
        linux
    ));
}

/// A metadata package: its library crate types, its test targets and its normal dependencies.
fn package(
    name: &str,
    crate_types: &[&str],
    tests: &[&str],
    dependencies: &[&str],
) -> serde_json::Value {
    let mut targets: Vec<_> = tests
        .iter()
        .map(|test| serde_json::json!({"name": test, "kind": ["test"], "crate_types": ["bin"]}))
        .collect();
    if !crate_types.is_empty() {
        targets.push(serde_json::json!({
            "name": name.replace('-', "_"),
            "kind": crate_types,
            "crate_types": crate_types,
        }));
    }
    serde_json::json!({
        "name": name,
        "targets": targets,
        "dependencies": dependencies
            .iter()
            .map(|to| serde_json::json!({"name": to, "kind": null, "target": null}))
            .collect::<Vec<_>>(),
    })
}

/// A small coherent workspace: one contract with two providers over a shared toolkit, a plugin
/// library, an adapter and the root.
fn coherent() -> Vec<serde_json::Value> {
    vec![
        package("tessera-core", &["lib"], &[], &[]),
        package("tessera-backend", &["lib"], &[], &["tessera-core"]),
        package(
            "tessera-backend-x11",
            &["lib"],
            &["contract"],
            &["tessera-backend"],
        ),
        package("tessera-ui", &["lib"], &[], &["tessera-core"]),
        package("tessera-ui-gtk-toolkit", &["lib"], &[], &["tessera-ui"]),
        package(
            "tessera-ui-gtk",
            &["lib"],
            &["provider_core_values"],
            &["tessera-ui", "tessera-ui-gtk-toolkit"],
        ),
        package(
            "tessera-ui-adwaita",
            &["lib"],
            &["provider_core_values"],
            &["tessera-ui", "tessera-ui-gtk-toolkit"],
        ),
        package(
            "tessera-ui-plugin-gtk",
            &["cdylib"],
            &[],
            &["tessera-ui", "tessera-ui-gtk", "tessera-ui-adwaita"],
        ),
        package(
            "tessera-app",
            &["lib"],
            &[],
            &[
                "tessera-backend",
                "tessera-backend-x11",
                "tessera-ui",
                "tessera-core",
            ],
        ),
    ]
}

fn findings_with(change: impl FnOnce(&mut Vec<serde_json::Value>)) -> Vec<Finding> {
    let mut packages = coherent();
    change(&mut packages);
    findings(&workspace_of(&serde_json::json!({ "packages": packages })))
}

fn replace(packages: &mut [serde_json::Value], replacement: serde_json::Value) {
    let slot = packages
        .iter_mut()
        .find(|package| package["name"] == replacement["name"])
        .expect("a package to replace");
    *slot = replacement;
}

#[test]
fn a_coherent_workspace_has_no_finding() {
    assert_eq!(findings_with(|_| {}), Vec::new());
}

#[test]
fn an_unclassified_crate_fails_by_name() {
    let found = findings_with(|packages| {
        packages.push(package("tessera-helpers", &["lib"], &[], &["tessera-core"]));
    });
    assert_eq!(
        found.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["R2 role: tessera-helpers matches no crate role"]
    );
}

#[test]
fn a_provider_on_a_sibling_provider_fails_for_the_edge() {
    let found = findings_with(|packages| {
        replace(
            packages,
            package(
                "tessera-ui-adwaita",
                &["lib"],
                &["provider_core_values"],
                &["tessera-ui", "tessera-ui-gtk-toolkit", "tessera-ui-gtk"],
            ),
        );
    });
    assert!(
        found.iter().any(|finding| finding.rule == Rule::Edge
            && finding.subject == "tessera-ui-adwaita -> tessera-ui-gtk"),
        "{found:?}"
    );
    assert!(
        found.iter().any(|finding| finding.rule == Rule::Linkage
            && finding.subject == "tessera-ui-adwaita -> tessera-ui-gtk"),
        "a provider linked by another provider is not a plugin library: {found:?}"
    );
}

#[test]
fn a_provider_that_is_a_cdylib_fails_linkage() {
    let found = findings_with(|packages| {
        replace(
            packages,
            package(
                "tessera-ui-gtk",
                &["cdylib", "rlib"],
                &["provider_core_values"],
                &["tessera-ui", "tessera-ui-gtk-toolkit"],
            ),
        );
    });
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.rule, finding.subject.as_str()))
            .collect::<Vec<_>>(),
        [(Rule::Linkage, "tessera-ui-gtk")]
    );
}

#[test]
fn a_plugin_library_that_is_not_a_cdylib_fails_linkage() {
    let found = findings_with(|packages| {
        replace(
            packages,
            package(
                "tessera-ui-plugin-gtk",
                &["lib"],
                &[],
                &["tessera-ui", "tessera-ui-gtk", "tessera-ui-adwaita"],
            ),
        );
    });
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.rule, finding.subject.as_str()))
            .collect::<Vec<_>>(),
        [(Rule::Linkage, "tessera-ui-plugin-gtk")]
    );
}

#[test]
fn a_composition_root_that_links_a_provider_fails_linkage() {
    let found = findings_with(|packages| {
        replace(
            packages,
            package(
                "tessera-app",
                &["lib"],
                &[],
                &[
                    "tessera-backend",
                    "tessera-backend-x11",
                    "tessera-ui",
                    "tessera-ui-gtk",
                ],
            ),
        );
    });
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.rule, finding.subject.as_str()))
            .collect::<Vec<_>>(),
        [(Rule::Linkage, "tessera-app -> tessera-ui-gtk")]
    );
}

#[test]
fn a_helper_with_one_consumer_and_no_enforced_boundary_fails_the_split_rule() {
    let found = findings_with(|packages| {
        replace(
            packages,
            package(
                "tessera-ui-adwaita",
                &["lib"],
                &["provider_core_values"],
                &["tessera-ui"],
            ),
        );
    });
    assert_eq!(
        found.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "R1 split: tessera-ui-gtk-toolkit (SharedToolkit) has 1 workspace consumer(s) and no \
          enforced boundary"
        ]
    );
}

#[test]
fn a_provider_or_adapter_without_its_test_target_fails_the_test_shape() {
    let found = findings_with(|packages| {
        replace(
            packages,
            package(
                "tessera-ui-gtk",
                &["lib"],
                &["provider_probe"],
                &["tessera-ui", "tessera-ui-gtk-toolkit"],
            ),
        );
        replace(
            packages,
            package(
                "tessera-backend-x11",
                &["lib"],
                &["smoke_x11"],
                &["tessera-backend"],
            ),
        );
    });
    assert_eq!(
        found.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "R5 test shape: tessera-backend-x11 (Adapter) has no `contract` test target",
            "R5 test shape: tessera-ui-gtk (Provider) has no `provider_core_values` test target",
        ]
    );
}

#[test]
fn a_deviation_whose_finding_is_gone_expires() {
    let deviations = [
        Deviation {
            id: "D1",
            rule: Rule::TestShape,
            subject: "tessera-ui-gtk",
            since: "2026-12-12",
            reason: "kept while the suite moves",
        },
        Deviation {
            id: "D2",
            rule: Rule::Linkage,
            subject: "tessera-ui-gtk",
            since: "2026-12-12",
            reason: "a different rule on the same crate",
        },
    ];
    let found = findings_with(|packages| {
        replace(
            packages,
            package(
                "tessera-ui-gtk",
                &["lib"],
                &[],
                &["tessera-ui", "tessera-ui-gtk-toolkit"],
            ),
        );
    });
    assert_eq!(unexcused(&found, &deviations), Vec::new());
    assert_eq!(
        expired(&found, &deviations)
            .iter()
            .map(|d| d.id)
            .collect::<Vec<_>>(),
        ["D2"]
    );
    assert_eq!(
        expired(&findings_with(|_| {}), &deviations)
            .iter()
            .map(|d| d.id)
            .collect::<Vec<_>>(),
        ["D1", "D2"]
    );
}

#[test]
fn no_shipped_build_compiles_test_doubles() {
    let found = test_double_leaks(&METADATA);
    assert!(
        found.is_empty(),
        "test doubles reach a shipped build:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_test_double_feature_outside_dev_dependencies_is_named() {
    let metadata = serde_json::json!({"packages": [
        {
            "name": "tessera-app",
            "features": {"default": []},
            "dependencies": [
                {"name": "tessera-backend-x11", "kind": null, "features": ["test-doubles"]},
                {"name": "tessera-backend-kwin", "kind": "build", "features": ["test-doubles"]},
                {"name": "tessera-backend-gnome", "kind": "dev", "features": ["test-doubles"]},
                {"name": "tessera-backend-macos", "kind": null, "features": []},
                {"name": "tessera-app-test-support", "kind": null, "features": []}
            ]
        },
        {
            "name": "tessera-app-test-support",
            "features": {"default": []},
            "dependencies": [
                {"name": "tessera-backend-gnome", "kind": null, "features": ["test-doubles"]},
                {"name": "tessera-backend-test-support", "kind": null, "features": []}
            ]
        },
        {
            "name": "tessera-backend-windows",
            "features": {"default": ["test-doubles"], "test-doubles": []},
            "dependencies": []
        }
    ]});
    assert_eq!(
        test_double_leaks(&metadata),
        [
            "tessera-app enables tessera-backend-x11/test-doubles outside its dev-dependencies",
            "tessera-app enables tessera-backend-kwin/test-doubles outside its dev-dependencies",
            "tessera-app depends on test-support tessera-app-test-support outside its dev-dependencies",
            "tessera-backend-windows enables test-doubles by default",
        ]
    );
}

#[test]
fn no_public_crate_depends_on_a_non_member_crate() {
    let found = foreign_dependencies(&METADATA);
    assert!(
        found.is_empty(),
        "public crates name non-member crates:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_path_dependency_into_pro_is_named() {
    let metadata = serde_json::json!({"packages": [
        {
            "name": "tessera-app",
            "dependencies": [
                {"name": "tessera-core", "source": null, "path": "/src/crates/tessera-core"},
                {"name": "serde", "source": "registry+https://github.com/rust-lang/crates.io-index"},
                {"name": "excluded-extension", "source": null, "path": "/src/pro/crates/excluded-extension"}
            ]
        },
        {"name": "tessera-core", "dependencies": []}
    ]});
    let found = foreign_dependencies(&metadata);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("tessera-app depends on non-member excluded-extension"));
}
