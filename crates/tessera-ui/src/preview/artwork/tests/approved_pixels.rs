// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui_test_support::assert_eq;

// Read the approved still group directly. Never call the product sampler, tint or
// raster transform on the reference side of the comparison.
fn reference(source: &str) -> String {
    let document = roxmltree::Document::parse(source).unwrap();
    let root = document.root_element();
    if let Some(still) = root
        .children()
        .find(|n| n.attribute("class") == Some("still"))
    {
        let header = &source[..=source.find('>').unwrap()];
        format!("{header}{}</svg>", &source[still.range()])
    } else {
        source.to_owned()
    }
}

#[test]
fn artwork_every_packed_plate_matches_the_approved_bytes() {
    for &(key, expected) in FILES {
        let (theme, name) = key.split_once('/').unwrap();
        if name == "brand/shadow" {
            continue;
        }
        assert!(
            super::super::plates::source(name, theme == "dark") == Some(expected),
            "{key}"
        );
    }
}

fn compare(key: &str, expected: &str, frame: &Frame) {
    static FONTS: std::sync::LazyLock<usvg::FontdbResolver> =
        std::sync::LazyLock::new(usvg::FontdbResolver::system);
    let resolvers = usvg::Resolvers {
        font: &*FONTS,
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(expected, &usvg::Options::default(), &resolvers).unwrap();
    let size = tree.size().to_int_size();
    let (w, h) = (size.width(), size.height());
    let mut reference = tiny_skia::Pixmap::new(w, h).unwrap();
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut reference.as_mut(),
    );
    let actual = frame.raster(w, h).unwrap();
    assert_eq!((actual.width, actual.height), (w as usize, h as usize));
    let pixels = actual.rgba.as_chunks::<4>().0;
    assert_eq!(pixels.len(), reference.pixels().len());
    for (i, (p, q)) in pixels.iter().zip(reference.pixels()).enumerate() {
        let channel = |c: u8| ((u16::from(c) * u16::from(p[3]) + 127) / 255) as u8;
        let rgb = [channel(p[0]), channel(p[1]), channel(p[2])];
        let wanted = [q.red(), q.green(), q.blue()];
        assert!(
            p[3] == q.alpha() && rgb == wanted,
            "{key} {w}x{h} at ({},{}): {p:?} against {q:?}",
            i % actual.width,
            i / actual.width
        );
    }
    // Check that the reference and selected artwork contain the same labels.
    let doc = roxmltree::Document::parse(expected).unwrap();
    let visible: Vec<_> = doc
        .descendants()
        .filter(|n| {
            n.has_tag_name("text") && !n.ancestors().any(|a| a.attribute("opacity") == Some("0"))
        })
        .filter_map(|n| n.text())
        .collect();
    let labels = frame.labels();
    assert_eq!(
        labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        visible,
        "{key}"
    );
}

pub(super) fn approved(key: &str) -> &'static str {
    FILES
        .iter()
        .find(|(name, _)| *name == key)
        .unwrap_or_else(|| panic!("missing approved file {key}"))
        .1
}

// Green swatches calculated from the approved theme recipes, independent of the
// neutral palette implementation. Only the six accent roles change.
fn green(dark: bool, svg: &str) -> (PreviewPalette, String) {
    let mut palette = *super::super::super::preview_palette(&DrawnValues::DEFAULT, dark);
    let colors = if dark {
        palette.canvas = PreviewColor(32, 33, 36);
        palette.ink = PreviewColor(241, 243, 245);
        palette.accent.fill = PreviewColor(100, 240, 157);
        [
            ("#96c0f1", "#86f3b3"),
            ("#6fa1db", "#5dde91"),
            ("#334050", "#2f4f3f"),
            ("#435974", "#3b7454"),
            ("#95a3b3", "#90b2a0"),
            ("#78aeed", "#64f09d"),
        ]
    } else {
        palette.canvas = PreviewColor(255, 255, 255);
        palette.ink = PreviewColor(46, 52, 54);
        palette.accent.fill = PreviewColor(0, 100, 55);
        [
            ("#3f82d9", "#267b55"),
            ("#1757aa", "#00512d"),
            ("#e4edfa", "#e0ece7"),
            ("#bdd4f2", "#b5d2c5"),
            ("#667a91", "#607870"),
            ("#1d6cd2", "#006437"),
        ]
    };
    (
        palette,
        colors
            .into_iter()
            .fold(svg.to_owned(), |s, (a, b)| s.replace(a, b)),
    )
}

fn compare_preview(art: Artwork, key: &str, dark: bool) {
    let expected = reference(approved(key));
    let reduced = Playback::at(0, true, false);
    compare(
        key,
        &expected,
        &art.frame(dark, None, None, reduced).unwrap(),
    );
    let (palette, tinted) = green(dark, &expected);
    compare(
        key,
        &tinted,
        &art.frame(dark, Some(&palette), None, reduced).unwrap(),
    );
}

#[test]
fn artwork_palette_approved_optical_layouts_at_real_size_with_reduce_motion() {
    for (theme, dark) in [("light", false), ("dark", true)] {
        for layout in LayoutId::ALL {
            let slug = crate::preferences::layout_preview_slug(layout);
            for width in [30, 38, 64, 83, 86, 101, 130, 160, 320] {
                compare_preview(
                    Artwork::Layout(layout, width),
                    &format!("{theme}/layouts/{width}/{slug}"),
                    dark,
                );
            }
        }
        compare_preview(
            Artwork::Fullscreen,
            &format!("{theme}/layouts/101/fullscreen"),
            dark,
        );
    }
}

#[test]
fn artwork_surface_approved_diagrams_at_real_size_with_reduce_motion() {
    for (theme, dark) in [("light", false), ("dark", true)] {
        for (diagram, name) in [
            (Diagram::Focus, "focus"),
            (Diagram::Warp, "warp"),
            (Diagram::Swap, "swap"),
            (Diagram::Resize, "resize"),
            (Diagram::Spacing, "spacing"),
            (Diagram::SpacingSmall, "spacing-small"),
            (Diagram::SpacingPanel, "spacing-panel"),
            (Diagram::SpacingPanelSmall, "spacing-panel-small"),
            (Diagram::Welcome, "welcome"),
            (Diagram::Pro, "pro"),
            (Diagram::ProApp, "pro-app"),
            (Diagram::SwapNotice, "swap-notice"),
            (Diagram::Monitors, "monitors"),
        ] {
            compare_preview(
                Artwork::Diagram(diagram),
                &format!("{theme}/diagrams/{name}"),
                dark,
            );
        }
    }
}

#[test]
fn artwork_symbol_approved_pixels_ignore_the_layout_accent() {
    for &(key, source) in FILES {
        let (theme, path) = key.split_once('/').unwrap();
        let dark = theme == "dark";
        let (family, name) = path.split_once('/').unwrap();
        let art = match family {
            "icons" => Artwork::Icon(name),
            "status" => Artwork::Status(name),
            "brand" if name == "vitral" => Artwork::Brand {
                size: 256,
                active: true,
            },
            "brand" if name == "shadow" => {
                // The shadow is a separate static layer, not a state of the mark.
                compare(
                    key,
                    source,
                    &Frame::still(motion::sample(source, Playback::at(0, true, false)).unwrap()),
                );
                continue;
            }
            "brand" => {
                let (state, size) = name.split_once('-').unwrap();
                Artwork::Brand {
                    size: size.parse().unwrap(),
                    active: state == "compact",
                }
            }
            _ => continue,
        };
        let (palette, _) = green(dark, source);
        for colors in [None, Some(&palette)] {
            compare(
                key,
                source,
                &art.frame(dark, colors, None, Playback::at(0, true, false))
                    .unwrap(),
            );
        }
    }
}
