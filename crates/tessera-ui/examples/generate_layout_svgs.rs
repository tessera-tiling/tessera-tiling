// SPDX-License-Identifier: GPL-3.0-or-later
//! Generator binary for layout preview SVGs.
//!
//! Copies the approved layout SVGs into `crates/tessera-ui/assets/layouts/`.

use std::fs;
use std::path::PathBuf;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::layout_preview_slug;
use tessera_ui::preview::artwork::Artwork;

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let output_dir = manifest_dir.join("assets").join("layouts");

    if let Err(err) = fs::create_dir_all(&output_dir) {
        eprintln!("Failed to create output directory {output_dir:?}: {err}");
        std::process::exit(1);
    }

    println!("Generating layout preview SVGs in {:?}...", output_dir);

    let layouts = LayoutId::ALL
        .into_iter()
        .map(|layout| (layout_preview_slug(layout), Artwork::Layout(layout, 160)))
        .chain(std::iter::once(("fullscreen", Artwork::Fullscreen)));
    for (slug, artwork) in layouts {
        let svg_content = artwork
            .source(false)
            .unwrap_or_else(|| panic!("missing approved artwork for {slug}"));
        let file_path = output_dir.join(format!("{slug}.svg"));

        if let Err(err) = fs::write(&file_path, &svg_content) {
            eprintln!("Failed to write {file_path:?}: {err}");
            std::process::exit(1);
        }

        println!("  ✓ wrote {slug}.svg");
    }

    println!(
        "Done! Generated {} SVG preview files.",
        LayoutId::ALL.len() + 1
    );
}
