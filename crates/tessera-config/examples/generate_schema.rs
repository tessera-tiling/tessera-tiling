// SPDX-License-Identifier: GPL-3.0-or-later
//! Prints the JSON schema of `tessera.yml` derived from `CONFIG_KEYS`.
//!
//! The committed `schema/tessera.schema.json` is this output and nothing else
//! (its `$id` is the published URL https://tesseratiling.app/schema/latest/config.json; the release workflow attaches the file to the release and the site copies it to `/schema/<version>/` and `/schema/latest/`):
//!
//! ```sh
//! cargo run -p tessera-config --example generate_schema > crates/tessera-config/schema/tessera.schema.json
//! ```

fn main() {
    print!("{}", tessera_config::json_schema());
}
