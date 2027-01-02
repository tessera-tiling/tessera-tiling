// SPDX-License-Identifier: GPL-3.0-or-later
//! The panel while the system asks for more contrast.

use super::panel;
use tessera_ui::EnvironmentAppearance;
use tessera_ui::panel::{Cell, Contrast, Scene};
use tessera_ui::preview::{PreviewColor, PreviewPalette};
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui::wcag::contrast_ratio;

struct Asks(bool);
impl EnvironmentAppearance for Asks {
    fn color_scheme(&self) -> ColorScheme {
        ColorScheme::Dark
    }
    fn prefers_high_contrast(&self) -> bool {
        self.0
    }
}

/// The idle scene and the one with a lit band.
fn scenes(contrast: Option<Contrast>) -> [Scene; 2] {
    let idle = panel("en");
    let mut lit = idle.clone();
    lit.held = idle.bands[0].chord;
    [idle, lit].map(|panel| panel.scene_in(&[], contrast))
}

fn rgb([r, g, b]: [u8; 3]) -> PreviewColor {
    PreviewColor(r, g, b)
}

fn ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    contrast_ratio(a.map(f64::from), b.map(f64::from))
}

#[test]
fn without_a_request_the_panel_has_no_outline() {
    assert_eq!(Contrast::asked_by(&Asks(false)), None);
    for scene in scenes(None) {
        assert!(scene.cells.iter().all(|cell| cell.line.is_none()));
    }
}

#[test]
fn a_native_contrast_panel_uses_one_line_and_the_highlight_pair() {
    let theme = Contrast::from_highlight([255; 3], [0; 3], ([55, 0, 110], [255; 3]));
    let [plain, lit] = scenes(Some(theme));
    assert!(
        plain
            .cells
            .iter()
            .any(|cell| cell.line == Some((1, [0; 3])))
    );
    assert!(plain.cells.iter().all(|cell| cell.ink == [0; 3]));
    assert!(
        lit.cells
            .iter()
            .any(|cell| { cell.fill == Some([55, 0, 110]) && cell.ink == [255; 3] })
    );
}

#[test]
fn a_request_for_more_contrast_outlines_each_part_and_moves_none() {
    let asked = Contrast::asked_by(&Asks(true)).expect("the request is heard");
    // A contrast theme with a white window, as Windows gives one.
    let white = Contrast {
        ground: [255; 3],
        text: [0; 3],
        soft: [0; 3],
        line: 1,
        accent: Some(([55, 0, 110], [255; 3])),
    };
    for contrast in [asked, white] {
        let accent = contrast
            .accent
            .unwrap_or_else(|| (panel("en").fill, panel("en").ink));
        for (strong, plain) in scenes(Some(contrast)).into_iter().zip(scenes(None)) {
            assert_eq!(strong.cells.len(), plain.cells.len());
            for (cell, before) in strong.cells.iter().zip(&plain.cells) {
                let painted_as_before = Cell {
                    fill: before.fill,
                    line: before.line,
                    ink: before.ink,
                    picture: before.picture.clone(),
                    ..cell.clone()
                };
                assert_eq!(
                    painted_as_before, *before,
                    "a place, a size or a text changed"
                );
                assert_eq!(cell.plan(), before.plan(), "a picture changed its shapes");
                if let Some(picture) = &cell.picture {
                    let used = [contrast.ground, contrast.text, accent.0].map(rgb);
                    let PreviewPalette { window, accent, .. } = picture.palette;
                    assert_eq!((window.fill, window.stroke), (used[0], used[1]));
                    assert_eq!((accent.fill, accent.stroke), (used[2], used[1]));
                }
                assert_eq!(cell.line.is_some(), cell.fill.is_some(), "{cell:?}");
                if let Some((width, line)) = cell.line {
                    assert!(width > 0 && ratio(line, contrast.ground) >= 4.5, "{cell:?}");
                }
                if cell.fill == Some(accent.0) {
                    assert_eq!(
                        cell.ink,
                        if cell.text.is_empty() {
                            contrast.text
                        } else {
                            accent.1
                        }
                    );
                } else {
                    assert!(
                        cell.fill.is_none_or(|fill| fill == contrast.ground),
                        "{cell:?}"
                    );
                    assert!(ratio(cell.ink, contrast.ground) >= 7.0, "{cell:?}");
                }
            }
        }
        let [idle, lit] = scenes(Some(contrast));
        assert_ne!(idle, lit, "a held key still shows");
        assert!(lit.recolors(&idle));
        assert!(!idle.recolors(&scenes(None)[0]), "the outline is new");
    }
}
