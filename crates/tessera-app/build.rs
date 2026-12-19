// SPDX-License-Identifier: GPL-3.0-or-later
use clap::CommandFactory;
use std::{env, fs, path::PathBuf};
use tessera_app_build_support::windows_resources;

#[path = "src/cli/args.rs"]
mod cli;
#[path = "build/cli_assets.rs"]
mod cli_assets;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=data/app.tesseratiling.Tessera.metainfo.xml");
    let package_version = env::var("CARGO_PKG_VERSION").expect("package version");
    let metainfo = fs::read_to_string("data/app.tesseratiling.Tessera.metainfo.xml")
        .expect("read AppStream metadata");
    let release_version = metainfo
        .split("<release ")
        .nth(1)
        .and_then(|release| release.split_once("version=\""))
        .and_then(|(_, value)| value.split_once('"'))
        .map(|(version, _)| version)
        .expect("AppStream metadata must have a first release version");
    assert_eq!(
        release_version, package_version,
        "AppStream release version must match CARGO_PKG_VERSION"
    );
    windows_resources::embed(&PathBuf::from(
        env::var("CARGO_MANIFEST_DIR").expect("manifest dir"),
    ));
    println!("cargo:rerun-if-changed=src/cli.rs");
    println!("cargo:rerun-if-changed=build/cli_assets.rs");
    println!("cargo:rerun-if-env-changed=UPDATE_CLI");
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    for (relative, contents) in
        cli_assets::generated(cli::CliArgs::command).expect("generate CLI assets")
    {
        let committed = root.join("data").join(relative);
        println!("cargo:rerun-if-changed={}", committed.display());
        let current = fs::read(&committed)
            .unwrap_or_else(|err| panic!("read {}: {err}", committed.display()));
        if env::var_os("UPDATE_CLI").is_none() {
            assert_eq!(
                current,
                contents,
                "{} is stale; from the repository root run UPDATE_CLI=1 cargo run -p tessera-app --example generate_cli_assets",
                committed.display()
            );
        }
    }
}
