// SPDX-License-Identifier: Elastic-2.0
//! The crate rules of the closed workspace, run against its `cargo metadata`.
//!
//! - The licence verifier stays pure: its normal and build dependencies are [`LICENSE_DEPENDENCIES`].
//! - `tessera-mcp` and `tessera-worker` name only the Tessera crates of [`BOUNDED`].
//! - `tessera-pro` links no backend adapter; only its tests use their doubles.

use std::process::Command;

const LICENSE: &str = "tessera-license";
const LICENSE_DEPENDENCIES: [&str; 6] = [
    "base64",
    "ed25519-dalek",
    "serde",
    "serde_json",
    "sha2",
    "thiserror",
];

/// The Tessera crates each bounded crate may name, through any dependency kind.
const BOUNDED: [(&str, &[&str]); 2] = [
    ("tessera-mcp", &["tessera-core", "tessera-control"]),
    (
        "tessera-worker",
        &["tessera-core", "tessera-logfile", "tessera-protocol"],
    ),
];

/// The backend crates that are not adapters: the contract and its test support.
const BACKEND_NON_ADAPTERS: [&str; 2] = ["tessera-backend", "tessera-backend-test-support"];

/// The closed workspace's `cargo metadata`, read at run time with the build-time values as the
/// fallback: a test binary built on one host and run on a VM must not carry the build host's path.
fn metadata() -> serde_json::Value {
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
        .arg(format!("{manifest_dir}/../../../Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("metadata is JSON")
}

/// Each dependency of the package `name`, with its kind (`None` for a normal dependency).
fn dependencies<'a>(
    metadata: &'a serde_json::Value,
    name: &str,
) -> Vec<(&'a str, Option<&'a str>)> {
    let package = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .find(|package| package["name"] == name)
        .unwrap_or_else(|| panic!("{name} is a member of the closed workspace"));
    package["dependencies"]
        .as_array()
        .expect("dependencies")
        .iter()
        .map(|dependency| {
            (
                dependency["name"].as_str().expect("dependency name"),
                dependency["kind"].as_str(),
            )
        })
        .collect()
}

fn license_impurities(metadata: &serde_json::Value) -> Vec<String> {
    dependencies(metadata, LICENSE)
        .into_iter()
        .filter(|(name, kind)| *kind != Some("dev") && !LICENSE_DEPENDENCIES.contains(name))
        .map(|(name, _)| format!("{LICENSE} depends on {name}"))
        .collect()
}

fn bound_breaches(metadata: &serde_json::Value) -> Vec<String> {
    BOUNDED
        .iter()
        .flat_map(|(from, allowed)| {
            dependencies(metadata, from)
                .into_iter()
                .filter(|(name, _)| name.starts_with("tessera-") && !allowed.contains(name))
                .map(move |(name, _)| format!("{from} depends on {name}"))
        })
        .collect()
}

fn linked_adapters(metadata: &serde_json::Value) -> Vec<String> {
    dependencies(metadata, "tessera-pro")
        .into_iter()
        .filter(|(name, kind)| {
            *kind != Some("dev")
                && name.starts_with("tessera-backend")
                && !BACKEND_NON_ADAPTERS.contains(name)
        })
        .map(|(name, _)| format!("tessera-pro links the backend adapter {name}"))
        .collect()
}

#[test]
fn the_licence_verifier_depends_only_on_pure_crates() {
    let found = license_impurities(&metadata());
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn mcp_and_worker_name_only_their_bounded_crates() {
    let found = bound_breaches(&metadata());
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn tessera_pro_links_no_backend_adapter() {
    let found = linked_adapters(&metadata());
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn each_rule_names_the_dependency_it_refuses() {
    let metadata = serde_json::json!({"packages": [
        {"name": "tessera-license", "dependencies": [
            {"name": "serde", "kind": null},
            {"name": "tokio", "kind": null},
            {"name": "tempfile", "kind": "dev"}
        ]},
        {"name": "tessera-mcp", "dependencies": [
            {"name": "tessera-control", "kind": null},
            {"name": "tessera-ui", "kind": null}
        ]},
        {"name": "tessera-worker", "dependencies": [
            {"name": "tessera-protocol", "kind": null},
            {"name": "tessera-app", "kind": "dev"}
        ]},
        {"name": "tessera-pro", "dependencies": [
            {"name": "tessera-backend", "kind": null},
            {"name": "tessera-backend-gnome", "kind": "dev"},
            {"name": "tessera-backend-kwin", "kind": null}
        ]}
    ]});
    assert_eq!(
        license_impurities(&metadata),
        ["tessera-license depends on tokio"]
    );
    assert_eq!(
        bound_breaches(&metadata),
        [
            "tessera-mcp depends on tessera-ui",
            "tessera-worker depends on tessera-app",
        ]
    );
    assert_eq!(
        linked_adapters(&metadata),
        ["tessera-pro links the backend adapter tessera-backend-kwin"]
    );
}
