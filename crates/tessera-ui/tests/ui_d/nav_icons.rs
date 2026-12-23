// SPDX-License-Identifier: GPL-3.0-or-later
//! Section navigation icons declared by the neutral descriptor.
//!
//! Each section's `icon_name` is the symbolic theme icon the providers render
//! in the sidebar. These values must match the pictograms so both
//! GTK and Qt show the same mark for each section.

use tessera_ui::preferences::navigation::SectionId;

/// The shipped icon directory at run time: Nextest remaps the manifest directory to
/// the guest checkout, so a relocated replay reads the guest, not the build host path.
fn assets_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR")
            .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string()),
    )
    .join("assets/icons")
}
#[test]
fn application_section_uses_sun_pictogram() {
    assert_eq!(
        SectionId::Application.icon_name(),
        "app.tesseratiling.Tessera-application-symbolic"
    );
}

#[test]
fn every_section_declares_a_symbolic_icon() {
    for section in SectionId::all().iter().copied() {
        let icon = section.icon_name();
        assert!(!icon.is_empty(), "section {section:?} has no icon");
        assert!(
            icon.ends_with("-symbolic"),
            "section {section:?} icon is not symbolic: {icon}"
        );
    }
}

#[test]
fn every_section_icon_is_a_shipped_line_pictogram() {
    // The theme's own icons (Breeze, Adwaita) are filled and differ between desktops, so
    // every section names a thin line pictogram the application ships.
    let assets = assets_dir();
    for section in SectionId::all().iter().copied() {
        let icon = section.icon_name();
        assert!(
            icon.starts_with(tessera_ui::APPLICATION_ID),
            "section {section:?} uses a theme icon: {icon}"
        );
        assert!(
            assets.join(format!("{icon}.svg")).is_file(),
            "section {section:?}: {icon}.svg is not shipped"
        );
    }
}

/// The prototype pictogram each core section shows, named by the shipped icon it maps to. The
/// match is exhaustive, so a new core section cannot ship without a pictogram of its own.
fn prototype_pictogram(section: SectionId) -> &'static str {
    match section {
        SectionId::Application => "application",
        SectionId::Session => "areas",
        SectionId::Layouts => "layouts",
        SectionId::Rules => "rules",
        SectionId::Spacing => "spacing",
        SectionId::Shortcuts => "shortcuts",
        SectionId::Mouse => "mouse",
        SectionId::About => "about",
        SectionId::Contributed(_) => unreachable!("no section is registered in this test"),
    }
}

#[test]
fn every_section_maps_to_its_prototype_pictogram() {
    for section in SectionId::all().iter().copied() {
        let expected = format!(
            "{}-{}-symbolic",
            tessera_ui::APPLICATION_ID,
            prototype_pictogram(section)
        );
        assert_eq!(section.icon_name(), expected, "section {section:?}");
    }
}

#[test]
fn every_section_icon_is_drawn_with_fills_only() {
    // A symbolic icon loader recolors by filling every shape, so a stroke-only outline turns
    // into a solid blob: each pictogram carries its line weight as a filled outline.
    let assets = assets_dir();
    for section in SectionId::all().iter().copied() {
        let icon = section.icon_name();
        let svg = std::fs::read_to_string(assets.join(format!("{icon}.svg")))
            .unwrap_or_else(|error| panic!("section {section:?}: {icon}.svg: {error}"));
        assert!(
            !svg.contains("stroke"),
            "section {section:?}: {icon}.svg draws with strokes"
        );
        assert!(
            svg.contains("fill=\"currentColor\""),
            "section {section:?}: {icon}.svg does not fill with the text colour"
        );
    }
}
