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
/// A painted position with its colour.
type PaintPoint = ((usize, usize), (u8, u8, u8));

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

    /// Border pixels the plan does not explain: the unexplained count with the first positions
    /// and colours. A border pixel answers to the plan, not the palette: opaque and not flat, it
    /// either reproduces a flat colour of the same picture exactly (coverage of a plan border) or
    /// blends the opaque paint around it (fringes blend the flat paint they sit in).
    fn unexplained_border(
        &self,
        flats: &std::collections::BTreeSet<[u8; 3]>,
    ) -> (usize, Vec<PaintPoint>) {
        // Stacked compositing rounds to whole bytes; foreign paint differs from its neighbours by
        // tens, so a blend stays within a few levels of their per-channel range.
        const BLEND_EPS: u8 = 4;
        let mut unexplained = 0;
        let mut first: Vec<PaintPoint> = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for y in 0..self.height {
            for x in 0..self.width {
                let Some(colour) = self.at(x, y) else {
                    continue;
                };
                if self.is_flat(x, y) {
                    continue;
                }
                if flats.iter().any(|flat| close_enough(colour, *flat)) {
                    continue;
                }
                let mut ranges = [(u8::MAX, u8::MIN); 3];
                let mut neighbours = 0;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx < 0 || ny < 0 {
                            continue;
                        }
                        let Some(near) = self.at(nx as usize, ny as usize) else {
                            continue;
                        };
                        neighbours += 1;
                        for (channel, range) in std::iter::zip(near, &mut ranges) {
                            range.0 = range.0.min(channel);
                            range.1 = range.1.max(channel);
                        }
                    }
                }
                let blends = neighbours > 0
                    && std::iter::zip(colour, ranges).all(|(channel, (low, high))| {
                        channel >= low.saturating_sub(BLEND_EPS)
                            && channel <= high.saturating_add(BLEND_EPS)
                    });
                if !blends {
                    unexplained += 1;
                    let rgb = (colour[0], colour[1], colour[2]);
                    if seen.insert(rgb) && first.len() < 8 {
                        first.push(((x, y), rgb));
                    }
                }
            }
        }
        (unexplained, first)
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
            let mut foreign = std::collections::BTreeSet::new();
            let mut first_foreign = None;
            let mut colours = Vec::new();
            let mut picture: Vec<(u8, u8, u8)> = Vec::new();
            let mut picture_grid = None;
            let mut picture_len = 0;
            for_each_widget(&root, &mut |widget| {
                if widget.is::<gtk4::DrawingArea>()
                    && widget.is_mapped()
                    && widget.width() > 0
                    && !widget.has_css_class("row-diagram")
                {
                    let Some(grid) = PaintGrid::snapshot(widget) else {
                        return;
                    };
                    // The resolved neutral value beside the palette roles: the colours of the
                    // neutral artwork the core approves for this picture, at the same
                    // position. A look painting anything else is foreign.
                    use tessera_ui::preview::artwork::{Artwork, Playback};
                    let dark = window.has_css_class("tessera-dark");
                    let palette = tessera_ui::preview::preview_palette(&drawn, dark);
                    let rasters: Vec<Vec<u8>> = tessera_core::layout::LayoutId::ALL
                        .into_iter()
                        .filter_map(|layout| {
                            let frame = Artwork::Layout(layout, widget.width() as u32).frame(
                                dark,
                                Some(palette),
                                None,
                                Playback::Still,
                            )?;
                            Some(frame.raster(grid.width as u32, grid.height as u32)?.rgba)
                        })
                        .collect();
                    let in_artwork = |x: usize, y: usize, colour: (u8, u8, u8)| {
                        let at = (y * grid.width + x) * 4;
                        rasters.iter().any(|rgba| {
                            rgba.get(at..at + 4)
                                .is_some_and(|pixel| close(colour, (pixel[0], pixel[1], pixel[2])))
                        })
                    };
                    if first_foreign.is_none() {
                        let point = (0..grid.height).find_map(|y| {
                            (0..grid.width).find_map(|x| {
                                let [r, g, b] = grid.at(x, y)?;
                                (grid.is_flat(x, y)
                                    && !allowed.iter().any(|wanted| close((r, g, b), *wanted))
                                    && !in_artwork(x, y, (r, g, b)))
                                .then_some((x, y, [r, g, b]))
                            })
                        });
                        if let Some((x, y, actual)) = point {
                            use tessera_ui::preview::artwork::{Artwork, Playback};
                            let dark = window.has_css_class("tessera-dark");
                            let palette = tessera_ui::preview::preview_palette(&drawn, dark);
                            let candidates: Vec<_> = tessera_core::layout::LayoutId::ALL
                                .into_iter()
                                .filter_map(|layout| {
                                    let frame = Artwork::Layout(layout, widget.width() as u32)
                                        .frame(dark, Some(palette), None, Playback::Still)?;
                                    let raster =
                                        frame.raster(grid.width as u32, grid.height as u32)?;
                                    let at = (y * grid.width + x) * 4;
                                    Some((
                                        layout,
                                        <[u8; 4]>::try_from(&raster.rgba[at..at + 4]).ok()?,
                                    ))
                                })
                                .collect();
                            first_foreign = Some((
                                widget.widget_name().to_string(),
                                widget.compute_bounds(&window),
                                widget.scale_factor(),
                                (grid.width, grid.height),
                                (x, y),
                                actual,
                                candidates,
                            ));
                        }
                    }
                    foreign.extend(
                        (0..grid.height)
                            .flat_map(|y| (0..grid.width).map(move |x| (x, y)))
                            .filter(|&(x, y)| grid.is_flat(x, y))
                            .filter_map(|(x, y)| {
                                let [r, g, b] = grid.at(x, y)?;
                                (!allowed.iter().any(|wanted| close((r, g, b), *wanted))
                                    && !in_artwork(x, y, (r, g, b)))
                                .then_some((r, g, b))
                            }),
                    );
                    let area = grid.opaque();
                    if area.len() > picture_len {
                        picture_len = area.len();
                        picture = grid.flat();
                        picture_grid = Some(grid);
                    }
                    colours.extend(area);
                }
            });
            assert!(
                foreign.is_empty(),
                "{look}: a preview fills with colours outside its palette and the accent: {foreign:?}; first pixel and candidate neutral rasters {first_foreign:?}; allowed {allowed:?}"
            );
            // Border coverage and subpixel text reproduce the plan's exact borders instead of
            // palette entries; the layout picture's flat paint is what the palette scans judge.
            let violet = picture.iter().find(|colour| {
                let (hue, saturation) = hue_and_saturation(**colour);
                (250.0..=320.0).contains(&hue) && saturation > 0.2
            });
            assert_eq!(violet, None, "{look}: the preview draws no violet");
            // Border pixels answer to the plan, not the palette: each one either reproduces a
            // flat colour of the same picture or blends the flat paint around it.
            let flats: std::collections::BTreeSet<[u8; 3]> = picture
                .iter()
                .map(|&(red, green, blue)| [red, green, blue])
                .collect();
            let (unexplained, first) = picture_grid
                .as_ref()
                .map(|grid| grid.unexplained_border(&flats))
                .unwrap_or_default();
            assert_eq!(
                unexplained, 0,
                "{look}: every border pixel blends the flat paint around it: {unexplained} unexplained, first {first:?}"
            );
            let in_force = [false, true].map(tessera_ui::accent::accent_in_force);
            let accent = if let [Some(light), Some(dark)] = in_force {
                [light, dark].map(|[r, g, b]| (r, g, b)).to_vec()
            } else {
                themed.map_or_else(
                    || {
                        [PALETTE_LIGHT.accent.fill, PALETTE_DARK.accent.fill]
                            .map(|PreviewColor(r, g, b)| (r, g, b))
                            .to_vec()
                    },
                    |colour| vec![colour],
                )
            };
            assert!(
                colours
                    .iter()
                    .any(|colour| accent.iter().any(|wanted| close(*colour, *wanted))),
                "{look}: the preview's accent is the mosaic's accent: wanted one of {accent:?}, drawn (first 40 kinds) {:?}",
                colours
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .take(40)
                    .collect::<Vec<_>>()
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
