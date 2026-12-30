// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks of the widget family that run in the look of every provider: the
//! plain GTK one and, when the library loads, libadwaita
//! (`tessera_ui_linux_test_support::adwaita::widget_suite_look`). Moved out of the unit tests of
//! the crate, which cannot see the libadwaita provider.
//!
//! Tests that build widgets need a display and are ignored by default; the
//! widget suite runs them under Xvfb.

use crate::support;

use crate::support::looks;

use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::{PreferencesModel, SectionId};
use tessera_ui_linux_test_support::gtk::{layout_thumbnail, picture_raster, shows_picture};

fn for_each_widget(widget: &gtk4::Widget, visit: &mut impl FnMut(&gtk4::Widget)) {
    visit(widget);
    let mut child = widget.first_child();
    while let Some(next) = child {
        for_each_widget(&next, visit);
        child = next.next_sibling();
    }
}

/// The colours of a rendered preview, as `(red, green, blue)`.
fn rendered_colours(widget: &gtk4::Widget) -> Vec<(u8, u8, u8)> {
    PaintGrid::snapshot(widget)
        .map(|grid| grid.opaque())
        .unwrap_or_default()
}
/// Opaque paint of a widget on its pixel grid: `None` is a transparent pixel.
struct PaintGrid {
    width: usize,
    height: usize,
    /// Row-major paint, `None` where the snapshot stays transparent.
    cells: Vec<Option<[u8; 3]>>,
}

/// Whether two colours match within the palette tolerance of the scans below.
fn close_enough(first: [u8; 3], second: [u8; 3]) -> bool {
    first[0].abs_diff(second[0]) <= 2
        && first[1].abs_diff(second[1]) <= 2
        && first[2].abs_diff(second[2]) <= 2
}

impl PaintGrid {
    /// The opaque paint of `widget`: `None` when the snapshot is smaller than the widget.
    /// Cairo's ARGB32 in memory order on a little-endian host: B, G, R, A.
    fn snapshot(widget: &gtk4::Widget) -> Option<Self> {
        let bytes = support::painted_pixels(widget);
        let (width, height) = (
            widget.width().max(0) as usize,
            widget.height().max(0) as usize,
        );
        let stride = width * 4;
        if bytes.len() < stride * height || stride == 0 {
            return None;
        }
        let mut cells = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let offset = y * stride + x * 4;
                cells.push(
                    bytes.get(offset..offset + 4).and_then(|pixel| {
                        (pixel[3] == 255).then_some([pixel[2], pixel[1], pixel[0]])
                    }),
                );
            }
        }
        Some(Self {
            width,
            height,
            cells,
        })
    }

    fn at(&self, x: usize, y: usize) -> Option<[u8; 3]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.cells.get(y * self.width + x).copied().flatten()
    }

    /// Every opaque pixel, flat or border.
    fn opaque(&self) -> Vec<(u8, u8, u8)> {
        self.cells
            .iter()
            .filter_map(|cell| cell.map(|[red, green, blue]| (red, green, blue)))
            .collect()
    }

    /// Whether the opaque pixel at `x, y` has eight opaque neighbours of the same colour within
    /// the palette tolerance.
    fn is_flat(&self, x: usize, y: usize) -> bool {
        let Some(colour) = self.at(x, y) else {
            return false;
        };
        (-1..=1).all(|dy| {
            (-1..=1).all(|dx| {
                if dx == 0 && dy == 0 {
                    return true;
                }
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 {
                    return false;
                }
                self.at(nx as usize, ny as usize)
                    .is_some_and(|near| close_enough(colour, near))
            })
        })
    }

    /// The flatly painted colours: opaque pixels whose eight neighbours are opaque and the same
    /// colour within the palette tolerance. Border coverage and subpixel text fringes reproduce
    /// the plan's exact borders instead of palette entries, so the palette scans judge only flat
    /// paint.
    fn flat(&self) -> Vec<(u8, u8, u8)> {
        let mut kept = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if let Some(colour) = self.at(x, y)
                    && self.is_flat(x, y)
                {
                    kept.push((colour[0], colour[1], colour[2]));
                }
            }
        }
        kept
    }
}

/// Hue in degrees and saturation of an opaque colour.
fn hue_and_saturation((red, green, blue): (u8, u8, u8)) -> (f64, f64) {
    let (r, g, b) = (
        f64::from(red) / 255.0,
        f64::from(green) / 255.0,
        f64::from(blue) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if delta == 0.0 {
        return (0.0, 0.0);
    }
    let hue = if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    (hue, delta / max)
}

/// The preview keeps the mosaic's palette inside the frame of every
/// compiled look: no fill outside the palette and the theme accent, the same scene colours, no
/// violet, and no border pixel the plan does not explain.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preview_keeps_its_palette_in_both_looks() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    use tessera_ui::preview::{PaletteRole, PreviewColor, PreviewPalette};
    use tessera_ui::toolkit::drawn::DrawnValues;

    const ROLES: [PaletteRole; 9] = [
        PaletteRole::Canvas,
        PaletteRole::CanvasStroke,
        PaletteRole::Ink,
        PaletteRole::WindowFill,
        PaletteRole::WindowStroke,
        PaletteRole::WindowDots,
        PaletteRole::AccentFill,
        PaletteRole::AccentStroke,
        PaletteRole::AccentDots,
    ];
    const PALETTE_DARK: PreviewPalette = DrawnValues::DEFAULT.dark.preview;
    const PALETTE_LIGHT: PreviewPalette = DrawnValues::DEFAULT.light.preview;

    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let settings = gtk4::Settings::default().expect("GTK settings");
        settings.set_gtk_enable_animations(false);
        let looks = looks();
        if tessera_ui_linux_test_support::adwaita::libadwaita_expected() == Some(true) {
            assert_eq!(
                looks.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
                ["gtk", "adwaita"],
                "required libadwaita look must participate in the preview comparison"
            );
        }
        let palette_colours: Vec<(u8, u8, u8)> = [PALETTE_LIGHT, PALETTE_DARK]
            .iter()
            .flat_map(|palette| {
                [
                    palette.canvas,
                    palette.canvas_stroke,
                    palette.window.fill,
                    palette.window.stroke,
                    palette.accent.fill,
                    palette.accent.stroke,
                ]
            })
            .map(|PreviewColor(r, g, b)| (r, g, b))
            .collect();
        let close = |a: (u8, u8, u8), b: (u8, u8, u8)| {
            a.0.abs_diff(b.0) <= 2 && a.1.abs_diff(b.1) <= 2 && a.2.abs_diff(b.2) <= 2
        };

        let mut scenes = Vec::new();
        for (index, (look, look_impl)) in looks.into_iter().enumerate() {
            let app = support::application(format!("app.tesseratiling.PaletteLook{index}"));
            let localizer = support::en_localizer();
            let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
            model.active_tab = SectionId::Layouts;
            // The large picture of the layout in use, as the page declares it.
            let sample = {
                use tessera_ui::preferences::pages::previews;
                previews::sample_preview(
                    &tessera_ui::toolkit::id::NodeId::root(
                        tessera_ui::toolkit::id::Surface::Preferences,
                    ),
                    "sample",
                    model.selected_layout,
                    &model.drawn,
                    Some(previews::layout_spacing_of(&model)),
                    u32::try_from(tessera_ui::preview::SAMPLE_WINDOWS).expect("a few windows"),
                    Some(previews::spacing_of(&model).layout_options()),
                )
                .preview
                .expect("the page picture declares a preview")
            };
            let window = support::open_preferences(&app, look_impl)
                .model(model)
                .open();
            support::settle_for(60, std::time::Duration::from_millis(10));
            let root = window.clone().upcast::<gtk4::Widget>();
            // The core swaps the brand teal for the system accent in every picture
            // (`DrawnValues::with_accent`); the GTK window passes the theme's selected colour,
            // then the accent in force painted legible in each scheme once one is known
            // (`DrawnValues::with_accent_in_force`).
            #[allow(deprecated)]
            let themed = window
                .style_context()
                .lookup_color("theme_selected_bg_color")
                .map(|c| {
                    let byte = |channel: f32| (channel * 255.0).round() as u8;
                    (byte(c.red()), byte(c.green()), byte(c.blue()))
                });
            let drawn = themed
                .map_or(DrawnValues::DEFAULT, |(r, g, b)| {
                    DrawnValues::DEFAULT.with_accent(PreviewColor(r, g, b))
                })
                .with_accent_in_force();
            let allowed: Vec<(u8, u8, u8)> = [drawn.light.preview, drawn.dark.preview]
                .iter()
                .flat_map(|palette| ROLES.map(|role| palette.color(role)))
                .map(|PreviewColor(r, g, b)| (r, g, b))
                .collect();
            let mut colours = Vec::new();
            let mut previews = Vec::new();
            for_each_widget(&root, &mut |widget| {
                if widget.is::<gtk4::DrawingArea>()
                    && widget.is_mapped()
                    && widget.width() > 0
                    && !widget.has_css_class("row-diagram")
                    && let Some(grid) = PaintGrid::snapshot(widget)
                {
                    colours.extend(grid.opaque());
                    if widget.has_css_class("tessera-preview") {
                        previews.push((widget.clone(), grid));
                    } else {
                        assert!(
                            grid.flat()
                                .iter()
                                .all(|&colour| allowed.iter().any(|wanted| close(colour, *wanted))),
                            "{look}: a drawing fills with colours outside the palette and the accent"
                        );
                    }
                }
            });
            previews.sort_by_key(|(_, grid)| std::cmp::Reverse(grid.width * grid.height));
            let ((large, grid), thumbnails) =
                previews.split_first().expect("the page draws previews");
            // A preview is one neutral picture at every position, border pixels included: the
            // palette in other places, or another arrangement, is not that picture.
            let dark = window.has_css_class("tessera-dark");
            let (width, height) = (grid.width as u32, grid.height as u32);
            let expected = picture_raster(&sample, &drawn, dark, width, height);
            let painted = support::painted_pixels(large);
            assert!(
                shows_picture(&painted, &expected),
                "{look}: the large preview is not the neutral picture of the layout in use"
            );
            let mirrored: Vec<u8> = painted
                .chunks_exact(grid.width * 4)
                .flat_map(|row| row.as_chunks::<4>().0.iter().rev().flatten())
                .copied()
                .collect();
            assert!(
                !shows_picture(&mirrored, &expected),
                "{look}: the same colours mirrored must be refused"
            );
            let other = layout_thumbnail(tessera_core::layout::LayoutId::Wide, &drawn, width);
            assert!(
                !shows_picture(
                    &painted,
                    &picture_raster(&other, &drawn, dark, width, height)
                ),
                "{look}: the picture of another layout must be refused"
            );
            for (widget, grid) in thumbnails {
                let painted = support::painted_pixels(widget);
                let (width, height) = (grid.width as u32, grid.height as u32);
                assert!(
                    tessera_core::layout::LayoutId::ALL
                        .into_iter()
                        .any(|layout| {
                            let thumbnail = layout_thumbnail(layout, &drawn, width);
                            shows_picture(
                                &painted,
                                &picture_raster(&thumbnail, &drawn, dark, width, height),
                            )
                        }),
                    "{look}: a small preview is not the neutral picture of any layout"
                );
            }
            let picture = grid.flat();
            // Border coverage and subpixel text reproduce the plan's exact borders instead of
            // palette entries; the layout picture's flat paint is what the palette scans judge.
            let violet = picture.iter().find(|colour| {
                let (hue, saturation) = hue_and_saturation(**colour);
                (250.0..=320.0).contains(&hue) && saturation > 0.2
            });
            assert_eq!(violet, None, "{look}: the preview draws no violet");
            let dark = window.has_css_class("tessera-dark");
            let accent = tessera_ui::accent::raw_accent_in_force(dark)
                .or(themed.map(|(r, g, b)| [r, g, b]))
                .expect("the theme names an accent");
            let own = tessera_ui_linux_test_support::gtk::neutral_accent_colours(
                tessera_core::layout::LayoutId::Tall,
                &drawn,
                accent,
                dark,
                width,
                height,
            );
            assert!(
                colours.iter().any(|&(r, g, b)| {
                    tessera_ui_linux_test_support::gtk::near_any(&own, [r, g, b])
                }),
                "{look}: the preview's accent is the mosaic's accent: none of the colours of {accent:?} is drawn"
            );
            // The scene match judges the same picture too: miniature blends land on default
            // palette entries by raster luck in one look and not the other.
            let scene: Vec<(u8, u8, u8)> = palette_colours
                .iter()
                .copied()
                .filter(|wanted| picture.iter().any(|colour| close(*colour, *wanted)))
                .collect();
            scenes.push((look, scene));
            window.destroy();
        }
        for (look, scene) in &scenes[1..] {
            assert_eq!(
                scene, &scenes[0].1,
                "{look}: the scene colours match the {} look",
                scenes[0].0
            );
        }
    })
}

/// The HUD keeps its rendered pixel appearance, semantic structure and palette in both looks.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hud_renders_alike_in_both_looks() {
    if !support::libadwaita_or_unrun("the_hud_renders_alike_in_both_looks") {
        return;
    }
    crate::support::synced(|| {
        use std::time::Duration;

        gtk4::init().expect("GTK display is available");
        let looks = looks();
        let present = looks.len();

        let mut probes = Vec::new();
        for (name, _) in looks {
            if name == "adwaita"
                && let Some(adw_look) = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            {
                let _ = adw_look.adw().init();
            }
            let app =
                support::application(format!("app.tesseratiling.Tessera.Test.HudLook.{name}"));
            let drawn = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT;
            let card = drawn.hud;
            let hud = tessera_ui_gtk_toolkit::GtkHud::with_options(
                &app,
                drawn,
                Duration::from_secs(60),
                &support::en_localizer(),
            );
            tessera_ui::HudSurface::place_within(
                &hud,
                tessera_core::geometry::Rect::new(0, 0, 3840, 2000).expect("a work area"),
            );
            support::show_text(&hud, "Tall");
            // Mapped is not drawn: a zero-size window snapshots to no render node.
            support::wait_until_within(Duration::from_secs(5), || {
                hud.window().is_mapped() && hud.window().width() > 0 && hud.window().height() > 0
            });
            // Compare the settled card, not a frame of its fade-and-scale entrance.
            let entrance =
                std::time::Instant::now() + Duration::from_millis(u64::from(card.fade_in_ms) * 2);
            support::wait_until_within(Duration::from_secs(5), || {
                std::time::Instant::now() >= entrance
            });
            support::settle();
            assert!(hud.window().is_mapped(), "{name}: the HUD is mapped");

            let mut structure = Vec::new();
            walk_hud(hud.window().upcast_ref(), &mut structure);
            let stylesheet = tessera_ui_gtk_toolkit::hud_stylesheet(
                card,
                gtk4::gdk::Display::default()
                    .expect("GTK display")
                    .is_composited(),
            );
            assert!(
                !stylesheet.to_ascii_lowercase().contains("violet")
                    && !stylesheet.to_ascii_lowercase().contains("#8b5cf6"),
                "{name}: the HUD palette contains no violet"
            );

            let rendered = rendered_colours(hud.window().upcast_ref());
            assert!(
                !rendered.is_empty(),
                "{name}: HUD rendered surface produced visible opaque pixels: max alpha {:?}, composited {}, card opacity {}",
                support::painted_pixels(hud.window().upcast_ref())
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|&[.., alpha]| alpha)
                    .max(),
                gtk4::gdk::Display::default()
                    .expect("GTK display")
                    .is_composited(),
                hud.window().opacity(),
            );

            probes.push((name, structure, stylesheet.to_owned(), rendered));
            hud.destroy();
        }

        assert_eq!(probes.len(), present, "every look of the run participates");
        let (first, rest) = probes.split_first().expect("a look draws the HUD");
        assert!(!rest.is_empty(), "the HUD comparison needs a second look");
        for other in rest {
            assert_eq!(
                first.1, other.1,
                "HUD widget structure, classes, and child order match"
            );
            assert_eq!(first.2, other.2, "HUD palette rules match in both looks");
            assert_eq!(
                first.3, other.3,
                "HUD rendered surface pixels match identically between both looks"
            );
        }
    })
}

fn walk_hud(widget: &gtk4::Widget, structure: &mut Vec<(String, Vec<String>)>) {
    structure.push((
        widget.type_().name().to_owned(),
        widget
            .css_classes()
            .iter()
            .map(ToString::to_string)
            .collect(),
    ));
    let mut child = widget.first_child();
    while let Some(current) = child {
        walk_hud(&current, structure);
        child = current.next_sibling();
    }
}

#[test]
fn at_rejects_the_right_edge_alias() {
    let grid = PaintGrid {
        width: 2,
        height: 2,
        cells: vec![
            Some([255, 0, 0]),
            Some([0, 255, 0]),
            Some([0, 0, 255]),
            Some([255, 255, 255]),
        ],
    };
    assert_eq!(grid.at(2, 0), None);
    assert_eq!(grid.at(2, 1), None);
}
