// SPDX-License-Identifier: Elastic-2.0
//! Semantic Cargo-metadata dependency boundary checks for offscreen capture.

fn metadata(extra_args: &[&str]) -> serde_json::Value {
    let mut command = std::process::Command::new("cargo");
    command
        .args(["metadata", "--locked", "--format-version", "1"])
        .args(extra_args);
    let output = command.output().expect("cargo metadata must run");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("valid cargo metadata JSON")
}

#[test]
fn iced_capture_dependencies_keep_boundaries_one_way() {
    let pro_packages = [
        "tessera-pro",
        "tessera-license",
        "tessera-mcp",
        "tessera-protocol",
        "tessera-worker",
        "tessera-official",
        "tessera-pro-preview",
    ];
    for args in [
        &[][..],
        &["--features", "tessera-ui-iced/offscreen-capture"][..],
    ] {
        let meta = metadata(args);
        let packages = meta["packages"].as_array().expect("packages array");
        for package in packages {
            let name = package["name"].as_str().expect("package name");
            let is_core_or_provider = name.starts_with("tessera-") && !pro_packages.contains(&name);
            let deps = package["dependencies"].as_array().expect("deps array");
            for dep in deps {
                let dep_name = dep["name"].as_str().expect("dep name");
                let kind = dep["kind"].as_str();
                if is_core_or_provider {
                    assert!(
                        !pro_packages.contains(&dep_name),
                        "{name} must not depend on Pro package {dep_name} (kind={kind:?})"
                    );
                }
                if name == "tessera-ui-iced" && dep_name == "tessera-ui-test-support" {
                    assert_eq!(
                        kind,
                        Some("dev"),
                        "tessera-ui-iced must keep tessera-ui-test-support dev-only"
                    );
                }
            }
        }
    }
}
