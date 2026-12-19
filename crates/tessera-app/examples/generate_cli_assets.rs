// SPDX-License-Identifier: GPL-3.0-or-later
use clap::CommandFactory;
use std::{fs, path::Path};

#[path = "../src/cli/args.rs"]
mod cli;
#[path = "../build/cli_assets.rs"]
mod cli_assets;

fn main() {
    let data = Path::new("crates/tessera-app/data");
    for (relative, bytes) in cli_assets::generated(cli::CliArgs::command).unwrap() {
        fs::write(data.join(relative), bytes).unwrap();
    }
}
