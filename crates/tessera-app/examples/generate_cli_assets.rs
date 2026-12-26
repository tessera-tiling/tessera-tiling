// SPDX-License-Identifier: GPL-3.0-or-later
use clap::CommandFactory;
use std::{fs, path::Path};
use tessera_app_build_support::cli_assets;

#[path = "../src/cli/args.rs"]
mod cli;

fn main() {
    let data = Path::new("crates/tessera-app/data");
    for (relative, bytes) in cli_assets::generated(cli::CliArgs::command).unwrap() {
        fs::write(data.join(relative), bytes).unwrap();
    }
}
