// SPDX-License-Identifier: GPL-3.0-or-later
//! Generator binary for layout preview SVGs.
//!
//! Writes layout SVGs under `assets/`, or all public artwork under a supplied directory.

use std::fs;
use std::path::{Path, PathBuf};
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::layout_preview_slug;
use tessera_ui::preview::artwork::Artwork;

fn copy_artwork(source: &Path, output: &Path) -> std::io::Result<()> {
    fs::create_dir_all(output)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let destination = output.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_artwork(&path, &destination)?;
        } else if path.extension().is_some_and(|extension| extension == "svg") {
            fs::copy(path, destination)?;
        }
    }
    Ok(())
}

fn main() {
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let target = std::env::args_os().nth(1).map(PathBuf::from);
    let output_dir = target.as_deref().unwrap_or(&assets).join("layouts");
    if let Some(target) = &target {
        fs::create_dir_all(target).expect("create export directory");
        let source = fs::canonicalize(assets.join("artwork")).expect("approved artwork directory");
        let destination = fs::canonicalize(target).expect("export directory");
        assert!(
            !destination.starts_with(&source) && destination.join("artwork") != source,
            "export directory must not contain or be inside the approved artwork directory"
        );
        copy_artwork(&assets.join("artwork"), &target.join("artwork"))
            .expect("copy approved artwork");
    }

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
