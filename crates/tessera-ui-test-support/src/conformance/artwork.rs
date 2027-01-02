// SPDX-License-Identifier: GPL-3.0-or-later
//! Compare a realized picture with the neutral picture source.

use std::rc::Rc;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::preview::PreviewColor;
use tessera_ui::preview::artwork::{PictureContext, PictureSource, Playback};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;

/// Maximum per-channel difference after compositing over black and white.
pub const ARTWORK_CHANNEL_TOLERANCE: u8 = 12;

// AppKit 144×96: correct 330/13824, shifted 1352, missing rim 829, gap +1 pt 802.
const ARTWORK_EDGE_PERCENT: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArtworkMotion {
    Normal,
    Reduced,
    Instant,
}

/// A neutral picture and the environment in which the provider realizes it.
#[derive(Clone, Debug)]
pub struct ArtworkCase {
    pub node: ResolvedNode,
    pub dark: bool,
    pub size: (u32, u32),
    pub scale: u32,
    pub motion: ArtworkMotion,
    /// Force the provider's unsupported-operation path.
    pub fallback: bool,
}

impl ArtworkCase {
    fn context(&self, playback: Playback) -> PictureContext {
        PictureContext {
            dark: self.dark,
            high_contrast: false,
            size: (f64::from(self.size.0), f64::from(self.size.1)),
            playback,
        }
    }

    fn frame(&self, playback: Playback) -> tessera_ui::preview::artwork::Frame {
        PictureSource::of(&self.node)
            .artwork(self.context(playback))
            .expect("the neutral picture exists")
    }

    fn pixels(&self, playback: Playback) -> Thumbnail {
        self.frame(playback)
            .raster(self.size.0 * self.scale, self.size.1 * self.scale)
            .expect("the neutral picture rasterizes")
    }
}

fn picture_case(dark: bool, accent: PreviewColor, scale: u32, fallback: bool) -> ArtworkCase {
    let mut drawn = DrawnValues::DEFAULT;
    drawn.light.preview = drawn.light.preview.with_accent(accent);
    drawn.dark.preview = drawn.dark.preview.with_accent(accent);
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("artwork-conformance"),
        NodeKind::Diagram,
    )
    .with_diagram(RowDiagram::SwapOnDrag.geometry())
    .with_decorative(true);
    let size = (72, 48);
    let node = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        }),
        &Localizer::with_locale("en"),
        Rc::new(drawn),
    );
    ArtworkCase {
        node,
        dark,
        size,
        scale,
        motion: ArtworkMotion::Normal,
        fallback,
    }
}

/// A real native picture control. Capture the displayed pixels, not its input image.
pub trait RealizedArtwork {
    /// Open or update the product control with the supplied node and appearance.
    fn show(&mut self, case: &ArtworkCase);
    /// Advance its presentation clock without a user gesture.
    fn advance(&mut self, elapsed_ms: u32);
    /// Capture the displayed picture as straight-alpha RGBA at physical pixel size.
    fn capture(&mut self) -> Thumbnail;
    /// Whether the decoration is a separate accessibility element or focus stop.
    fn decoration_exposed(&self) -> bool;
    fn close(&mut self);
}

/// The still-picture portion of the native conformance case.
pub trait RealizedStillArtwork {
    fn show(&mut self, case: &ArtworkCase);
    fn capture(&mut self) -> Thumbnail;
    fn decoration_exposed(&self) -> bool;
    fn close(&mut self);
}

/// Repaint one open control for each theme, accent, and physical scale.
pub fn assert_still_artwork_conforms(surface: &mut impl RealizedStillArtwork) {
    check_still_artwork_at_scales(surface, &[2, 1]).unwrap_or_else(|message| panic!("{message}"));
}

/// Run the matrix at a scale provided by the native display.
pub fn assert_still_artwork_at_scale(surface: &mut impl RealizedStillArtwork, scale: u32) {
    check_still_artwork_at_scale(surface, scale).unwrap_or_else(|message| panic!("{message}"));
}

/// Check the still-picture matrix without panicking on a mismatch.
pub fn check_still_artwork_at_scale(
    surface: &mut impl RealizedStillArtwork,
    scale: u32,
) -> Result<(), String> {
    check_still_artwork_at_scales(surface, &[scale])
}

fn check_still_artwork_at_scales(
    surface: &mut impl RealizedStillArtwork,
    scales: &[u32],
) -> Result<(), String> {
    for dark in [false, true] {
        for accent in [PreviewColor(30, 170, 70), PreviewColor(122, 53, 190)] {
            for &scale in scales {
                let mut case = picture_case(dark, accent, scale, false);
                case.motion = ArtworkMotion::Reduced;
                surface.show(&case);
                if surface.decoration_exposed() {
                    return Err("decorative artwork must not be exposed or focusable".into());
                }
                compare_artwork_pixels(&surface.capture(), &case.pixels(Playback::Still))?;
            }
        }
    }
    surface.close();
    Ok(())
}

/// Compare each displayed pixel over contrasting backgrounds, including alpha and edges.
pub fn assert_artwork_pixels(actual: &Thumbnail, expected: &Thumbnail) {
    compare_artwork_pixels(actual, expected).unwrap_or_else(|message| panic!("{message}"));
}

/// Compare displayed pixels without panicking on a mismatch.
pub fn compare_artwork_pixels(actual: &Thumbnail, expected: &Thumbnail) -> Result<(), String> {
    if (actual.width, actual.height) != (expected.width, expected.height) {
        return Err(format!(
            "assertion `left == right` failed: artwork dimensions\n  left: {:?}\n right: {:?}",
            (actual.width, actual.height),
            (expected.width, expected.height)
        ));
    }
    let bytes = expected.width * expected.height * 4;
    if expected.rgba.len() != bytes {
        return Err(format!(
            "assertion `left == right` failed: reference pixel buffer\n  left: {}\n right: {bytes}",
            expected.rgba.len()
        ));
    }
    if actual.rgba.len() != bytes {
        return Err(format!(
            "assertion `left == right` failed: native pixel buffer\n  left: {}\n right: {bytes}",
            actual.rgba.len()
        ));
    }
    let mut edge_pixels = 0usize;
    let tolerance = u16::from(ARTWORK_CHANNEL_TOLERANCE);
    for (index, (a, e)) in actual
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.rgba.as_chunks::<4>().0.iter())
        .enumerate()
    {
        let x = index % expected.width;
        let y = index / expected.width;
        let mut different = false;
        let mut nonuniform = false;
        for background in [0u16, 255] {
            for channel in 0..3 {
                let composite = |p: &[u8]| {
                    (u16::from(p[channel]) * u16::from(p[3])
                        + background * (255 - u16::from(p[3]))
                        + 127)
                        / 255
                };
                let value = composite(a);
                let reference = composite(e);
                different |= value.abs_diff(reference) > tolerance;
                let mut low = reference;
                let mut high = reference;
                for ny in y.saturating_sub(1)..=(y + 1).min(expected.height - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(expected.width - 1) {
                        let offset = (ny * expected.width + nx) * 4;
                        let neighbor = composite(&expected.rgba[offset..offset + 4]);
                        low = low.min(neighbor);
                        high = high.max(neighbor);
                    }
                }
                nonuniform |= low != high;
                if value.saturating_add(tolerance) < low || value > high + tolerance {
                    return Err(format!(
                        "artwork pixel ({x}, {y}) channel {channel} on {background}: {a:?} outside {low}..={high}"
                    ));
                }
            }
        }
        if different {
            if !nonuniform {
                return Err(format!(
                    "artwork pixel ({x}, {y}) differs on a uniform region"
                ));
            }
            edge_pixels += 1;
        }
    }
    if edge_pixels * 100 > expected.width * expected.height * ARTWORK_EDGE_PERCENT {
        return Err(format!(
            "artwork has {edge_pixels} edge differences, above {ARTWORK_EDGE_PERCENT}%"
        ));
    }
    Ok(())
}

/// Exercise one open native control through animation, fallback, appearance and scale changes.
pub fn assert_artwork_conforms(surface: &mut impl RealizedArtwork) {
    check_artwork_conforms(surface).unwrap_or_else(|message| panic!("{message}"));
}

/// Exercise the full artwork contract at one native display scale.
pub fn assert_artwork_conforms_at_scale(surface: &mut impl RealizedArtwork, scale: u32) {
    check_artwork_conforms_with_scales(surface, &[scale])
        .unwrap_or_else(|message| panic!("{message}"));
}

fn check_artwork_conforms(surface: &mut impl RealizedArtwork) -> Result<(), String> {
    check_artwork_conforms_with_scales(surface, &[1, 2])
}

fn check_artwork_conforms_with_scales(
    surface: &mut impl RealizedArtwork,
    scales: &[u32],
) -> Result<(), String> {
    for (dark, accent, fallback) in [
        (false, PreviewColor(30, 170, 70), false),
        (false, PreviewColor(122, 53, 190), false),
        (true, PreviewColor(30, 170, 70), false),
        (true, PreviewColor(122, 53, 190), true),
    ] {
        for &scale in scales {
            let mut case = picture_case(dark, accent, scale, fallback);
            surface.show(&case);
            if surface.decoration_exposed() {
                return Err("decorative artwork must not be exposed or focusable".into());
            }
            let first = case.frame(Playback::At(0));
            let duration = first.duration_ms;
            let frame_ms = first.frame_ms.max(1);
            if duration == 0 {
                return Err("the animation case must animate".into());
            }
            for elapsed in [
                0,
                duration / 4 / frame_ms * frame_ms,
                duration / 2 / frame_ms * frame_ms,
                duration,
            ] {
                surface.advance(elapsed);
                let playback = if elapsed >= duration {
                    Playback::Still
                } else {
                    Playback::At(elapsed)
                };
                compare_artwork_pixels(&surface.capture(), &case.pixels(playback))?;
            }
            for motion in [ArtworkMotion::Reduced, ArtworkMotion::Instant] {
                case.motion = motion;
                surface.show(&case);
                for elapsed in [0, duration / 2, duration] {
                    surface.advance(elapsed);
                    compare_artwork_pixels(&surface.capture(), &case.pixels(Playback::Still))?;
                }
            }
        }
    }
    for &scale in scales {
        let mut case = picture_case(false, PreviewColor(30, 170, 70), scale, false);
        let miniature = tessera_ui::preview::tiles::thumbnail_miniature(LayoutId::Tall, 4);
        let node = TreeNode::new(
            NodeId::root(Surface::Tray).child("preview"),
            NodeKind::Preview,
        )
        .with_miniature(miniature);
        case.size = (30, 19);
        case.motion = ArtworkMotion::Reduced;
        case.node = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 30,
                height: 19,
            }),
            &Localizer::with_locale("en"),
            // A preview takes its size from the drawn values, as the picture case does.
            Rc::new({
                let mut drawn = DrawnValues::DEFAULT;
                drawn.preview.area = tessera_core::geometry::Rect::new(0, 0, 30, 19)
                    .ok_or("the menu picture has a size")?;
                drawn
            }),
        );
        surface.show(&case);
        surface.advance(0);
        compare_artwork_pixels(&surface.capture(), &case.pixels(Playback::Still))?;
    }
    surface.close();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke_fixture() -> Thumbnail {
        let mut image = Thumbnail {
            width: 16,
            height: 16,
            rgba: vec![0; 16 * 16 * 4],
        };
        for pixel in image.rgba.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        for y in 4..12 {
            for x in 4..12 {
                if x == 4 || x == 11 || y == 4 || y == 11 {
                    image.rgba[(y * 16 + x) * 4..(y * 16 + x) * 4 + 3].fill(255);
                }
            }
        }
        image
    }

    #[test]
    fn comparison_accepts_equal_images() {
        let image = stroke_fixture();
        assert!(compare_artwork_pixels(&image, &image).is_ok());
    }

    #[test]
    fn comparison_rejects_shifted_images() {
        let expected = stroke_fixture();
        let mut actual = expected.clone();
        for row in actual.rgba.as_chunks_mut::<64>().0 {
            row.copy_within(..14 * 4, 2 * 4);
        }
        assert!(compare_artwork_pixels(&actual, &expected).is_err());
    }

    #[test]
    fn comparison_rejects_missing_stroke() {
        let expected = stroke_fixture();
        let mut actual = expected.clone();
        for pixel in actual.rgba.as_chunks_mut::<4>().0 {
            pixel[..3].fill(0);
        }
        assert!(compare_artwork_pixels(&actual, &expected).is_err());
    }

    #[test]
    fn comparison_rejects_wrong_dimensions() {
        let expected = stroke_fixture();
        let mut actual = expected.clone();
        actual.width -= 1;
        assert!(
            compare_artwork_pixels(&actual, &expected)
                .unwrap_err()
                .contains("artwork dimensions")
        );
    }

    struct Picture {
        case: Option<ArtworkCase>,
        elapsed: u32,
        stale: bool,
        exposed: bool,
    }
    impl RealizedArtwork for Picture {
        fn show(&mut self, case: &ArtworkCase) {
            self.case = Some(case.clone());
            self.elapsed = 0;
        }
        fn advance(&mut self, elapsed_ms: u32) {
            self.elapsed = elapsed_ms;
        }
        fn capture(&mut self) -> Thumbnail {
            let case = self.case.as_ref().unwrap();
            let playback = if case.motion != ArtworkMotion::Normal || self.stale {
                Playback::Still
            } else {
                Playback::At(self.elapsed)
            };
            case.pixels(playback)
        }
        fn decoration_exposed(&self) -> bool {
            self.exposed
        }
        fn close(&mut self) {
            self.case = None;
        }
    }

    #[test]
    fn suite_rejects_a_still_in_place_of_animation_and_exposed_decoration() {
        for (stale, exposed, should_fail) in [
            (false, false, false),
            (true, false, true),
            (false, true, true),
        ] {
            let mut picture = Picture {
                case: None,
                elapsed: 0,
                stale,
                exposed,
            };
            let result = check_artwork_conforms(&mut picture);
            assert_eq!(result.is_err(), should_fail);
        }
    }

    #[test]
    fn comparison_rejects_changed_opaque_color_and_missing_alpha() {
        let expected = Thumbnail {
            width: 1,
            height: 1,
            rgba: vec![40, 100, 180, 255],
        };
        assert_artwork_pixels(&expected, &expected);
        for rgba in [vec![180, 20, 180, 255], vec![40, 100, 180, 0]] {
            let actual = Thumbnail {
                width: 1,
                height: 1,
                rgba,
            };
            assert!(compare_artwork_pixels(&actual, &expected).is_err());
        }
    }
}
