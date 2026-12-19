// SPDX-License-Identifier: GPL-3.0-or-later
//! Generator binary for layout preview SVGs.
//!
//! Generates committed animated SVG files for all supported layouts
//! into `crates/tessera-ui/assets/layouts/`.

use std::fs;
use std::path::PathBuf;
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::preferences::layout_preview_slug;
use tessera_ui::preview::build_scene;
use tessera_ui::preview::svg::render_svg;
use tessera_ui::toolkit::drawn::DrawnValues;

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let output_dir = manifest_dir.join("assets").join("layouts");

    if let Err(err) = fs::create_dir_all(&output_dir) {
        eprintln!("Failed to create output directory {output_dir:?}: {err}");
        std::process::exit(1);
    }

    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    };

    println!("Generating layout preview SVGs in {:?}...", output_dir);

    for layout in LayoutId::ALL {
        let slug = layout_preview_slug(layout);
        let scene = build_scene(layout, &options)
            .unwrap_or_else(|| panic!("failed to build scene for layout {layout:?}"));

        let svg_content = render_svg(&scene, &DrawnValues::DEFAULT);
        let file_path = output_dir.join(format!("{slug}.svg"));

        if let Err(err) = fs::write(&file_path, &svg_content) {
            eprintln!("Failed to write {file_path:?}: {err}");
            std::process::exit(1);
        }

        println!("  ✓ wrote {slug}.svg");
    }

    println!("Done! Generated {} SVG preview files.", LayoutId::ALL.len());
}
